//! `greengate ship [<pr>] [--wait SECONDS] [--json]`: wait for the checks of a
//! pull request, merge it pinned to the judged head, verify, and fast-forward
//! the live checkout.
//!
//! [`flow`] is the orchestration over a [`Gateway`] this module owns; the
//! pure decisions come from `ship.rs`, the argv from `forge.rs`, the
//! fast-forward from `live_ff.rs`, and every child runs under
//! `bounded_child`. [`CliGateway`] is the one place that spawns `gh`, `curl`
//! and `git` for the forge.
//!
//! Exit codes (decisions ADR-0114, greengate ADR-0026): 0 merged, 10 a check
//! is red, 11 blocked or unreadable before the merge request, 12 not
//! mergeable, head moved, foreign merge or policy rejection, 13 outcome
//! unknown after the merge request, 75 still pending at the cap, 1
//! environment or credential failure, 2 usage, 130 and 143 for a signal.

use crate::bounded_child::{run, ChildRead, Limits, Stdin};
use crate::forge::{self, CheckRecord, ForgeKind, Remote};
use crate::json::escape;
use crate::json_read::{self, Value};
use crate::live_ff;
use crate::names::BIN;
use crate::posix_signal::{libc_signal, SIGINT, SIGPIPE, SIGTERM, SIG_IGN};
use crate::ship::{self, Change, Decision, Outcome, RefuseKind, Report, Settled};
use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

pub const SWITCHES: &[&str] = &["--json", "--help", "-h", "--"];
pub const VALUED: &[&str] = &["--wait"];

pub const EXIT_MERGED: i32 = 0;
pub const EXIT_ENVIRONMENT: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
/// The pull request does not exist.
pub const EXIT_NOT_FOUND: i32 = 3;
pub const EXIT_RED: i32 = 10;
/// Blocked or unreadable: an agent must read why.
pub const EXIT_BLOCKED: i32 = 11;
/// Still pending at the cap (EX_TEMPFAIL).
pub const EXIT_PENDING: i32 = 75;
pub const EXIT_REFUSED: i32 = 12;
pub const EXIT_UNKNOWN: i32 = 13;
/// The exit of a process ended by signal `n` is `128 + n`: 130 for SIGINT,
/// 143 for SIGTERM.
const EXIT_SIGNAL_BASE: i32 = 128;

const DEFAULT_WAIT_SECONDS: u64 = 540;
/// A cap above this is a usage error: 570 s plus 30 s is the Bash tool's
/// 600 s maximum.
const MAX_WAIT_SECONDS: u64 = 570;
/// The first poll interval and its ceiling, in units; each grows by 1.5.
const FIRST_INTERVAL_UNITS: u64 = 5;
const MAX_INTERVAL_UNITS: u64 = 30;
/// What one second of `--wait` and of the poll interval lasts, in
/// milliseconds, outside the test knob.
const MILLIS_PER_UNIT: u64 = 1000;
/// Names the milliseconds one "second" lasts, so a test that waits 5 s and
/// polls every 15 s runs in a fraction of a second. Only a build with debug
/// assertions reads it (see `millis_per_unit`).
#[cfg(debug_assertions)]
const TIME_UNIT_ENV: &str = "GREENGATE_SHIP_TIME_UNIT_MS";
/// How long to wait before the one re-read of an UNKNOWN merge state.
const UNKNOWN_REREAD: Duration = Duration::from_secs(10);
/// The last stdout line is cut to fit this many bytes, on a character boundary.
const MAX_LINE_BYTES: usize = 79;
/// A progress line at most this often, and only when the checks changed.
const PROGRESS_EVERY: Duration = Duration::from_secs(30);
const MAX_FAILED_ROUNDS: u32 = 5;
/// One forge or git call is cut off after this many time units (25 seconds
/// unless `GREENGATE_SHIP_TIME_UNIT_MS` shrinks the unit in a debug build),
/// but never in under [`CALL_DEADLINE_FLOOR`], so a loaded machine does not
/// time out an honest call. The Forgejo merge request has its own limit,
/// [`FORGEJO_MERGE_DEADLINE_UNITS`].
/// 570 s (the largest cap) plus one last read of 25 s stays inside the Bash
/// tool's 600 s, so `rerun:` is printed before the tool could kill the verb.
const CALL_DEADLINE_UNITS: u64 = 25;
const CALL_DEADLINE_FLOOR: Duration = Duration::from_secs(2);
/// The Forgejo merge request is cut off after this many units: 5 past curl's
/// own `--max-time`, so curl reports its timeout before it is killed.
const FORGEJO_MERGE_DEADLINE_UNITS: u64 = forge::FORGEJO_MERGE_MAX_TIME_SECONDS + 5;
const MAX_STREAM_BYTES: usize = 4 << 20;
/// The whole verb ends by this point: 5 s under the Bash tool's 600 s kill.
/// The re-read and the merge request start only while their calls still fit.
const VERB_DEADLINE: Duration = Duration::from_secs(595);
const FORGEJO_MERGE_KEY: &str = "greengate.ship.forgejo-merge";
/// Merge rounds at most (re-read, merge, read back) when the forge answers
/// as if a sibling merge had moved the base under this one.
const MERGE_ROUNDS: u32 = 3;
/// A forge's refusal is cut to this many characters on a `why:` line.
const MAX_DETAIL_CHARS: usize = 120;

/// Whether a pull request is open, merged or closed without a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Open,
    Merged,
    ClosedUnmerged,
}

/// The forge's merge-state verdict, as far as `ship` acts on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeState {
    /// GitHub `DIRTY`: the branch cannot merge cleanly.
    Conflicted,
    /// GitHub `UNKNOWN`: still being computed.
    Unknown,
    Other,
}

/// What the forge says about the pull request right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrView {
    pub state: PrState,
    pub head_sha: String,
    /// The forge reports a merge conflict.
    pub conflicting: bool,
    pub merge_state: MergeState,
}

/// How the forge answered the merge request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeReply {
    Accepted,
    /// The forge answered and refused: a policy, a conflict, a moved head.
    Rejected(String),
    /// The forge refused in a way a sibling merge explains (its push lost a
    /// race, or the pull request is being re-tested after its base moved):
    /// the merge is asked again once the pull request reads open.
    Raced(String),
    /// No usable answer: a timeout, a lost connection.
    Unknown(String),
}

/// The forge, as `flow` needs it. Implemented by [`CliGateway`]; tests
/// implement it with a script.
pub trait Gateway {
    fn view(&self) -> Result<PrView, String>;
    /// The reports of the judged head, normalized through `ship`'s outcome
    /// functions, each with the forge's own timestamp.
    fn checks(&self, head_sha: &str) -> Result<Vec<Report>, String>;
    /// Whether this forge may be asked to merge at all.
    fn merge_enabled(&self) -> bool;
    fn merge(&self, head_sha: &str) -> MergeReply;
    /// How long one merge request can take at most.
    fn merge_deadline(&self) -> Duration {
        call_deadline()
    }
    /// Time since the flow began.
    fn elapsed(&self) -> Duration;
    fn pause(&self, how_long: Duration);
    /// The wall-clock time `wait` from now, for the first progress line.
    fn clock_deadline(&self, wait: Duration) -> String;
    /// The command that re-runs this ship.
    fn rerun_command(&self) -> String;
    /// One progress line, for stderr.
    fn note(&self, line: &str);
    /// The number of a SIGINT or SIGTERM received since the flow began.
    fn signal(&self) -> Option<i32>;
    /// A value in 0..=1 that scales each poll interval by +-20 %.
    fn jitter(&self) -> f64 {
        0.5
    }
}

/// `interval` scaled by +-20 % from `jitter`.
fn jittered(interval: Duration, jitter: f64) -> Duration {
    interval.mul_f64(0.8 + 0.4 * jitter.clamp(0.0, 1.0))
}

/// How long one forge call can take at most, the Forgejo merge excepted
/// ([`Gateway::merge_deadline`]).
fn call_deadline() -> Duration {
    deadline_of(CALL_DEADLINE_UNITS)
}

fn deadline_of(units: u64) -> Duration {
    Duration::from_millis(units * millis_per_unit()).max(CALL_DEADLINE_FLOOR)
}

/// Whether `calls` more forge calls still fit before [`VERB_DEADLINE`].
fn room_for(gateway: &dyn Gateway, calls: u32) -> bool {
    gateway.elapsed() + call_deadline() * calls <= VERB_DEADLINE
}

/// Whether `reads` forge reads and one merge request still fit before
/// [`VERB_DEADLINE`], after a pause of `wait`. With merging off no request
/// follows, so no more than a read's time is kept for it.
fn room_to_merge(gateway: &dyn Gateway, wait: Duration, reads: u32) -> bool {
    let request = if gateway.merge_enabled() {
        gateway.merge_deadline()
    } else {
        call_deadline()
    };
    gateway.elapsed() + wait + call_deadline() * reads + request <= VERB_DEADLINE
}

/// The green checks were judged but too little of the tool limit is left to
/// re-read and merge: nothing was merged, and the rerun merges at once.
fn no_room_to_merge(head: &str, settled: &[Settled]) -> Flow {
    ended(
        EXIT_PENDING,
        "pending",
        head,
        settled,
        "the checks are green but too little of the 600 s tool limit is left to merge; nothing was merged",
        vec![],
    )
}

fn interrupted(gateway: &dyn Gateway, head: &str, checks: &[Settled]) -> Option<Flow> {
    let signal_number = gateway.signal()?;
    Some(ended(
        EXIT_SIGNAL_BASE + signal_number,
        "interrupted",
        head,
        checks,
        format!("signal {signal_number} received before the merge request; nothing was merged"),
        vec![],
    ))
}

/// How `flow` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    pub exit: i32,
    pub status: &'static str,
    pub sha: String,
    pub checks: Vec<Settled>,
    pub why: Option<String>,
    pub next: Vec<String>,
    /// The pull request was already merged when `ship` started.
    pub already_merged: bool,
    /// Rounds of reading the checks.
    pub polls: u32,
    /// Time from the first line the verb ran to the end of the flow.
    pub elapsed: Duration,
}

fn ended(
    exit: i32,
    status: &'static str,
    sha: &str,
    checks: &[Settled],
    why: impl Into<String>,
    next: Vec<String>,
) -> Flow {
    Flow {
        exit,
        status,
        sha: sha.to_string(),
        checks: checks.to_vec(),
        why: Some(why.into()),
        next,
        already_merged: false,
        polls: 0,
        elapsed: Duration::ZERO,
    }
}

/// Whether this run merged the pull request or found it merged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MergedBy {
    ThisRun,
    Earlier,
}

fn merged(sha: &str, checks: &[Settled], by: MergedBy) -> Flow {
    Flow {
        exit: EXIT_MERGED,
        status: "merged",
        sha: sha.to_string(),
        checks: checks.to_vec(),
        why: None,
        next: Vec::new(),
        already_merged: by == MergedBy::Earlier,
        polls: 0,
        elapsed: Duration::ZERO,
    }
}

/// GitHub check runs through `ship::github_outcome`.
pub(crate) fn github_reports(records: &[CheckRecord]) -> Vec<Report> {
    records
        .iter()
        .map(|record| {
            ship::github_report(
                &record.context,
                &record.status,
                record.conclusion.as_deref(),
                record.at,
            )
        })
        .collect()
}

/// Forgejo commit statuses through `ship::forgejo_outcome`.
pub(crate) fn forgejo_reports(records: &[CheckRecord]) -> Vec<Report> {
    records
        .iter()
        .map(|record| ship::forgejo_report(&record.context, &record.status, record.at))
        .collect()
}

fn names_where(settled: &[Settled], wanted: Outcome) -> Vec<&str> {
    settled
        .iter()
        .filter(|s| s.outcome == wanted)
        .map(|s| s.context.as_str())
        .collect()
}

fn summary(settled: &[Settled]) -> String {
    let count = |wanted| names_where(settled, wanted).len();
    format!(
        "{} checks: {} pass, {} pending, {} red",
        settled.len(),
        count(Outcome::Pass),
        count(Outcome::Pending),
        count(Outcome::Red)
    )
}

pub(crate) fn short_sha(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

/// Say what became of the `requests`-th merge request from the pull request
/// as read right after it.
fn verdict(
    head: &str,
    checks: &[Settled],
    reply: &MergeReply,
    view: Result<PrView, String>,
    requests: u32,
) -> Flow {
    match (reply, view) {
        (_, Ok(pr)) if pr.state == PrState::Merged && pr.head_sha == head => {
            merged(head, checks, MergedBy::ThisRun)
        }
        (_, Ok(pr)) if pr.state == PrState::Merged => ended(
            EXIT_REFUSED,
            "foreign-merge",
            head,
            checks,
            format!(
                "merged at another head {}, not the judged {}",
                short_sha(&pr.head_sha),
                short_sha(head)
            ),
            vec![],
        ),
        // Still open at the judged head: the rounds ran out.
        (MergeReply::Raced(detail), Ok(pr)) if pr.state == PrState::Open && pr.head_sha == head => {
            ended(
                EXIT_REFUSED,
                "rejected",
                head,
                checks,
                retryable_refusals(detail, requests),
                vec![format!("{BIN} ship")],
            )
        }
        // A refusal read back as moved, closed or unreadable: the forge said
        // no, so nothing merged.
        (MergeReply::Rejected(why) | MergeReply::Raced(why), _) => ended(
            EXIT_REFUSED,
            "rejected",
            head,
            checks,
            format!("the forge refused the merge: {}", one_line(why)),
            vec![format!("{BIN} ship")],
        ),
        (MergeReply::Accepted | MergeReply::Unknown(_), Ok(_)) => ended(
            EXIT_UNKNOWN,
            "unknown",
            head,
            checks,
            "the merge was requested but the pull request does not read as merged",
            vec!["read the pull request, then re-run: greengate ship".to_string()],
        ),
        (MergeReply::Accepted | MergeReply::Unknown(_), Err(e)) => ended(
            EXIT_UNKNOWN,
            "unknown",
            head,
            checks,
            format!("the merge was requested and the outcome could not be read: {e}"),
            vec!["read the pull request, then re-run: greengate ship".to_string()],
        ),
    }
}

/// "the forge refused the merge 3 times with a retryable answer ...: <detail>"
fn retryable_refusals(detail: &str, requests: u32) -> String {
    let times = if requests == 1 {
        "once".to_string()
    } else {
        format!("{requests} times")
    };
    format!(
        "the forge refused the merge {times} with a retryable answer (HTTP 409 or 405): {}",
        one_line(detail)
    )
}

/// A forge's answer as one `why:` line: whitespace collapsed, at most
/// [`MAX_DETAIL_CHARS`] characters, cut on a character boundary.
fn one_line(detail: &str) -> String {
    let collapsed = detail.split_whitespace().collect::<Vec<_>>().join(" ");
    match collapsed.char_indices().nth(MAX_DETAIL_CHARS) {
        Some((cut, _)) => format!("{}...", &collapsed[..cut]),
        None => collapsed,
    }
}

/// What the merge rounds have asked of the forge so far.
#[derive(Debug, PartialEq, Eq)]
enum Prior {
    /// No merge request yet: a signal still ends 130/143, nothing merged.
    NoRequest,
    /// `requests` merge requests, each refused as [`MergeReply::Raced`] and
    /// read back open at the judged head, the last with `detail`.
    Refused { detail: String, requests: u32 },
}

impl Prior {
    /// An exit 12 after the rounds: `why` leads, and the refusals so far
    /// follow it.
    fn ended(&self, status: &'static str, head: &str, checks: &[Settled], why: &str) -> Flow {
        let why = match self {
            Prior::NoRequest => why.to_string(),
            Prior::Refused { detail, requests } => {
                format!("{why}; {}", retryable_refusals(detail, *requests))
            }
        };
        ended(
            EXIT_REFUSED,
            status,
            head,
            checks,
            why,
            vec![format!("{BIN} ship")],
        )
    }
}

/// A signal between merge rounds. Before any merge request it ends 130/143,
/// nothing merged. After one, read back as still open, it ends exit 12, so
/// 130 and 143 keep meaning "before the merge request".
fn stopped_between_rounds(
    gateway: &dyn Gateway,
    head: &str,
    checks: &[Settled],
    prior: &Prior,
) -> Option<Flow> {
    match prior {
        Prior::NoRequest => interrupted(gateway, head, checks),
        Prior::Refused { .. } => {
            let signal_number = gateway.signal()?;
            Some(prior.ended(
                "rejected",
                head,
                checks,
                &format!("signal {signal_number} received between merge rounds"),
            ))
        }
    }
}

/// The re-read before a merge round, its failed reads retried at the first
/// interval. `Err` ends the flow: no room, a signal, or no good read.
fn reread_before_merge(
    gateway: &dyn Gateway,
    head: &str,
    checks: &[Settled],
    first_interval: Duration,
    prior: &Prior,
) -> Result<PrView, Box<Flow>> {
    let mut view_failures = 0u32;
    loop {
        // Re-read, merge request and verify read must all still fit.
        if !room_to_merge(gateway, Duration::ZERO, 2) {
            return Err(Box::new(no_room_to_merge(head, checks)));
        }
        match gateway.view() {
            Ok(pr) => return Ok(pr),
            Err(e) if view_failures + 1 < MAX_FAILED_ROUNDS => {
                view_failures += 1;
                gateway.note(&format!(
                    "pull request read failed ({view_failures}/{MAX_FAILED_ROUNDS}): {e}"
                ));
                if let Some(stopped) = stopped_between_rounds(gateway, head, checks, prior) {
                    return Err(Box::new(stopped));
                }
                gateway.pause(jittered(first_interval, gateway.jitter()));
            }
            Err(e) => {
                let why = format!("cannot re-read the pull request before the merge: {e}");
                return Err(Box::new(match prior {
                    Prior::NoRequest => {
                        ended(EXIT_BLOCKED, "unreadable", head, checks, why, vec![])
                    }
                    // The last request was read back open: nothing merged.
                    Prior::Refused { .. } => prior.ended("rejected", head, checks, &why),
                }));
            }
        }
    }
}

/// One merge request pinned to the judged head, read back at once. `Ok` is a
/// refusal a sibling merge explains, read back open, with a round left after
/// `round`: the rounds go on. `Err` ends the flow with the request's verdict.
fn request_merge(
    gateway: &dyn Gateway,
    head: &str,
    checks: &[Settled],
    prior: &Prior,
    round: u32,
) -> Result<Prior, Box<Flow>> {
    if *prior == Prior::NoRequest {
        if let Some(stopped) = interrupted(gateway, head, checks) {
            return Err(Box::new(stopped));
        }
        if !gateway.merge_enabled() {
            return Err(Box::new(ended(
                EXIT_ENVIRONMENT,
                "environment",
                head,
                checks,
                "merging on Forgejo is off",
                vec![format!("git config {FORGEJO_MERGE_KEY} true")],
            )));
        }
    }
    // The merge request and the verify read must both still fit.
    if !room_to_merge(gateway, Duration::ZERO, 1) {
        return Err(Box::new(no_room_to_merge(head, checks)));
    }
    let limit = gateway.merge_deadline();
    let patience = if limit > call_deadline() {
        format!(
            "; this can take up to {}s, and a signal waits for it and its read-back",
            limit.as_secs()
        )
    } else {
        String::new()
    };
    gateway.note(&format!(
        "merging {} pinned to the judged head{patience}",
        short_sha(head)
    ));
    let reply = gateway.merge(head);
    let requests = match prior {
        Prior::NoRequest => 1,
        Prior::Refused { requests, .. } => requests + 1,
    };
    let view = gateway.view();
    let read_open = matches!(&view, Ok(pr) if pr.state == PrState::Open && pr.head_sha == head);
    match reply {
        MergeReply::Raced(detail) if read_open && round < MERGE_ROUNDS => {
            Ok(Prior::Refused { detail, requests })
        }
        reply => {
            let flow = verdict(head, checks, &reply, view, requests);
            if let Some(signal_number) = gateway.signal() {
                gateway.note(&format!(
                    "signal {signal_number} arrived after the merge request; verification finished first"
                ));
            }
            Err(Box::new(flow))
        }
    }
}

/// Up to [`MERGE_ROUNDS`] rounds of re-read, then merge pinned to the judged
/// head and read back. A round goes on to the next only when the pull request
/// reads open at the judged head and either is not mergeable yet (Forgejo
/// reports that while it re-tests a pull request whose base moved) or the
/// forge refused the merge as [`MergeReply::Raced`].
fn merge_rounds(
    gateway: &dyn Gateway,
    head: &str,
    checks: &[Settled],
    first_interval: Duration,
) -> Flow {
    let mut interval = first_interval;
    let mut prior = Prior::NoRequest;
    let mut round = 1;
    loop {
        let pr = match reread_before_merge(gateway, head, checks, first_interval, &prior) {
            Ok(pr) => pr,
            Err(stopped) => return *stopped,
        };
        if pr.state == PrState::Merged && pr.head_sha == head {
            return merged(head, checks, MergedBy::ThisRun);
        }
        if pr.state != PrState::Open || pr.head_sha != head {
            return ended(
                EXIT_REFUSED,
                "head-moved",
                head,
                checks,
                format!(
                    "the pull request changed before the merge (head {}, judged {})",
                    short_sha(&pr.head_sha),
                    short_sha(head)
                ),
                vec!["greengate ship".to_string()],
            );
        }
        let retry = if pr.conflicting {
            if round == MERGE_ROUNDS {
                return prior.ended("conflicting", head, checks, &still_unmergeable_why());
            }
            format!("not mergeable ({round}/{MERGE_ROUNDS}), forge may be re-testing")
        } else {
            prior = match request_merge(gateway, head, checks, &prior, round) {
                Ok(refused) => refused,
                Err(done) => return *done,
            };
            format!("merge lost a race with another merge ({round}/{MERGE_ROUNDS})")
        };
        let wait = jittered(interval, gateway.jitter());
        interval = interval.mul_f64(1.5);
        if let Some(stopped) = stopped_between_rounds(gateway, head, checks, &prior) {
            return stopped;
        }
        // The pause, then a whole round (re-read, merge, read-back), must fit.
        if !room_to_merge(gateway, wait, 2) {
            return no_room_to_merge(head, checks);
        }
        gateway.note(&format!(
            "{retry}; retrying in {}s",
            (wait.as_millis() + 500) / 1000
        ));
        gateway.pause(wait);
        if let Some(stopped) = stopped_between_rounds(gateway, head, checks, &prior) {
            return stopped;
        }
        round += 1;
    }
}

fn announce(gateway: &dyn Gateway, head: &str, count: Option<usize>, wait: Duration) {
    // What is left of `--wait`: the reads before this line may have paused.
    let left = wait.saturating_sub(gateway.elapsed());
    let check_count = count.map_or_else(|| "?".to_string(), |total| total.to_string());
    gateway.note(&format!(
        "waiting on {check_count} checks for {}, deadline {} ({}s left)",
        short_sha(head),
        gateway.clock_deadline(left),
        left.as_secs()
    ));
    gateway.note(&format!(
        "next: if this call is cut off, re-run: {}",
        gateway.rerun_command()
    ));
}

/// Open and not mergeable without GitHub's `DIRTY`, which names a real
/// conflict. Forgejo answers this while it re-tests a pull request whose base
/// moved.
fn may_be_retesting(view: &PrView) -> bool {
    view.state == PrState::Open && view.conflicting && view.merge_state != MergeState::Conflicted
}

fn note_merging_off(gateway: &dyn Gateway) {
    gateway.note(&format!(
        "merging on Forgejo is off ({FORGEJO_MERGE_KEY}): the checks are read and judged, nothing is merged"
    ));
}

/// The opening read, repeated while it says [`may_be_retesting`], at most
/// [`MERGE_ROUNDS`] reads in all. A failed re-read counts and keeps the view
/// before it. `Err` ends the flow: a signal, the last read failed, or every
/// read showed it not mergeable.
// holds-until: a re-test outlasts these ~12.5 s on a live Forgejo; then wait
// against `--wait` instead.
fn settle_opening_view(
    gateway: &dyn Gateway,
    mut view: PrView,
    first_interval: Duration,
) -> Result<PrView, Box<Flow>> {
    let mut interval = first_interval;
    let mut reads = 1;
    let mut last_error = None;
    while may_be_retesting(&view) && reads < MERGE_ROUNDS {
        if let Some(stopped) = interrupted(gateway, &view.head_sha, &[]) {
            return Err(Box::new(stopped));
        }
        if reads == 1 && !gateway.merge_enabled() {
            note_merging_off(gateway);
        }
        let pause = jittered(interval, gateway.jitter());
        interval = interval.mul_f64(1.5);
        gateway.note(&format!(
            "not mergeable ({reads}/{MERGE_ROUNDS}), forge may be re-testing; retrying in {}s",
            (pause.as_millis() + 500) / 1000
        ));
        gateway.pause(pause);
        if let Some(stopped) = interrupted(gateway, &view.head_sha, &[]) {
            return Err(Box::new(stopped));
        }
        reads += 1;
        match gateway.view() {
            Ok(next) => {
                view = next;
                last_error = None;
            }
            Err(e) => {
                gateway.note(&format!(
                    "pull request read failed ({reads}/{MERGE_ROUNDS}): {e}"
                ));
                last_error = Some(e);
            }
        }
        // A signal during the read. A read that settled the question still
        // counts: a merged pull request ends 0.
        if last_error.is_some() || may_be_retesting(&view) {
            if let Some(stopped) = interrupted(gateway, &view.head_sha, &[]) {
                return Err(Box::new(stopped));
            }
        }
    }
    match last_error {
        Some(e) => Err(Box::new(ended(
            EXIT_BLOCKED,
            "unreadable",
            &view.head_sha,
            &[],
            format!("cannot re-read the pull request: {e}"),
            vec![gateway.rerun_command()],
        ))),
        None if may_be_retesting(&view) => Err(Box::new(ended(
            EXIT_REFUSED,
            "conflicting",
            &view.head_sha,
            &[],
            still_unmergeable_why(),
            vec![
                gateway.rerun_command(),
                "if it is a real conflict, rebase onto the base and push first".to_string(),
            ],
        ))),
        None => Ok(view),
    }
}

fn still_unmergeable_why() -> String {
    format!("the pull request still reads as not mergeable after {MERGE_ROUNDS} reads: a merge conflict, or the forge is still re-testing it")
}

/// With no checks reported, a conflicting pull request will never get any:
/// end it as not mergeable.
fn conflict_verdict(view: &PrView, head: &str) -> Option<Flow> {
    (view.conflicting || view.merge_state == MergeState::Conflicted).then(|| {
        ended(
            EXIT_REFUSED,
            "conflicting",
            head,
            &[],
            "no checks reported and the pull request has a merge conflict",
            vec![],
        )
    })
}

/// Poll to the deadline, decide, merge pinned to the judged head and verify.
/// Nothing is merged on any exit but 0, 12 after a rejection, and 13. The
/// poll interval starts at `first_interval` and grows by 1.5 to `max_interval`.
pub fn flow(
    gateway: &dyn Gateway,
    wait: Duration,
    first_interval: Duration,
    max_interval: Duration,
) -> Flow {
    let mut polls = 0;
    let mut verdict = run_flow(gateway, wait, first_interval, max_interval, &mut polls);
    verdict.polls = polls;
    verdict.elapsed = gateway.elapsed();
    verdict
}

fn run_flow(
    gateway: &dyn Gateway,
    wait: Duration,
    first_interval: Duration,
    max_interval: Duration,
    polls: &mut u32,
) -> Flow {
    let mut interval = first_interval;
    let mut read_once = false;
    let initial_view = match gateway.view() {
        Ok(pr) => pr,
        Err(e) if names_no_such_pull_request(&e) => {
            return ended(
                EXIT_NOT_FOUND,
                "unknown",
                "",
                &[],
                format!("no such pull request: {e}"),
                vec![],
            )
        }
        Err(e) => {
            return ended(
                EXIT_ENVIRONMENT,
                "environment",
                "",
                &[],
                format!("cannot read the pull request: {e}"),
                vec![],
            )
        }
    };
    let paused = may_be_retesting(&initial_view);
    let initial_view = match settle_opening_view(gateway, initial_view, first_interval) {
        Ok(view) => view,
        Err(stopped) => return *stopped,
    };
    let head = initial_view.head_sha.clone();
    match initial_view.state {
        PrState::Merged => return merged(&head, &[], MergedBy::Earlier),
        PrState::ClosedUnmerged => {
            return ended(
                EXIT_REFUSED,
                "closed",
                &head,
                &[],
                "the pull request is closed without a merge",
                vec![],
            )
        }
        PrState::Open if initial_view.conflicting => {
            return ended(
                EXIT_REFUSED,
                "conflicting",
                &head,
                &[],
                "the pull request has a merge conflict",
                vec![],
            )
        }
        PrState::Open => {}
    }

    // Said first, so a caller who only wants the verdict learns now that no
    // merge will follow, instead of after the whole wait. The opening re-reads
    // already said it before their first pause.
    if !paused && !gateway.merge_enabled() {
        note_merging_off(gateway);
    }
    let mut announced = false;
    let mut reread_spent = false;
    let mut failed_rounds = 0u32;
    let mut last_line = String::new();
    let mut last_said = Duration::ZERO;
    let mut settled: Vec<Settled> = Vec::new();
    loop {
        if let Some(stopped) = interrupted(gateway, &head, &settled) {
            return stopped;
        }
        *polls += 1;
        match gateway.checks(&head) {
            Err(read_error) => {
                if !std::mem::replace(&mut announced, true) {
                    announce(gateway, &head, None, wait);
                }
                failed_rounds += 1;
                gateway.note(&format!(
                    "check read failed ({failed_rounds}/{MAX_FAILED_ROUNDS}): {read_error}"
                ));
                if failed_rounds >= MAX_FAILED_ROUNDS {
                    // 11 when an earlier read had worked, 1 when none had.
                    let (exit, status) = if read_once {
                        (EXIT_BLOCKED, "unreadable")
                    } else {
                        (EXIT_ENVIRONMENT, "environment")
                    };
                    return ended(
                        exit,
                        status,
                        &head,
                        &settled,
                        format!("checks could not be read {MAX_FAILED_ROUNDS} times in a row: {read_error}"),
                        vec![],
                    );
                }
            }
            Ok(reports) => {
                failed_rounds = 0;
                read_once = true;
                if !std::mem::replace(&mut announced, true) {
                    announce(gateway, &head, Some(reports.len()), wait);
                }
                // At the cap this round makes one forge call, not three: 570 s
                // plus one 25 s call stays inside the Bash tool's 600 s.
                if reports.is_empty() && gateway.elapsed() < wait && room_for(gateway, 3) {
                    // A failed read says nothing and the poll goes on. An UNKNOWN
                    // merge state is read once more after a pause.
                    let mut view = gateway.view().ok();
                    if !reread_spent
                        && room_for(gateway, 3)
                        && view
                            .as_ref()
                            .is_some_and(|view| view.merge_state == MergeState::Unknown)
                    {
                        reread_spent = true;
                        gateway.pause(UNKNOWN_REREAD.min(wait.saturating_sub(gateway.elapsed())));
                        view = gateway.view().ok();
                    }
                    if let Some(stopped) = view.and_then(|view| conflict_verdict(&view, &head)) {
                        return stopped;
                    }
                }
                settled = ship::dedupe(&reports);
                match ship::decide(&settled, Change::Code) {
                    Decision::Proceed => break,
                    Decision::Refuse {
                        kind: RefuseKind::Red,
                        ..
                    } => {
                        let failing = names_where(&settled, Outcome::Red).join(", ");
                        return ended(
                            EXIT_RED,
                            "red",
                            &head,
                            &settled,
                            format!("a check is red: {failing}"),
                            vec!["diagnose the failing check, push a fix, then re-run: greengate ship".to_string()],
                        );
                    }
                    // No check has reported yet: one may still start.
                    Decision::Refuse {
                        kind: RefuseKind::Blocked,
                        ..
                    } if settled.is_empty() => {}
                    Decision::Refuse {
                        kind: RefuseKind::Blocked,
                        reason,
                    } => {
                        let unreadable = names_where(&settled, Outcome::Blocked).join(", ");
                        return ended(
                            EXIT_BLOCKED,
                            "blocked",
                            &head,
                            &settled,
                            if unreadable.is_empty() {
                                reason.to_string()
                            } else {
                                format!("{reason}: {unreadable}")
                            },
                            vec![],
                        );
                    }
                    Decision::Pending => {}
                }
                let line = summary(&settled);
                let now = gateway.elapsed();
                // One line per change, at most one every 30 s; nothing new, nothing said.
                if last_line.is_empty()
                    || (line != last_line && now.saturating_sub(last_said) >= PROGRESS_EVERY)
                {
                    gateway.note(&line);
                    last_line = line;
                    last_said = now;
                }
            }
        }
        let elapsed = gateway.elapsed();
        if elapsed >= wait {
            if failed_rounds > 0 {
                // The cap ended on a failed read: nothing says the checks are pending.
                let (exit, status) = if read_once {
                    (EXIT_BLOCKED, "unreadable")
                } else {
                    (EXIT_ENVIRONMENT, "environment")
                };
                return ended(
                    exit,
                    status,
                    &head,
                    &settled,
                    format!("the last {failed_rounds} read(s) of the checks failed at the cap"),
                    vec![],
                );
            }
            let why = if settled.is_empty() {
                "no checks reported at the deadline".to_string()
            } else {
                let pending = names_where(&settled, Outcome::Pending).join(", ");
                format!("checks still pending at the deadline: {pending}")
            };
            return ended(EXIT_PENDING, "pending", &head, &settled, why, vec![]);
        }
        gateway.pause(jittered(interval, gateway.jitter()).min(wait - elapsed));
        interval = interval.mul_f64(1.5).min(max_interval);
    }

    merge_rounds(gateway, &head, &settled, first_interval)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    pr: Option<u64>,
    wait: Option<u64>,
    json: bool,
    help: bool,
}

/// The verb's one-line usage, printed by `--help` and named by a usage error.
fn usage_line() -> String {
    format!("{BIN} ship [<pr>] [--wait SECONDS] [--json]")
}

fn parse_options(args: &[OsString]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut words = args.iter().map(|a| a.to_string_lossy().into_owned());
    let seconds = |text: &str| {
        let value = text
            .parse::<u64>()
            .map_err(|_| format!("--wait needs a non-negative integer, got `{text}`"))?;
        if value > MAX_WAIT_SECONDS {
            return Err(format!(
                "--wait {value} is above {MAX_WAIT_SECONDS}: the Bash tool ends a call at 600 s, so a longer cap is no cap"
            ));
        }
        Ok(value)
    };
    // After `--` every word is an operand, whatever it starts with.
    let mut operands_only = false;
    while let Some(word) = words.next() {
        if !operands_only && word.starts_with('-') {
            if word == "--" {
                operands_only = true;
            } else if word == "--help" || word == "-h" {
                options.help = true;
            } else if word == "--json" {
                options.json = true;
            } else if word == "--wait" {
                let seconds_text = words.next().ok_or("--wait needs a number of seconds")?;
                options.wait = Some(seconds(&seconds_text)?);
            } else if let Some(seconds_text) = word.strip_prefix("--wait=") {
                options.wait = Some(seconds(seconds_text)?);
            } else {
                return Err(format!(
                    "unknown argument `{word}`; takes [<pr>] [--wait SECONDS] [--json]"
                ));
            }
        } else if options.pr.is_some() {
            return Err("takes at most one pull request".to_string());
        } else {
            let digits = word.strip_prefix('#').unwrap_or(&word);
            options.pr = Some(
                digits
                    .parse()
                    .map_err(|_| format!("`{word}` is not a pull request number"))?,
            );
        }
    }
    Ok(options)
}

pub(crate) enum Exec {
    Done {
        success: bool,
        /// The exit code; absent when a signal ended the child.
        code: Option<i32>,
        stdout: String,
        stderr: String,
    },
    /// Did not run, timed out or overflowed.
    Lost(String),
}

pub(crate) fn exec(program: &str, args: &[String], stdin: Stdin<'_>, dir: Option<&Path>) -> Exec {
    exec_within(program, args, stdin, dir, call_deadline())
}

/// [`exec`] with its own deadline: a read of several calls that share one, or
/// the merge request.
fn exec_within(
    program: &str,
    args: &[String],
    stdin: Stdin<'_>,
    dir: Option<&Path>,
    deadline: Duration,
) -> Exec {
    let mut command = Command::new(program);
    command
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1");
    live_ff::never_prompt(&mut command);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let limits = Limits {
        deadline,
        max_stream_bytes: MAX_STREAM_BYTES,
    };
    match run(&mut command, stdin, limits) {
        Ok(ChildRead::Exited { status, captured }) => Exec::Done {
            success: status.success(),
            code: status.code(),
            stdout: String::from_utf8_lossy(&captured.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&captured.stderr).trim().to_string(),
        },
        Ok(ChildRead::TimedOut(_)) => Exec::Lost(format!("{program} did not finish in time")),
        Ok(ChildRead::Overflowed(_)) => Exec::Lost(format!("{program} printed too much")),
        Err(e) => Exec::Lost(format!("{program} did not run: {e}")),
    }
}

pub(crate) fn git_output(args: &[&str]) -> Option<String> {
    let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
    match exec("git", &args, Stdin::Null, None) {
        Exec::Done {
            success: true,
            stdout,
            ..
        } if !stdout.is_empty() => Some(stdout),
        Exec::Done { .. } | Exec::Lost(_) => None,
    }
}

fn json_bool(field: Option<&Value>) -> Option<bool> {
    match field? {
        Value::Bool(flag) => Some(*flag),
        Value::Null | Value::Num(_) | Value::Str(_) | Value::Arr(_) | Value::Obj(_) => None,
    }
}

pub(crate) fn json_number(field: Option<&Value>) -> Option<u64> {
    match field? {
        Value::Num(text) => text.parse().ok(),
        Value::Null | Value::Bool(_) | Value::Str(_) | Value::Arr(_) | Value::Obj(_) => None,
    }
}

/// The forge through `gh`, `curl` and `git`.
pub struct CliGateway {
    remote: Remote,
    pr: u64,
    netrc: String,
    merge_enabled: bool,
    client_cert: Option<(String, Option<String>)>,
    started: Instant,
    /// `--wait` as typed, for the re-run line.
    rerun_wait: Option<u64>,
}

impl CliGateway {
    /// A gateway for reading only (`ci wait`): no merge is ever asked of it.
    pub(crate) fn for_reading(
        remote: Remote,
        pr: u64,
        netrc: String,
        client_cert: Option<(String, Option<String>)>,
    ) -> Self {
        CliGateway {
            remote,
            pr,
            netrc,
            merge_enabled: false,
            client_cert,
            started: Instant::now(),
            rerun_wait: None,
        }
    }

    pub(crate) fn netrc(&self) -> &str {
        &self.netrc
    }

    /// One read through `gh`, or through `curl` with the client certificate.
    pub(crate) fn read_forge(&self, program: &str, argv: Vec<String>) -> Result<String, String> {
        if program == "curl" {
            self.read_ok(program, &self.with_client_cert(argv))
        } else {
            self.read_ok(program, &argv)
        }
    }

    fn with_client_cert(&self, mut argv: Vec<String>) -> Vec<String> {
        if let Some((cert_path, key)) = &self.client_cert {
            argv.extend(["--cert".to_string(), cert_path.clone()]);
            if let Some(key) = key {
                argv.extend(["--key".to_string(), key.clone()]);
            }
        }
        argv
    }

    fn read_ok(&self, program: &str, argv: &[String]) -> Result<String, String> {
        self.read_ok_within(program, argv, call_deadline())
    }

    fn read_ok_within(
        &self,
        program: &str,
        argv: &[String],
        deadline: Duration,
    ) -> Result<String, String> {
        let hinted = |error: String| {
            with_cert_hint(
                error,
                over_curl(self.remote.kind),
                self.client_cert.is_some(),
            )
        };
        match exec_within(program, argv, Stdin::Null, None, deadline) {
            Exec::Done {
                success: true,
                stdout,
                ..
            } => Ok(stdout),
            Exec::Done { stderr, stdout, .. } => {
                Err(hinted(if stderr.is_empty() { stdout } else { stderr }))
            }
            Exec::Lost(why) => Err(hinted(why)),
        }
    }
}

pub(crate) fn parse_view(kind: ForgeKind, text: &str) -> Result<PrView, String> {
    let document = json_read::parse(text).ok_or("pull request response is not JSON")?;
    let missing = |field: &str| format!("pull request response has no usable `{field}`");
    match kind {
        ForgeKind::Github => {
            let state = match document.get("state").and_then(Value::as_str) {
                Some("OPEN") => PrState::Open,
                Some("MERGED") => PrState::Merged,
                Some("CLOSED") => PrState::ClosedUnmerged,
                _ => return Err(missing("state")),
            };
            let head_sha = document
                .get("headRefOid")
                .and_then(Value::as_str)
                .ok_or_else(|| missing("headRefOid"))?
                .to_string();
            Ok(PrView {
                state,
                head_sha,
                conflicting: document.get("mergeable").and_then(Value::as_str)
                    == Some("CONFLICTING"),
                merge_state: match document.get("mergeStateStatus").and_then(Value::as_str) {
                    Some("DIRTY") => MergeState::Conflicted,
                    Some("UNKNOWN") => MergeState::Unknown,
                    _ => MergeState::Other,
                },
            })
        }
        ForgeKind::Forgejo => {
            let merged = json_bool(document.get("merged")) == Some(true);
            let state = match document.get("state").and_then(Value::as_str) {
                _ if merged => PrState::Merged,
                Some("open") => PrState::Open,
                Some("closed") => PrState::ClosedUnmerged,
                _ => return Err(missing("state")),
            };
            let head_sha = document
                .get("head")
                .and_then(|head| head.get("sha"))
                .and_then(Value::as_str)
                .ok_or_else(|| missing("head.sha"))?
                .to_string();
            Ok(PrView {
                state,
                head_sha,
                conflicting: json_bool(document.get("mergeable")) == Some(false),
                merge_state: MergeState::Other,
            })
        }
    }
}

/// Pages read before a Forgejo head's statuses are called unreadable.
const FORGEJO_STATUS_MAX_PAGES: usize = 40;

impl CliGateway {
    /// Every status of a Forgejo head: the combined status is paged, so a
    /// head with more contexts than a page (an aggregate posted last among
    /// them) is read page by page until one comes back empty or repeats.
    fn forgejo_checks(&self, head_sha: &str) -> Result<Vec<Report>, String> {
        let mut records: Vec<CheckRecord> = Vec::new();
        // One call's time for the whole read, so paging never outlasts the
        // 25 s the verb's deadline arithmetic allows a checks read.
        let started = Instant::now();
        for page in 1..=FORGEJO_STATUS_MAX_PAGES {
            let remaining = call_deadline().saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(format!(
                    "Forgejo statuses of {head_sha} took too long to read"
                ));
            }
            let text = self.read_ok_within(
                "curl",
                &self.with_client_cert(forge::forgejo_status_argv(
                    &self.remote.host,
                    &self.remote.repo,
                    head_sha,
                    page,
                    &self.netrc,
                )),
                remaining,
            )?;
            let got = forge::parse_forgejo_status(&text).map_err(|e| e.to_string())?;
            let fresh: Vec<CheckRecord> =
                got.into_iter().filter(|r| !records.contains(r)).collect();
            if fresh.is_empty() {
                return Ok(forgejo_reports(&records));
            }
            records.extend(fresh);
        }
        Err(format!(
            "Forgejo statuses of {head_sha} run past {FORGEJO_STATUS_MAX_PAGES} pages"
        ))
    }
}

impl Gateway for CliGateway {
    fn view(&self) -> Result<PrView, String> {
        let text = match self.remote.kind {
            ForgeKind::Github => {
                self.read_ok("gh", &forge::gh_pr_view_argv(&self.remote.repo, self.pr))?
            }
            ForgeKind::Forgejo => self.read_ok(
                "curl",
                &self.with_client_cert(forge::forgejo_pr_view_argv(
                    &self.remote.host,
                    &self.remote.repo,
                    self.pr,
                    &self.netrc,
                )),
            )?,
        };
        parse_view(self.remote.kind, &text)
    }

    fn checks(&self, head_sha: &str) -> Result<Vec<Report>, String> {
        match self.remote.kind {
            ForgeKind::Github => {
                let argv = forge::gh_checks_argv(&self.remote.repo, head_sha);
                let text = self.read_ok("gh", &argv)?;
                forge::parse_gh_checks(&text)
                    .map(|records| github_reports(&records))
                    .map_err(|e| e.to_string())
            }
            ForgeKind::Forgejo => self.forgejo_checks(head_sha),
        }
    }

    fn merge_enabled(&self) -> bool {
        self.merge_enabled
    }

    fn merge(&self, head_sha: &str) -> MergeReply {
        let (program, argv, body) = match self.remote.kind {
            ForgeKind::Github => (
                "gh",
                forge::gh_merge_argv(&self.remote.repo, self.pr, head_sha),
                String::new(),
            ),
            ForgeKind::Forgejo => (
                "curl",
                self.with_client_cert(forge::forgejo_merge_argv(
                    &self.remote.host,
                    &self.remote.repo,
                    self.pr,
                    &self.netrc,
                )),
                forge::forgejo_merge_body(head_sha),
            ),
        };
        let stdin = if body.is_empty() {
            Stdin::Null
        } else {
            Stdin::Bytes(body.as_bytes())
        };
        match exec_within(program, &argv, stdin, None, self.merge_deadline()) {
            Exec::Done { success: true, .. } => MergeReply::Accepted,
            Exec::Done {
                code,
                stderr,
                stdout,
                ..
            } => classify_merge_failure(self.remote.kind, code, &stderr, &stdout),
            Exec::Lost(why) => MergeReply::Unknown(why),
        }
    }

    fn merge_deadline(&self) -> Duration {
        match self.remote.kind {
            ForgeKind::Github => call_deadline(),
            ForgeKind::Forgejo => deadline_of(FORGEJO_MERGE_DEADLINE_UNITS),
        }
    }

    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    fn pause(&self, how_long: Duration) {
        let until = Instant::now() + how_long;
        while self.signal().is_none() {
            let remaining = until.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            std::thread::sleep(remaining.min(SIGNAL_SLICE));
        }
    }

    fn clock_deadline(&self, wait: Duration) -> String {
        let deadline = std::time::SystemTime::now() + wait;
        let seconds = deadline
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let seconds_of_day = seconds % 86_400;
        format!(
            "{:02}:{:02}:{:02}+00:00",
            seconds_of_day / 3600,
            seconds_of_day % 3600 / 60,
            seconds_of_day % 60
        )
    }

    fn rerun_command(&self) -> String {
        rerun_line(self.pr, self.rerun_wait)
    }

    fn note(&self, line: &str) {
        say(line);
    }

    fn signal(&self) -> Option<i32> {
        match RECEIVED_SIGNAL.load(Ordering::SeqCst) {
            0 => None,
            signal_number => Some(signal_number),
        }
    }

    fn jitter(&self) -> f64 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        f64::from(nanos % 1000) / 1000.0
    }
}

/// Say what became of a merge request that did not succeed. Only an HTTP 4xx
/// answer is a rejection: curl's exit 22 (a 5xx reads as unknown) or a 4xx
/// in `gh`'s stderr. Anything else (a timeout, a lost connection, a 5xx, a
/// signal) leaves the outcome unknown until the pull request is read again.
fn classify_merge_failure(
    kind: ForgeKind,
    code: Option<i32>,
    stderr: &str,
    stdout: &str,
) -> MergeReply {
    let detail = if stdout.is_empty() { stderr } else { stdout };
    let status = http_status(stderr);
    let client_error = status.is_some_and(|http_code| (400..500).contains(&http_code));
    let rejected = match kind {
        ForgeKind::Forgejo => code == Some(CURL_HTTP_ERROR) && (client_error || status.is_none()),
        ForgeKind::Github => client_error,
    };
    if rejected && lost_race(kind, status, stderr, stdout) {
        MergeReply::Raced(detail.to_string())
    } else if rejected {
        MergeReply::Rejected(detail.to_string())
    } else {
        MergeReply::Unknown(format!(
            "the merge request failed without an answer: {detail}"
        ))
    }
}

/// Whether a 4xx refusal is one a sibling merge explains. Forgejo answers 409
/// to a push that lost a race (`PushRejected`, `merge push out of date`), and
/// 405 "Please try again later" while it re-tests a pull request whose base
/// moved. GitHub answers 405 "Base branch was modified". A 409 for a real
/// conflict or a moved head is caught by the read-back that follows.
fn lost_race(kind: ForgeKind, status: Option<u16>, stderr: &str, stdout: &str) -> bool {
    let text = format!("{stderr}\n{stdout}").to_lowercase();
    let names = |phrases: &[&str]| phrases.iter().any(|phrase| text.contains(phrase));
    match (kind, status) {
        (ForgeKind::Forgejo | ForgeKind::Github, Some(409)) => true,
        (ForgeKind::Forgejo, Some(405)) => {
            names(&["try again later", "mergeable state", "conflict checking"])
        }
        (ForgeKind::Github, Some(405)) => names(&["base branch was modified"]),
        // Any other status, or none: the 4xx stays a plain rejection.
        (ForgeKind::Forgejo | ForgeKind::Github, _) => false,
    }
}

/// curl's exit status for an HTTP error answer under `--fail`.
const CURL_HTTP_ERROR: i32 = 22;

/// The HTTP status a failed `gh api` (`(HTTP 422)`) or curl (`returned error:
/// 502`) names in its stderr.
pub(crate) fn http_status(stderr: &str) -> Option<u16> {
    ["(HTTP ", "returned error: "].iter().find_map(|marker| {
        let rest = &stderr[stderr.find(marker)? + marker.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (digits.len() == 3).then(|| digits.parse().ok())?
    })
}

pub(crate) const SIGNAL_SLICE: Duration = Duration::from_millis(200);

/// Set by [`on_signal`], read between poll rounds; 0 when none arrived.
pub(crate) static RECEIVED_SIGNAL: AtomicI32 = AtomicI32::new(0);

/// Async-signal-safe: one atomic store, no allocation, no lock, no wait.
extern "C" fn on_signal(signal_number: i32) {
    RECEIVED_SIGNAL.store(signal_number, Ordering::SeqCst);
}

/// Ignore SIGPIPE, so a closed stdout or stderr is an EPIPE error the writes
/// below swallow and the post-merge steps still finish; then catch SIGINT and
/// SIGTERM.
pub(crate) fn install_signal_handlers() {
    // SAFETY: SIG_IGN is a valid disposition.
    unsafe { libc_signal(SIGPIPE, SIG_IGN) };
    for signal_number in [SIGINT, SIGTERM] {
        // SAFETY: `on_signal` only stores to an atomic.
        unsafe { libc_signal(signal_number, on_signal as *const () as usize) };
    }
}

/// The length of one "second" of `--wait` and of the poll interval. The
/// override exists only in a build with debug assertions, which is the build
/// the integration tests run; a release binary does not contain the read.
#[cfg(debug_assertions)]
pub(crate) fn millis_per_unit() -> u64 {
    std::env::var(TIME_UNIT_ENV)
        .ok()
        .and_then(|text| text.parse::<u64>().ok())
        .unwrap_or(MILLIS_PER_UNIT)
}

#[cfg(not(debug_assertions))]
pub(crate) fn millis_per_unit() -> u64 {
    MILLIS_PER_UNIT
}

/// A closed pipe is expected and swallowed. Any other write failure is
/// reported on the other stream, whose own closed pipe is swallowed too.
fn swallow_broken_pipe(
    written: std::io::Result<()>,
    stream: &str,
    report: impl FnOnce(&str) -> std::io::Result<()>,
) {
    if let Err(write_error) = written {
        if write_error.kind() != ErrorKind::BrokenPipe {
            if let Err(again) = report(&format!("cannot write {stream}: {write_error}")) {
                // Both streams have failed, so there is nowhere left to say so:
                // a release build drops it, the exit code still carries the verdict.
                debug_assert_eq!(again.kind(), ErrorKind::BrokenPipe, "{again}");
            }
        }
    }
}

/// A stderr line with no prefix: the `rerun:` line a shell can copy.
fn say_bare(line: &str) {
    swallow_broken_pipe(writeln!(std::io::stderr(), "{line}"), "stderr", |note| {
        writeln!(std::io::stdout(), "{note}")
    });
}

pub(crate) fn say(line: &str) {
    swallow_broken_pipe(
        writeln!(std::io::stderr(), "{BIN}: ship: {line}"),
        "stderr",
        |note| writeln!(std::io::stdout(), "{BIN}: ship: {note}"),
    );
}

pub(crate) fn print_stdout(line: &str) {
    swallow_broken_pipe(writeln!(std::io::stdout(), "{line}"), "stdout", |note| {
        writeln!(std::io::stderr(), "{BIN}: ship: {note}")
    });
}

/// `line` cut to at most [`MAX_LINE_BYTES`], never inside a character.
fn fit_line(line: &str) -> &str {
    let mut end = line.len().min(MAX_LINE_BYTES);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    &line[..end]
}

fn outcome_word(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Pass => "pass",
        Outcome::Pending => "pending",
        Outcome::Red => "red",
        Outcome::Blocked => "blocked",
    }
}

/// What `--json` prints for a flow that ended: the contract's keys of
/// ADR-0114, with the former keys (`status`, `pr`, `sha`, `checks`, `live`)
/// beside them and inside `detail` for one release.
struct Report2<'a> {
    pr: u64,
    flow: &'a Flow,
    live: &'a str,
    cap_s: u64,
    rerun: Option<&'a str>,
}

/// Whether a failed read says the pull request is not there: GitHub's
/// "Could not resolve to a PullRequest" or an HTTP 404.
fn names_no_such_pull_request(error: &str) -> bool {
    error.contains("Could not resolve to a PullRequest") || http_status(error) == Some(404)
}

/// The contract's `state` for an exit.
fn state_word(exit: i32) -> &'static str {
    match exit {
        EXIT_MERGED => "ok",
        EXIT_RED => "bad",
        EXIT_BLOCKED | EXIT_REFUSED | EXIT_UNKNOWN => "blocked",
        EXIT_NOT_FOUND => "unknown",
        EXIT_PENDING => "pending",
        130 | 143 => "stopped",
        _ => "error",
    }
}

fn json_report(report: &Report2<'_>) -> String {
    let flow = report.flow;
    let checks: Vec<String> = flow
        .checks
        .iter()
        .map(|check| {
            format!(
                "{{\"name\":\"{}\",\"outcome\":\"{}\"}}",
                escape(&check.context),
                outcome_word(check.outcome)
            )
        })
        .collect();
    json_object(
        &Contract {
            state: state_word(flow.exit),
            elapsed_s: flow.elapsed.as_secs(),
            cap_s: report.cap_s,
            polls: flow.polls,
            why: flow.why.as_deref().unwrap_or(""),
            rerun: report.rerun.unwrap_or(""),
        },
        flow.status,
        flow.exit,
        report.pr,
        &flow.sha,
        &checks,
        report.live,
    )
}

/// The contract's keys that are not the former ones.
struct Contract<'a> {
    state: &'a str,
    elapsed_s: u64,
    cap_s: u64,
    polls: u32,
    why: &'a str,
    rerun: &'a str,
}

/// The one `--json` object every exit prints: `checks` are already-rendered
/// objects, every string field is escaped here.
fn json_object(
    contract: &Contract<'_>,
    status: &str,
    exit: i32,
    pr: u64,
    sha: &str,
    checks: &[String],
    live: &str,
) -> String {
    let former = format!(
        "\"status\":\"{}\",\"pr\":{pr},\"sha\":\"{}\",\"checks\":[{}],\"live\":\"{}\"",
        escape(status),
        escape(sha),
        checks.join(","),
        escape(live)
    );
    let rerun = if contract.rerun.is_empty() {
        String::new()
    } else {
        format!(",\"rerun\":\"{}\"", escape(contract.rerun))
    };
    format!(
        "{{\"verb\":\"greengate ship\",\"target\":\"{pr}\",\"state\":\"{}\",\"exit\":{exit},\"elapsed_s\":{},\"cap_s\":{},\"polls\":{},\"detail\":{{{former},\"why\":\"{}\"}},{former}{rerun}}}",
        contract.state,
        contract.elapsed_s,
        contract.cap_s,
        contract.polls,
        escape(contract.why),
    )
}

fn live_checkout() -> Option<String> {
    let worktree_listing = git_output(&["worktree", "list", "--porcelain"])?;
    let main_worktree_line = worktree_listing.lines().next()?;
    main_worktree_line
        .strip_prefix("worktree ")
        .map(str::to_string)
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Fast-forward the live checkout; the text for the `live:` clause, and the
/// full note for stderr when it was left alone.
fn fast_forward() -> String {
    let Some(dir) = live_checkout() else {
        return "left alone (no live checkout found)".to_string();
    };
    match live_ff::fast_forward_live(Path::new(&dir)) {
        live_ff::Outcome::FastForwarded => {
            let short_head =
                git_output(&["-C", &dir, "rev-parse", "--short", "HEAD"]).unwrap_or_default();
            format!("fast-forwarded to {short_head}")
        }
        live_ff::Outcome::LeftAlone(reason) => {
            say(&format!(
                "live: left alone ({reason}); run: git -C {} pull --ff-only",
                shell_quote(&dir)
            ));
            format!("left alone ({reason})")
        }
    }
}

pub(crate) fn config(key: &str) -> Option<String> {
    git_output(&["config", "--get", key])
}

/// The client certificate for a Forgejo behind mutual TLS: the git config
/// pair wins, else `SSL_CLIENT_CERT` (one file, certificate and key
/// together, as curl and npm read it). Nothing else is consulted.
pub(crate) fn client_cert_from(
    config: impl Fn(&str) -> Option<String>,
    env: impl Fn(&str) -> Option<String>,
) -> Option<(String, Option<String>)> {
    if let Some(cert) = config("greengate.ship.client-cert") {
        return Some((cert, config("greengate.ship.client-key")));
    }
    env("SSL_CLIENT_CERT")
        .filter(|path| !path.is_empty())
        .map(|path| (path, None))
}

/// What to do when a curl request fails in TLS and no client
/// certificate was configured: a bare curl error does not say.
const CLIENT_CERT_HINT: &str = "no client certificate is configured; if this forge needs one, run `git config --global greengate.ship.client-cert <crt>` and `git config --global greengate.ship.client-key <key>`, or export SSL_CLIENT_CERT=<pem file>";

/// Whether a forge is reached with curl: GitHub goes through `gh`, which the
/// client certificate settings do not touch; every other forge speaks the
/// Forgejo API over curl, behind mutual TLS or not as its operator chose.
pub(crate) fn over_curl(kind: ForgeKind) -> bool {
    kind != ForgeKind::Github
}

pub(crate) fn with_cert_hint(error: String, over_curl: bool, has_cert: bool) -> String {
    let tls = ["SSL", "TLS", "certificate", "handshake"]
        .iter()
        .any(|word| error.contains(word));
    if over_curl && !has_cert && tls {
        format!("{error} ({CLIENT_CERT_HINT})")
    } else {
        error
    }
}

fn fail(options: &Options, why: &str, next: &str, exit: i32) -> i32 {
    say(&format!("why: {why}"));
    if !next.is_empty() {
        say(&format!("next: {next}"));
    }
    if options.json {
        let status = if exit == EXIT_USAGE {
            "usage"
        } else if exit == EXIT_NOT_FOUND {
            "unknown"
        } else {
            "environment"
        };
        print_stdout(&json_object(
            &Contract {
                state: if exit == EXIT_NOT_FOUND {
                    "unknown"
                } else {
                    "error"
                },
                elapsed_s: 0,
                cap_s: options.wait.unwrap_or(DEFAULT_WAIT_SECONDS),
                polls: 0,
                why,
                rerun: "",
            },
            status,
            exit,
            options.pr.unwrap_or(0),
            "",
            &[],
            "",
        ));
    }
    exit
}

/// The smallest page the pull request list may be cut to by the forge.
const FORGEJO_PAGE_FLOOR: usize = 50;

/// Why the pull request of the current branch could not be named.
enum Resolve {
    /// The forge answered: this branch has no pull request. An unknown target.
    NoPullRequest(String),
    /// The question could not be asked or its answer not read.
    Failed(String),
}

fn resolve_pr(remote: &Remote, netrc: &str, cert_argv: &[String]) -> Result<u64, Resolve> {
    let branch = git_output(&["symbolic-ref", "--short", "HEAD"]).ok_or_else(|| {
        Resolve::Failed("no pull request given and HEAD is not on a branch".to_string())
    })?;
    match remote.kind {
        ForgeKind::Github => {
            let argv: Vec<String> = [
                "pr",
                "view",
                &branch,
                "--repo",
                &remote.repo,
                "--json",
                "number",
            ]
            .iter()
            .map(|word| (*word).to_string())
            .collect();
            let stdout = match exec("gh", &argv, Stdin::Null, None) {
                Exec::Done {
                    success: true,
                    stdout,
                    ..
                } => stdout,
                Exec::Done { stderr, .. } if stderr.contains("no pull requests found") => {
                    return Err(Resolve::NoPullRequest(format!(
                        "no pull request found for branch {branch}"
                    )));
                }
                Exec::Done { .. } | Exec::Lost(_) => {
                    return Err(Resolve::Failed(format!(
                        "cannot look up the pull request of branch {branch}"
                    )));
                }
            };
            json_read::parse(&stdout)
                .and_then(|view| json_number(view.get("number")))
                .ok_or_else(|| {
                    Resolve::Failed(format!("cannot read the pull request of branch {branch}"))
                })
        }
        ForgeKind::Forgejo => {
            let mut argv = forge::forgejo_pr_view_argv(&remote.host, &remote.repo, 0, netrc);
            argv.pop();
            argv.push(format!(
                "https://{}/api/v1/repos/{}/pulls?state=open&limit=100",
                remote.host, remote.repo
            ));
            argv.extend(cert_argv.iter().cloned());
            let stdout = match exec("curl", &argv, Stdin::Null, None) {
                Exec::Done {
                    success: true,
                    stdout,
                    ..
                } => stdout,
                Exec::Done { .. } | Exec::Lost(_) => {
                    return Err(Resolve::Failed(
                        "cannot list pull requests on the forge".to_string(),
                    ));
                }
            };
            let pulls = match json_read::parse(&stdout) {
                Some(Value::Arr(pulls)) => pulls,
                Some(
                    Value::Null | Value::Bool(_) | Value::Num(_) | Value::Str(_) | Value::Obj(_),
                )
                | None => {
                    return Err(Resolve::Failed(
                        "pull request list is not a JSON array".to_string(),
                    ));
                }
            };
            let found = pulls.iter().find(|candidate| {
                candidate
                    .get("head")
                    .and_then(|head| head.get("ref"))
                    .and_then(Value::as_str)
                    == Some(branch.as_str())
            });
            let Some(candidate) = found else {
                // holds-until: the list is paged and Forgejo may cap a page at 50
                // (MAX_RESPONSE_ITEMS): a page that long may hide the branch.
                return Err(if pulls.len() >= FORGEJO_PAGE_FLOOR {
                    Resolve::Failed(format!(
                        "no pull request of branch {branch} among the first {FORGEJO_PAGE_FLOOR} open ones"
                    ))
                } else {
                    Resolve::NoPullRequest(format!(
                        "no open pull request found for branch {branch}"
                    ))
                });
            };
            json_number(candidate.get("number")).ok_or_else(|| {
                Resolve::Failed(format!("cannot read the pull request of branch {branch}"))
            })
        }
    }
}

pub(crate) fn netrc_path() -> Result<String, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set, so ~/.netrc cannot be found")?;
    Ok(Path::new(&home)
        .join(".netrc")
        .to_string_lossy()
        .into_owned())
}

pub(crate) fn check_netrc(path: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = std::fs::metadata(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    forge::check_netrc_mode(metadata.permissions().mode()).map_err(|e| e.to_string())
}

pub fn command(args: &[OsString]) -> i32 {
    // The cap runs on the monotonic clock from the first line the verb runs.
    let started = Instant::now();
    install_signal_handlers();
    let mut options = match parse_options(args) {
        Ok(options) => options,
        Err(why) => {
            let json = args.iter().any(|a| a == "--json");
            return fail(
                &Options {
                    json,
                    ..Options::default()
                },
                &why,
                &usage_line(),
                EXIT_USAGE,
            );
        }
    };
    if options.help {
        print_stdout(&usage_line());
        return 0;
    }
    let Some(url) = git_output(&["remote", "get-url", "origin"]) else {
        return fail(
            &options,
            "cannot read the origin remote",
            "run inside a clone with an origin",
            EXIT_ENVIRONMENT,
        );
    };
    let kind_override =
        config("greengate.ship.forge").and_then(|setting| ForgeKind::from_config(&setting));
    let remote = match forge::parse_remote(&url, kind_override) {
        Ok(remote) => remote,
        Err(e) => {
            return fail(
                &options,
                &e.to_string(),
                "git config greengate.ship.forge github|forgejo",
                EXIT_ENVIRONMENT,
            )
        }
    };

    let merge_enabled = remote.kind == ForgeKind::Github
        || config(FORGEJO_MERGE_KEY)
            .is_some_and(|setting| matches!(setting.as_str(), "on" | "true" | "1" | "yes"));
    let mut netrc = String::new();
    let mut cert_argv: Vec<String> = Vec::new();
    let mut client_cert = None;
    if remote.kind == ForgeKind::Forgejo {
        netrc = match netrc_path().and_then(|path| check_netrc(&path).map(|()| path)) {
            Ok(path) => path,
            Err(why) => return fail(&options, &why, "chmod 600 ~/.netrc", EXIT_ENVIRONMENT),
        };
        if let Some((cert_path, key)) = client_cert_from(config, |name| std::env::var(name).ok()) {
            cert_argv.extend(["--cert".to_string(), cert_path.clone()]);
            if let Some(key) = &key {
                cert_argv.extend(["--key".to_string(), key.clone()]);
            }
            client_cert = Some((cert_path, key));
        }
    }

    if options.pr.is_none() {
        match resolve_pr(&remote, &netrc, &cert_argv) {
            Ok(pr) => options.pr = Some(pr),
            Err(Resolve::NoPullRequest(why)) => {
                return fail(&options, &why, &format!("{BIN} ship <pr>"), EXIT_NOT_FOUND);
            }
            Err(Resolve::Failed(why)) => {
                let why = with_cert_hint(why, over_curl(remote.kind), !cert_argv.is_empty());
                return fail(
                    &options,
                    &why,
                    &format!("{BIN} ship <pr>"),
                    EXIT_ENVIRONMENT,
                );
            }
        }
    }
    let pr = options.pr.unwrap_or(0);
    let ms_per_unit = millis_per_unit();
    let wait = Duration::from_millis(
        options
            .wait
            .unwrap_or(DEFAULT_WAIT_SECONDS)
            .saturating_mul(ms_per_unit),
    );
    let first_interval = Duration::from_millis(FIRST_INTERVAL_UNITS * ms_per_unit);
    let max_interval = Duration::from_millis(MAX_INTERVAL_UNITS * ms_per_unit);
    let gateway = CliGateway {
        remote,
        pr,
        netrc,
        merge_enabled,
        client_cert,
        started,
        rerun_wait: options.wait,
    };
    let verdict = flow(&gateway, wait, first_interval, max_interval);
    conclude(&options, pr, &verdict)
}

fn conclude(options: &Options, pr: u64, verdict: &Flow) -> i32 {
    let live = if verdict.exit == EXIT_MERGED {
        fast_forward()
    } else {
        String::new()
    };
    if let Some(why) = &verdict.why {
        say(&format!("why: {why}"));
    }
    for line in &verdict.next {
        say(&format!("next: {line}"));
    }
    let rerun = (verdict.exit == EXIT_PENDING || verdict.exit > EXIT_SIGNAL_BASE)
        .then(|| rerun_line(pr, options.wait));
    if options.json {
        print_stdout(&json_report(&Report2 {
            pr,
            flow: verdict,
            live: &live,
            cap_s: options.wait.unwrap_or(DEFAULT_WAIT_SECONDS),
            rerun: rerun.as_deref(),
        }));
    } else if verdict.exit == EXIT_MERGED {
        let verb = if verdict.already_merged {
            "already merged"
        } else {
            "merged"
        };
        let line = format!("{verb} #{pr} {}; live: {live}", short_sha(&verdict.sha));
        print_stdout(fit_line(&line));
    }
    // Last on stderr, after the JSON object and the verdict lines.
    if let Some(command) = &rerun {
        say_bare(&format!("rerun: {command}"));
    }
    verdict.exit
}

/// The exact command that waits again: `--wait` only when it is not the default.
fn rerun_line(pr: u64, wait: Option<u64>) -> String {
    match wait {
        Some(seconds) if seconds != DEFAULT_WAIT_SECONDS => {
            format!("{BIN} ship {pr} --wait {seconds}")
        }
        _ => format!("{BIN} ship {pr}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    struct Script {
        views: RefCell<Vec<Result<PrView, String>>>,
        rounds: RefCell<Vec<Result<Vec<Report>, String>>>,
        notes: RefCell<Vec<String>>,
        reply: MergeReply,
        /// Replies given before `reply`, one per merge request.
        replies: RefCell<VecDeque<MergeReply>>,
        merges: RefCell<u32>,
        clock: RefCell<Duration>,
        pauses: RefCell<Vec<Duration>>,
        signal: RefCell<Option<i32>>,
        signal_on_merge: Option<i32>,
        signal_on_pause: Option<i32>,
        /// Raised during the view call of this number, from 1.
        signal_on_view: Option<(u32, i32)>,
        viewed: RefCell<u32>,
        merge_allowed: bool,
        /// What each view and merge call adds to the fake clock.
        call_cost: Duration,
        /// The merge request's limit when it is not a read's.
        merge_limit: Option<Duration>,
        jitter: f64,
        /// The head asked about by each check read and each merge request.
        checked: RefCell<Vec<String>>,
        merged_heads: RefCell<Vec<String>>,
        /// What each `waiting on` line was given as the time left.
        deadlines: RefCell<Vec<Duration>>,
    }

    impl Script {
        fn new(
            rounds: Vec<Result<Vec<Report>, String>>,
            views: Vec<Result<PrView, String>>,
        ) -> Self {
            Script {
                views: RefCell::new(views),
                rounds: RefCell::new(rounds),
                notes: RefCell::new(Vec::new()),
                reply: MergeReply::Accepted,
                replies: RefCell::new(VecDeque::new()),
                merges: RefCell::new(0),
                clock: RefCell::new(Duration::ZERO),
                pauses: RefCell::new(Vec::new()),
                signal: RefCell::new(None),
                signal_on_merge: None,
                signal_on_pause: None,
                signal_on_view: None,
                viewed: RefCell::new(0),
                merge_allowed: true,
                call_cost: Duration::ZERO,
                merge_limit: None,
                jitter: 0.0,
                checked: RefCell::new(Vec::new()),
                merged_heads: RefCell::new(Vec::new()),
                deadlines: RefCell::new(Vec::new()),
            }
        }
    }

    impl Gateway for Script {
        fn view(&self) -> Result<PrView, String> {
            *self.clock.borrow_mut() += self.call_cost;
            *self.viewed.borrow_mut() += 1;
            if let Some((call, signal_number)) = self.signal_on_view {
                if *self.viewed.borrow() == call {
                    *self.signal.borrow_mut() = Some(signal_number);
                }
            }
            let mut views = self.views.borrow_mut();
            if views.len() > 1 {
                views.remove(0)
            } else {
                views[0].clone()
            }
        }
        fn checks(&self, sha: &str) -> Result<Vec<Report>, String> {
            self.checked.borrow_mut().push(sha.into());
            let mut rounds = self.rounds.borrow_mut();
            if rounds.len() > 1 {
                rounds.remove(0)
            } else {
                rounds[0].clone()
            }
        }
        fn merge_enabled(&self) -> bool {
            self.merge_allowed
        }
        fn merge(&self, sha: &str) -> MergeReply {
            self.merged_heads.borrow_mut().push(sha.into());
            *self.merges.borrow_mut() += 1;
            *self.clock.borrow_mut() += self.call_cost;
            if let Some(signal_number) = self.signal_on_merge {
                *self.signal.borrow_mut() = Some(signal_number);
            }
            self.replies
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| self.reply.clone())
        }
        fn merge_deadline(&self) -> Duration {
            self.merge_limit.unwrap_or_else(call_deadline)
        }
        fn elapsed(&self) -> Duration {
            *self.clock.borrow()
        }
        fn pause(&self, how_long: Duration) {
            self.pauses.borrow_mut().push(how_long);
            *self.clock.borrow_mut() += how_long;
            if let Some(signal_number) = self.signal_on_pause {
                *self.signal.borrow_mut() = Some(signal_number);
            }
        }
        fn jitter(&self) -> f64 {
            self.jitter
        }
        fn clock_deadline(&self, left: Duration) -> String {
            self.deadlines.borrow_mut().push(left);
            "12:00:00+00:00".to_string()
        }
        fn rerun_command(&self) -> String {
            "greengate ship 7".to_string()
        }
        fn note(&self, line: &str) {
            self.notes.borrow_mut().push(line.to_string());
        }
        fn signal(&self) -> Option<i32> {
            *self.signal.borrow()
        }
    }

    fn open(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Open,
            head_sha: sha.into(),
            conflicting: false,
            merge_state: MergeState::Other,
        })
    }

    fn merged_at(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Merged,
            head_sha: sha.into(),
            conflicting: false,
            merge_state: MergeState::Other,
        })
    }

    #[test]
    fn a_forgejo_status_with_no_timestamp_blocks_as_exit_11_naming_the_context() {
        let reports = forgejo_reports(&[
            record("ci", "success", None, 5),
            CheckRecord {
                context: "lint".into(),
                status: "success".into(),
                conclusion: None,
                at: None,
            },
        ]);
        let script = Script::new(vec![Ok(reports)], vec![open(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_BLOCKED, "blocked"));
        assert!(verdict.why.unwrap().contains("lint"));
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn the_merge_gate_off_refuses_only_the_merge_after_the_checks_are_judged() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA)],
        );
        script.merge_allowed = false;
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_ENVIRONMENT, "environment")
        );
        assert_eq!(*script.merges.borrow(), 0);
        let mut red = Script::new(
            vec![Ok(vec![check("build", Outcome::Red)])],
            vec![open(SHA)],
        );
        red.merge_allowed = false;
        assert_eq!(run_script(&red, 3600).exit, EXIT_RED);
    }

    fn check(name: &str, outcome: Outcome) -> Report {
        Report {
            context: name.into(),
            outcome,
            at: 100,
        }
    }

    fn record(name: &str, status: &str, conclusion: Option<&str>, at: u64) -> CheckRecord {
        CheckRecord {
            context: name.into(),
            status: status.into(),
            conclusion: conclusion.map(str::to_string),
            at: Some(at),
        }
    }

    const SHA: &str = "0123456789abcdef";
    const OTHER_SHA: &str = "fedcba9876543210";

    fn run_script(script: &Script, wait: u64) -> Flow {
        flow(
            script,
            Duration::from_secs(wait),
            Duration::from_secs(5),
            Duration::from_secs(30),
        )
    }

    #[test]
    fn a_red_check_exits_10_without_a_merge_request() {
        let script = Script::new(
            vec![Ok(vec![
                check("build", Outcome::Red),
                check("lint", Outcome::Pass),
            ])],
            vec![open(SHA)],
        );
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.exit, EXIT_RED);
        assert!(verdict.why.unwrap().contains("build"));
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_pending_check_at_the_deadline_exits_75_without_a_merge_request() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pending)])],
            vec![open(SHA)],
        );
        let verdict = run_script(&script, 60);
        assert_eq!(verdict.exit, EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
        assert!(*script.clock.borrow() >= Duration::from_secs(60));
    }

    #[test]
    fn wait_zero_reads_once_and_exits_75_when_pending() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pending)])],
            vec![open(SHA)],
        );
        assert_eq!(run_script(&script, 0).exit, EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn five_unreadable_rounds_with_no_good_read_exit_1() {
        let script = Script::new(vec![Err("boom".into())], vec![open(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_ENVIRONMENT, "environment")
        );
        assert_eq!(verdict.polls, 5);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn five_unreadable_rounds_after_a_good_read_exit_11() {
        let script = Script::new(
            vec![
                Ok(vec![check("build", Outcome::Pending)]),
                Err("boom".into()),
            ],
            vec![open(SHA)],
        );
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_BLOCKED, "unreadable"));
        assert_eq!(verdict.polls, 6);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn the_poll_interval_starts_at_5_grows_by_half_to_30_and_is_jittered() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pending)])],
            vec![open(SHA)],
        );
        let verdict = run_script(&script, 200);
        let pauses: Vec<f64> = script
            .pauses
            .borrow()
            .iter()
            .map(Duration::as_secs_f64)
            .collect();
        // The test gateway's jitter is 0.0: each interval is scaled by 0.8.
        let close = |left: f64, right: f64| (left - right).abs() < 1e-9;
        for (got, want) in pauses.iter().zip([4.0, 6.0, 9.0, 13.5, 20.25]) {
            assert!(close(*got, want), "{pauses:?}");
        }
        assert!(pauses[5..pauses.len() - 1].iter().all(|p| close(*p, 24.0)));
        // The last sleep is cut to the time left, so the cap is never passed.
        assert_eq!(*script.clock.borrow(), Duration::from_secs(200));
        assert_eq!(verdict.elapsed, Duration::from_secs(200));
        assert_eq!(verdict.exit, EXIT_PENDING);
    }

    #[test]
    fn a_pull_request_that_does_not_exist_exits_3() {
        let script = Script::new(
            vec![Ok(vec![])],
            vec![Err(
                "GraphQL: Could not resolve to a PullRequest with the number of 99.".into(),
            )],
        );
        let verdict = run_script(&script, 60);
        assert_eq!((verdict.exit, verdict.status), (EXIT_NOT_FOUND, "unknown"));
        assert_eq!(state_word(verdict.exit), "unknown");
        let other = Script::new(vec![Ok(vec![])], vec![Err("dns failure".into())]);
        assert_eq!(run_script(&other, 60).exit, EXIT_ENVIRONMENT);
    }

    #[test]
    fn a_failed_reread_before_the_merge_is_retried_five_times_then_ends_11() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), Err("down".into())],
        );
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_BLOCKED, "unreadable"));
        assert_eq!(script.pauses.borrow().len(), 4);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn green_checks_with_no_room_for_three_calls_end_75_without_a_merge() {
        // Every call takes its full 25 s; the checks went green at 560 s.
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), open(SHA), merged_at(SHA)],
        );
        script.call_cost = Duration::from_secs(25);
        *script.clock.borrow_mut() = Duration::from_secs(535);
        let verdict = run_script(&script, 570);
        assert_eq!((verdict.exit, verdict.status), (EXIT_PENDING, "pending"));
        assert_eq!(*script.merges.borrow(), 0);
        assert!(script.elapsed() < Duration::from_secs(600));
    }

    #[test]
    fn a_reread_that_overruns_leaves_no_room_for_the_merge_request() {
        // Calls take 30 s, over their 25 s deadline: the opening read ends at
        // 518 s, the re-read passes the three-call guard and ends at 548 s,
        // and the merge request and verify read (50 s) no longer fit.
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        script.call_cost = Duration::from_secs(30);
        *script.clock.borrow_mut() = Duration::from_secs(488);
        let verdict = run_script(&script, 570);
        assert_eq!((verdict.exit, verdict.status), (EXIT_PENDING, "pending"));
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_slow_forge_that_leaves_room_merges_and_stays_under_600_s() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), merged_at(SHA)],
        );
        script.call_cost = Duration::from_secs(25);
        *script.clock.borrow_mut() = Duration::from_secs(300);
        let verdict = run_script(&script, 540);
        assert_eq!(verdict.exit, EXIT_MERGED);
        assert!(script.elapsed() < Duration::from_secs(600));
    }

    #[test]
    fn a_retried_reread_with_no_room_left_ends_75_without_merging() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), Err("slow".into()), open(SHA), merged_at(SHA)],
        );
        script.call_cost = Duration::from_secs(25);
        // The first re-read fits at 520 s (495 s plus the opening read) and fails; its retry, after the
        // pause, no longer leaves room for the merge and the verify read.
        *script.clock.borrow_mut() = Duration::from_secs(495);
        let verdict = run_script(&script, 570);
        assert_eq!(verdict.exit, EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
        assert!(script.elapsed() < Duration::from_secs(600));
    }

    /// A script whose merge request may take the Forgejo limit, started at
    /// `at` seconds; each view and merge call costs `call_cost` seconds.
    fn long_merge(views: Vec<Result<PrView, String>>, at: u64, call_cost: u64) -> Script {
        let mut script = Script::new(vec![Ok(vec![check("build", Outcome::Pass)])], views);
        script.merge_limit = Some(Duration::from_secs(305));
        script.call_cost = Duration::from_secs(call_cost);
        *script.clock.borrow_mut() = Duration::from_secs(at);
        script
    }

    #[test]
    fn a_long_merge_starts_only_while_all_of_it_fits() {
        // 595 s less the re-read (25), the merge (305) and the verify read (25).
        let views = || vec![open(SHA), open(SHA), merged_at(SHA)];
        let fits = long_merge(views(), 240, 0);
        assert_eq!(run_script(&fits, 570).exit, EXIT_MERGED);
        assert_eq!(*fits.merges.borrow(), 1);

        let late = long_merge(views(), 241, 0);
        let verdict = run_script(&late, 570);
        assert_eq!((verdict.exit, verdict.status), (EXIT_PENDING, "pending"));
        assert_eq!(*late.merges.borrow(), 0);
    }

    #[test]
    fn with_merging_off_no_time_is_kept_for_a_long_merge() {
        let mut script = long_merge(vec![open(SHA)], 241, 0);
        script.merge_allowed = false;
        let verdict = run_script(&script, 570);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_ENVIRONMENT, "environment")
        );
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_reread_that_overruns_leaves_no_room_for_a_long_merge() {
        // The re-read starts at 240 s, in time, and ends at 270 s: the merge
        // and the verify read (330 s) no longer fit.
        let script = long_merge(vec![open(SHA), open(SHA), merged_at(SHA)], 210, 30);
        assert_eq!(run_script(&script, 570).exit, EXIT_PENDING);
        assert_eq!(*script.viewed.borrow(), 2);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_long_merge_that_lost_a_race_is_not_asked_again_without_room() {
        let mut script = long_merge(vec![open(SHA)], 240, 0);
        script.reply = raced();
        assert_eq!(run_script(&script, 570).exit, EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 1);
        assert!(script.pauses.borrow().is_empty());
    }

    #[test]
    fn the_note_before_a_long_merge_names_its_limit() {
        let merging = |script: &Script| {
            assert_eq!(run_script(script, 570).exit, EXIT_MERGED);
            let notes = script.notes.borrow();
            let found = notes.iter().find(|note| note.starts_with("merging "));
            found.expect("a note before the merge").clone()
        };
        let views = || vec![open(SHA), open(SHA), merged_at(SHA)];
        assert_eq!(
            merging(&long_merge(views(), 0, 0)),
            "merging 0123456 pinned to the judged head; this can take up to 305s, and a signal waits for it and its read-back"
        );
        assert_eq!(
            merging(&Script::new(green(), views())),
            "merging 0123456 pinned to the judged head"
        );
    }

    #[test]
    fn only_a_forgejo_merge_gets_the_longer_deadline() {
        let limit = |url: &str| {
            let remote = forge::parse_remote(url, None).unwrap();
            CliGateway::for_reading(remote, 7, String::new(), None).merge_deadline()
        };
        assert_eq!(limit("https://github.com/a/b"), call_deadline());
        assert_eq!(
            limit("https://git.example.org/a/b"),
            Duration::from_secs(305)
        );
    }

    #[test]
    fn jitter_scales_an_interval_by_twenty_percent_either_way() {
        let ten = Duration::from_secs(10);
        assert_eq!(jittered(ten, 0.0), Duration::from_secs(8));
        assert_eq!(jittered(ten, 1.0), Duration::from_secs(12));
        assert_eq!(jittered(ten, 0.5), ten);
    }

    #[test]
    fn green_checks_merge_and_verify() {
        let script = Script::new(
            vec![
                Ok(vec![check("build", Outcome::Pending)]),
                Ok(vec![check("build", Outcome::Pass)]),
            ],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
        assert!(!verdict.already_merged);
    }

    #[test]
    fn an_already_merged_pr_is_not_merged_again() {
        let script = Script::new(vec![Ok(vec![])], vec![merged_at(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.already_merged), (EXIT_MERGED, true));
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_moved_head_before_the_merge_exits_12() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open("fedcba9876543210")],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn an_unreadable_outcome_after_the_merge_exits_13() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), Err("down".into())],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_UNKNOWN);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_foreign_merge_exits_12() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at("fedcba9876543210")],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
    }

    #[test]
    fn a_rejected_merge_exits_12() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), open(SHA)],
        );
        script.reply = MergeReply::Rejected("policy".into());
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
    }

    #[test]
    fn a_rejected_merge_that_landed_anyway_exits_0() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        script.reply = MergeReply::Rejected("policy".into());
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
    }

    #[test]
    fn a_rejected_merge_that_landed_at_another_head_exits_12() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at(OTHER_SHA)],
        );
        script.reply = MergeReply::Rejected("policy".into());
        let flow = run_script(&script, 3600);
        assert_eq!(flow.exit, EXIT_REFUSED);
        assert_eq!(flow.status, "foreign-merge");
    }

    #[test]
    fn a_signal_before_the_merge_request_exits_143_without_merging() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA)],
        );
        *script.signal.borrow_mut() = Some(SIGTERM);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.exit, 143);
        assert_eq!(*script.merges.borrow(), 0);
        assert!(verdict.next.is_empty());
    }

    #[test]
    fn a_sigint_before_the_merge_request_exits_130() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pending)])],
            vec![open(SHA)],
        );
        *script.signal.borrow_mut() = Some(SIGINT);
        assert_eq!(run_script(&script, 3600).exit, 130);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_signal_after_the_merge_request_still_verifies() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        script.signal_on_merge = Some(SIGINT);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_signal_after_an_unreadable_merge_outcome_exits_13() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), Err("down".into())],
        );
        script.signal_on_merge = Some(SIGTERM);
        assert_eq!(run_script(&script, 3600).exit, EXIT_UNKNOWN);
    }

    #[test]
    fn an_unknown_github_conclusion_blocks_the_merge() {
        let reports = github_reports(&[
            record("build", "completed", Some("success"), 10),
            record("lint", "completed", Some("mystery"), 10),
        ]);
        let script = Script::new(vec![Ok(reports)], vec![open(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.exit, EXIT_BLOCKED);
        assert_eq!(verdict.status, "blocked");
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_newer_failure_beats_an_older_success_by_real_timestamps() {
        let reports = github_reports(&[
            record("ci", "completed", Some("failure"), 200),
            record("ci", "completed", Some("success"), 100),
        ]);
        let script = Script::new(vec![Ok(reports)], vec![open(SHA)]);
        assert_eq!(run_script(&script, 3600).exit, EXIT_RED);
        let newer_success = github_reports(&[
            record("ci", "completed", Some("failure"), 100),
            record("ci", "completed", Some("success"), 200),
        ]);
        let script = Script::new(
            vec![Ok(newer_success)],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
    }

    #[test]
    fn forgejo_statuses_go_through_forgejo_outcome() {
        let reports = forgejo_reports(&[
            record("ci", "success", None, 1),
            record("lint", "bogus", None, 1),
        ]);
        assert_eq!(reports[0].outcome, Outcome::Pass);
        assert_eq!(reports[1].outcome, Outcome::Blocked);
        assert_eq!(reports[1].at, 1);
    }

    #[test]
    fn a_failed_merge_request_is_unknown_unless_the_forge_answered_4xx() {
        let rejected = |kind, code, stderr| {
            matches!(
                classify_merge_failure(kind, code, stderr, ""),
                MergeReply::Rejected(_)
            )
        };
        assert!(rejected(
            ForgeKind::Forgejo,
            Some(22),
            "curl: (22) returned error: 405"
        ));
        assert!(rejected(ForgeKind::Forgejo, Some(22), ""));
        assert!(rejected(
            ForgeKind::Github,
            Some(1),
            "gh: Validation Failed (HTTP 422)"
        ));
        assert!(!rejected(
            ForgeKind::Forgejo,
            Some(22),
            "curl: (22) returned error: 502"
        ));
        assert!(!rejected(
            ForgeKind::Forgejo,
            Some(28),
            "curl: (28) timed out"
        ));
        assert!(!rejected(ForgeKind::Forgejo, None, ""));
        assert!(!rejected(
            ForgeKind::Github,
            Some(1),
            "gh: Bad Gateway (HTTP 502)"
        ));
        assert!(!rejected(
            ForgeKind::Github,
            Some(1),
            "dial tcp: i/o timeout"
        ));
    }

    #[test]
    fn an_unknown_merge_reply_exits_13_and_a_4xx_rejection_exits_12() {
        let views = || vec![open(SHA), open(SHA), open(SHA)];
        let mut script = Script::new(vec![Ok(vec![check("build", Outcome::Pass)])], views());
        script.reply = classify_merge_failure(ForgeKind::Forgejo, Some(28), "timed out", "");
        assert_eq!(run_script(&script, 3600).exit, EXIT_UNKNOWN);
        let mut script = Script::new(vec![Ok(vec![check("build", Outcome::Pass)])], views());
        script.reply = classify_merge_failure(ForgeKind::Forgejo, Some(22), "", "");
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
    }

    fn unmergeable(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Open,
            head_sha: sha.into(),
            conflicting: true,
            merge_state: MergeState::Other,
        })
    }

    fn raced() -> MergeReply {
        MergeReply::Raced("PushRejected with remote message: incorrect old value provided".into())
    }

    fn green() -> Vec<Result<Vec<Report>, String>> {
        vec![Ok(vec![check("build", Outcome::Pass)])]
    }

    fn race_notes(script: &Script) -> usize {
        script
            .notes
            .borrow()
            .iter()
            .filter(|note| note.contains("lost a race"))
            .count()
    }

    #[test]
    fn a_merge_that_lost_a_race_is_asked_again_and_merges() {
        // Opening read, round 1 re-read and read-back, round 2 re-read and read-back.
        let script = Script::new(
            green(),
            vec![open(SHA), open(SHA), open(SHA), open(SHA), merged_at(SHA)],
        );
        script.replies.borrow_mut().push_back(raced());
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 2);
        assert_eq!(race_notes(&script), 1);
        assert!(script
            .notes
            .borrow()
            .iter()
            .any(|note| note == "merge lost a race with another merge (1/3); retrying in 4s"));
    }

    #[test]
    fn three_lost_races_end_12_rejected_naming_the_retries() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_REFUSED, "rejected"));
        assert_eq!(*script.merges.borrow(), 3);
        assert_eq!(race_notes(&script), 2);
        let why = verdict.why.unwrap();
        assert!(why.starts_with(
            "the forge refused the merge 3 times with a retryable answer (HTTP 409 or 405): PushRejected"
        ));
        assert_eq!(verdict.next, vec!["greengate ship".to_string()]);
        // 5 s then 7.5 s, jittered down by 20 %.
        assert_eq!(
            *script.pauses.borrow(),
            vec![Duration::from_secs(4), Duration::from_secs(6)]
        );
    }

    #[test]
    fn a_lost_race_read_back_as_merged_ends_0_or_foreign() {
        let mut script = Script::new(green(), vec![open(SHA), open(SHA), merged_at(SHA)]);
        script.reply = raced();
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
        let mut script = Script::new(green(), vec![open(SHA), open(SHA), merged_at(OTHER_SHA)]);
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_REFUSED, "foreign-merge")
        );
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_lost_race_with_an_unreadable_read_back_ends_12_not_13() {
        let mut script = Script::new(green(), vec![open(SHA), open(SHA), Err("down".into())]);
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_REFUSED, "rejected"));
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_signal_after_a_lost_race_ends_12_never_130_or_143() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        script.signal_on_merge = Some(SIGTERM);
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_REFUSED, "rejected"));
        assert!(verdict.why.unwrap().starts_with(
            "signal 15 received between merge rounds; the forge refused the merge once"
        ));
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_pull_request_read_as_not_mergeable_is_read_again_then_merged() {
        let script = Script::new(
            green(),
            vec![open(SHA), unmergeable(SHA), open(SHA), merged_at(SHA)],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
        assert!(script
            .notes
            .borrow()
            .iter()
            .any(|note| note == "not mergeable (1/3), forge may be re-testing; retrying in 4s"));
    }

    #[test]
    fn a_pull_request_not_mergeable_three_times_ends_12_conflicting() {
        let script = Script::new(green(), vec![open(SHA), unmergeable(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_REFUSED, "conflicting")
        );
        assert!(verdict
            .why
            .unwrap()
            .contains("or the forge is still re-testing it"));
        assert_eq!(verdict.next, vec!["greengate ship".to_string()]);
        assert_eq!(*script.merges.borrow(), 0);
    }

    fn dirty(sha: &str) -> Result<PrView, String> {
        unmergeable(sha).map(|view| PrView {
            merge_state: MergeState::Conflicted,
            ..view
        })
    }

    fn note_at(script: &Script, needle: &str) -> Option<usize> {
        script
            .notes
            .borrow()
            .iter()
            .position(|note| note.contains(needle))
    }

    #[test]
    fn a_first_read_not_mergeable_three_times_ends_12_with_both_next_lines() {
        let script = Script::new(green(), vec![unmergeable(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_REFUSED, "conflicting")
        );
        assert!(verdict.why.unwrap().contains("still re-testing it"));
        assert_eq!(
            verdict.next,
            vec![
                "greengate ship 7".to_string(),
                "if it is a real conflict, rebase onto the base and push first".to_string(),
            ]
        );
        assert_eq!(
            *script.pauses.borrow(),
            vec![Duration::from_secs(4), Duration::from_secs(6)]
        );
        assert!(script.checked.borrow().is_empty());
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_first_read_conflicting_and_dirty_ends_12_without_a_pause() {
        let script = Script::new(green(), vec![dirty(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_REFUSED, "conflicting")
        );
        assert!(script.pauses.borrow().is_empty());
    }

    #[test]
    fn a_new_head_on_a_re_read_is_the_one_checked_and_merged() {
        let script = Script::new(
            green(),
            vec![
                unmergeable(SHA),
                open(OTHER_SHA),
                open(OTHER_SHA),
                merged_at(OTHER_SHA),
            ],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
        assert_eq!(*script.checked.borrow(), vec![OTHER_SHA.to_string()]);
        assert_eq!(*script.merged_heads.borrow(), vec![OTHER_SHA.to_string()]);
    }

    #[test]
    fn a_red_new_head_on_a_re_read_exits_10() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Red)])],
            vec![unmergeable(SHA), open(OTHER_SHA)],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_RED);
        assert_eq!(*script.checked.borrow(), vec![OTHER_SHA.to_string()]);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_re_read_showing_merged_or_closed_ends_without_reading_checks() {
        let script = Script::new(green(), vec![unmergeable(SHA), merged_at(SHA)]);
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
        assert!(script.checked.borrow().is_empty());
        let closed = unmergeable(SHA).map(|view| PrView {
            state: PrState::ClosedUnmerged,
            ..view
        });
        let script = Script::new(green(), vec![unmergeable(SHA), closed]);
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_REFUSED, "closed"));
        assert!(script.checked.borrow().is_empty());
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn one_failed_re_read_is_noted_and_the_next_one_merges() {
        let script = Script::new(
            green(),
            vec![
                unmergeable(SHA),
                Err("down".into()),
                open(SHA),
                open(SHA),
                merged_at(SHA),
            ],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
        assert!(note_at(&script, "pull request read failed (2/3): down").is_some());
    }

    #[test]
    fn a_failed_last_re_read_ends_11_with_the_rerun_line() {
        let script = Script::new(green(), vec![unmergeable(SHA), Err("down".into())]);
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_BLOCKED, "unreadable"));
        assert_eq!(
            verdict.why.unwrap(),
            "cannot re-read the pull request: down"
        );
        assert_eq!(verdict.next, vec!["greengate ship 7".to_string()]);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_signal_in_the_first_read_pause_ends_143() {
        let mut script = Script::new(green(), vec![unmergeable(SHA)]);
        script.signal_on_pause = Some(SIGTERM);
        assert_eq!(run_script(&script, 3600).exit, 143);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_signal_during_the_last_first_read_ends_143_not_11_or_12() {
        for last in [unmergeable(SHA), Err("killed".into())] {
            let mut script = Script::new(green(), vec![unmergeable(SHA), unmergeable(SHA), last]);
            script.signal_on_view = Some((3, SIGTERM));
            assert_eq!(run_script(&script, 3600).exit, 143);
            assert_eq!(*script.merges.borrow(), 0);
        }
    }

    #[test]
    fn a_signal_during_a_read_that_shows_merged_still_ends_0() {
        let mut script = Script::new(green(), vec![unmergeable(SHA), merged_at(SHA)]);
        script.signal_on_view = Some((2, SIGTERM));
        assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
    }

    #[test]
    fn wait_zero_still_reads_a_re_tested_pull_request_again() {
        let script = Script::new(
            green(),
            vec![unmergeable(SHA), open(SHA), open(SHA), merged_at(SHA)],
        );
        assert_eq!(run_script(&script, 0).exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
        assert_eq!(*script.deadlines.borrow(), vec![Duration::ZERO]);
    }

    #[test]
    fn the_waiting_line_gives_the_time_left_after_the_first_read_pauses() {
        let script = Script::new(
            green(),
            vec![
                unmergeable(SHA),
                unmergeable(SHA),
                open(SHA),
                open(SHA),
                merged_at(SHA),
            ],
        );
        assert_eq!(run_script(&script, 540).exit, EXIT_MERGED);
        assert_eq!(*script.deadlines.borrow(), vec![Duration::from_secs(530)]);
        assert!(note_at(&script, "(530s left)").is_some());
    }

    #[test]
    fn merging_off_is_said_once_before_the_first_retry() {
        let mut script = Script::new(green(), vec![unmergeable(SHA), open(SHA)]);
        script.merge_allowed = false;
        run_script(&script, 3600);
        let off = note_at(&script, "merging on Forgejo is off").unwrap();
        assert!(off < note_at(&script, "retrying in").unwrap());
        let said = script
            .notes
            .borrow()
            .iter()
            .filter(|note| note.contains("merging on Forgejo is off ("))
            .count();
        assert_eq!(said, 1);
    }

    #[test]
    fn the_first_reads_and_the_merge_rounds_have_separate_budgets() {
        for (jitter, total) in [(0.0, 20), (1.0, 30)] {
            let mut script = Script::new(
                green(),
                vec![
                    unmergeable(SHA),
                    unmergeable(SHA),
                    open(SHA),
                    open(SHA),
                    open(SHA),
                    open(SHA),
                    open(SHA),
                    open(SHA),
                    merged_at(SHA),
                ],
            );
            script.jitter = jitter;
            script.replies.borrow_mut().push_back(raced());
            script.replies.borrow_mut().push_back(raced());
            assert_eq!(run_script(&script, 3600).exit, EXIT_MERGED);
            assert_eq!(*script.merged_heads.borrow(), vec![SHA.to_string(); 3]);
            let pauses = script.pauses.borrow();
            assert_eq!(pauses.len(), 4);
            assert_eq!(pauses.iter().sum::<Duration>(), Duration::from_secs(total));
        }
    }

    #[test]
    fn a_lost_race_then_a_conflict_ends_12_conflicting_naming_the_race() {
        let mut script = Script::new(
            green(),
            vec![open(SHA), open(SHA), open(SHA), unmergeable(SHA)],
        );
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.exit, verdict.status),
            (EXIT_REFUSED, "conflicting")
        );
        assert!(verdict
            .why
            .unwrap()
            .contains("re-testing it; the forge refused the merge once with a retryable answer"));
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn an_unreadable_reread_after_a_lost_race_ends_12_not_11() {
        let mut script = Script::new(
            green(),
            vec![open(SHA), open(SHA), open(SHA), Err("down".into())],
        );
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_REFUSED, "rejected"));
        assert!(verdict.why.unwrap().starts_with(
            "cannot re-read the pull request before the merge: down; the forge refused"
        ));
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_lost_race_read_back_at_a_moved_head_ends_as_a_plain_refusal() {
        let mut script = Script::new(green(), vec![open(SHA), open(SHA), open(OTHER_SHA)]);
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_REFUSED, "rejected"));
        assert!(verdict
            .why
            .unwrap()
            .starts_with("the forge refused the merge: PushRejected"));
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_signal_in_a_pause_before_any_merge_request_ends_143() {
        let mut script = Script::new(green(), vec![open(SHA), unmergeable(SHA)]);
        script.signal_on_pause = Some(SIGTERM);
        assert_eq!(run_script(&script, 3600).exit, 143);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_pause_that_does_not_fit_the_deadline_ends_75_after_one_request() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        // 520 s + 3 calls of 25 s fit 595 s; the 4 s pause before round 2 does not.
        *script.clock.borrow_mut() = Duration::from_secs(520);
        let verdict = run_script(&script, 3600);
        assert_eq!((verdict.exit, verdict.status), (EXIT_PENDING, "pending"));
        assert_eq!(*script.merges.borrow(), 1);
        assert!(script.pauses.borrow().is_empty());
    }

    #[test]
    fn a_long_refusal_is_one_line_cut_on_a_character_boundary() {
        let body = format!(
            "{{\"message\":\"PushRejected\nwith  {}\"}}",
            "é".repeat(200)
        );
        let line = one_line(&body);
        assert!(!line.contains('\n'));
        assert_eq!(line.chars().count(), MAX_DETAIL_CHARS + 3);
        assert!(line.ends_with("..."));
        assert_eq!(one_line("short  answer"), "short answer");
    }

    #[test]
    fn a_refusal_a_sibling_merge_explains_is_raced() {
        let raced = |kind, stderr: &str, stdout: &str| {
            matches!(
                classify_merge_failure(kind, Some(22), stderr, stdout),
                MergeReply::Raced(_)
            )
        };
        let curl = |code: u16| format!("curl: (22) The requested URL returned error: {code}");
        assert!(raced(
            ForgeKind::Forgejo,
            &curl(409),
            "{\"message\":\"PushRejected with remote message: incorrect old value provided\"}"
        ));
        assert!(raced(
            ForgeKind::Forgejo,
            &curl(405),
            "{\"message\":\"Please try again later\",\"url\":\"https://forge/api/swagger\"}"
        ));
        assert!(!raced(
            ForgeKind::Forgejo,
            &curl(405),
            "{\"message\":\"User not allowed to merge PR\"}"
        ));
        assert!(!raced(
            ForgeKind::Forgejo,
            &curl(405),
            "{\"message\":\"Work in progress PRs cannot be merged\"}"
        ));
        assert!(!raced(
            ForgeKind::Forgejo,
            &curl(403),
            "{\"message\":\"Please try again later\"}"
        ));
        let gh = |stderr: &str, stdout: &str| {
            matches!(
                classify_merge_failure(ForgeKind::Github, Some(1), stderr, stdout),
                MergeReply::Raced(_)
            )
        };
        assert!(gh(
            "gh: Base branch was modified. Review and try the merge again. (HTTP 405)",
            ""
        ));
        assert!(gh(
            "gh: Base branch was modified. Review and try the merge again. (HTTP 405)",
            "{\"message\":\"Base branch was modified.\",\"status\":\"405\"}"
        ));
        assert!(gh("gh: Head branch was modified. (HTTP 409)", ""));
        assert!(!gh("gh: Pull Request is not mergeable (HTTP 405)", ""));
    }

    fn view_in(merge_state: MergeState) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Open,
            head_sha: SHA.into(),
            conflicting: false,
            merge_state,
        })
    }

    #[test]
    fn zero_checks_on_a_dirty_pull_request_exit_12() {
        let script = Script::new(
            vec![Ok(vec![])],
            vec![open(SHA), view_in(MergeState::Conflicted)],
        );
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.exit, EXIT_REFUSED);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn zero_checks_and_an_unknown_state_are_read_once_more() {
        let script = Script::new(
            vec![Ok(vec![])],
            vec![
                open(SHA),
                view_in(MergeState::Unknown),
                view_in(MergeState::Conflicted),
            ],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
        assert!(*script.clock.borrow() >= UNKNOWN_REREAD);
    }

    #[test]
    fn zero_checks_at_the_deadline_say_so_and_exit_75() {
        let script = Script::new(vec![Ok(vec![])], vec![open(SHA)]);
        let verdict = run_script(&script, 30);
        assert_eq!(verdict.exit, EXIT_PENDING);
        assert!(verdict.why.unwrap().contains("no checks reported"));
    }

    #[test]
    fn the_first_lines_name_the_checks_the_deadline_and_the_rerun() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Red)])],
            vec![open(SHA)],
        );
        run_script(&script, 3600);
        let notes = script.notes.borrow();
        assert_eq!(
            notes[0],
            "waiting on 1 checks for 0123456, deadline 12:00:00+00:00 (3600s left)"
        );
        assert_eq!(
            notes[1],
            "next: if this call is cut off, re-run: greengate ship 7"
        );
    }

    #[test]
    fn the_final_line_is_cut_on_a_character_boundary() {
        let line = format!("mm{}", "\u{e9}".repeat(60));
        assert!(!line.is_char_boundary(MAX_LINE_BYTES));
        let cut = fit_line(&line);
        assert!(cut.len() <= MAX_LINE_BYTES);
        assert!(line.starts_with(cut));
        assert_eq!(fit_line("short"), "short");
        let wide = "\u{754c}".repeat(40);
        assert_eq!(fit_line(&wide).chars().count(), 26);
    }

    #[test]
    fn http_status_reads_gh_and_curl_stderr() {
        assert_eq!(http_status("gh: Not Mergeable (HTTP 405)"), Some(405));
        assert_eq!(
            http_status("curl: (22) The requested URL returned error: 502"),
            Some(502)
        );
        assert_eq!(http_status("timeout"), None);
    }

    #[test]
    fn options_parse() {
        let args = |words: &[&str]| -> Vec<OsString> { words.iter().map(OsString::from).collect() };
        assert_eq!(
            parse_options(&args(&["12", "--wait", "30", "--json"])),
            Ok(Options {
                pr: Some(12),
                wait: Some(30),
                json: true,
                help: false
            })
        );
        assert_eq!(parse_options(&args(&["--wait=0"])).unwrap().wait, Some(0));
        assert!(parse_options(&args(&["--wait", "-1"])).is_err());
        assert_eq!(
            parse_options(&args(&["--wait", "570"])).unwrap().wait,
            Some(570)
        );
        let over = parse_options(&args(&["--wait", "571"])).unwrap_err();
        assert!(over.contains("above 570"), "{over}");
        assert!(parse_options(&args(&["x"])).is_err());
        assert!(parse_options(&args(&["1", "2"])).is_err());
    }

    #[test]
    fn help_is_a_request_and_double_dash_ends_the_flags() {
        let args = |words: &[&str]| -> Vec<OsString> { words.iter().map(OsString::from).collect() };
        assert!(parse_options(&args(&["--help"])).unwrap().help);
        assert!(parse_options(&args(&["-h", "12"])).unwrap().help);
        assert_eq!(parse_options(&args(&["--", "#7"])).unwrap().pr, Some(7));
        // After `--` a dash word is an operand, so it is refused as a PR number,
        // never as an unknown flag.
        let after = parse_options(&args(&["--", "--json"])).unwrap_err();
        assert!(after.contains("is not a pull request number"), "{after}");
        assert!(!parse_options(&args(&["--", "3"])).unwrap().json);
    }

    #[test]
    fn every_json_exit_shares_one_escaped_object() {
        let contract = Contract {
            state: "error",
            elapsed_s: 0,
            cap_s: 540,
            polls: 0,
            why: "w\"y",
            rerun: "",
        };
        let object = json_object(
            &contract,
            "environment",
            1,
            4,
            "ab\"c\\d",
            &[],
            "say \"hi\"\n\u{1}",
        );
        let former = "\"status\":\"environment\",\"pr\":4,\"sha\":\"ab\\\"c\\\\d\",\"checks\":[],\"live\":\"say \\\"hi\\\"\\n\\u0001\"";
        assert_eq!(
            object,
            format!("{{\"verb\":\"greengate ship\",\"target\":\"4\",\"state\":\"error\",\"exit\":1,\"elapsed_s\":0,\"cap_s\":540,\"polls\":0,\"detail\":{{{former},\"why\":\"w\\\"y\"}},{former}}}")
        );
    }

    #[test]
    fn the_json_object_carries_the_contract_keys_and_the_rerun() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pending)])],
            vec![open(SHA)],
        );
        let verdict = run_script(&script, 20);
        assert_eq!(verdict.exit, EXIT_PENDING);
        let text = json_report(&Report2 {
            pr: 7,
            flow: &verdict,
            live: "",
            cap_s: 20,
            rerun: Some("greengate ship 7 --wait 20"),
        });
        let object = json_read::parse(&text).expect("valid json");
        let field = |name: &str| {
            object
                .get(name)
                .unwrap_or_else(|| panic!("no {name}: {text}"))
        };
        assert_eq!(field("verb").as_str(), Some("greengate ship"));
        assert_eq!(field("target").as_str(), Some("7"));
        assert_eq!(field("state").as_str(), Some("pending"));
        assert_eq!(json_number(Some(field("exit"))), Some(75));
        assert_eq!(json_number(Some(field("cap_s"))), Some(20));
        assert_eq!(json_number(Some(field("elapsed_s"))), Some(20));
        assert!(json_number(Some(field("polls"))).unwrap() >= 2);
        assert_eq!(field("rerun").as_str(), Some("greengate ship 7 --wait 20"));
        // Former keys stay beside them and inside detail for one release.
        for name in ["status", "pr", "sha", "checks", "live"] {
            field(name);
            field("detail")
                .get(name)
                .unwrap_or_else(|| panic!("detail lacks {name}"));
        }
        assert!(field("detail").get("why").is_some());
    }

    #[test]
    fn each_exit_maps_to_the_contracts_state() {
        for (exit, state) in [
            (0, "ok"),
            (10, "bad"),
            (11, "blocked"),
            (12, "blocked"),
            (13, "blocked"),
            (75, "pending"),
            (130, "stopped"),
            (143, "stopped"),
            (1, "error"),
            (2, "error"),
        ] {
            assert_eq!(state_word(exit), state, "exit {exit}");
        }
    }

    #[test]
    fn the_rerun_line_names_wait_only_when_it_is_not_the_default() {
        assert_eq!(rerun_line(7, None), "greengate ship 7");
        assert_eq!(rerun_line(7, Some(540)), "greengate ship 7");
        assert_eq!(rerun_line(7, Some(120)), "greengate ship 7 --wait 120");
    }

    #[test]
    fn a_signal_ends_130_or_143_and_reruns_without_a_next_placeholder() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pending)])],
            vec![open(SHA)],
        );
        *script.signal.borrow_mut() = Some(2);
        let verdict = run_script(&script, 60);
        assert_eq!(verdict.exit, 130);
        assert!(verdict.next.is_empty());
    }

    fn env_with(var: Option<&'static str>) -> impl Fn(&str) -> Option<String> {
        move |name| {
            if name == "SSL_CLIENT_CERT" {
                var.map(String::from)
            } else {
                None
            }
        }
    }

    #[test]
    fn the_git_config_pair_wins_over_ssl_client_cert() {
        let config = |key: &str| match key {
            "greengate.ship.client-cert" => Some("/c.crt".to_string()),
            "greengate.ship.client-key" => Some("/c.key".to_string()),
            _ => None,
        };
        assert_eq!(
            client_cert_from(config, env_with(Some("/env.pem"))),
            Some(("/c.crt".to_string(), Some("/c.key".to_string())))
        );
    }

    #[test]
    fn ssl_client_cert_is_one_file_with_no_key() {
        assert_eq!(
            client_cert_from(|_| None, env_with(Some("/env.pem"))),
            Some(("/env.pem".to_string(), None))
        );
    }

    #[test]
    fn nothing_configured_or_an_empty_variable_is_no_certificate() {
        assert_eq!(client_cert_from(|_| None, env_with(None)), None);
        assert_eq!(client_cert_from(|_| None, env_with(Some(""))), None);
    }

    #[test]
    fn a_forgejo_tls_failure_without_a_certificate_says_what_to_do() {
        let error = "curl: (56) LibreSSL SSL_read: error".to_string();
        let hinted = with_cert_hint(error.clone(), true, false);
        assert!(hinted.starts_with(&error), "{hinted}");
        assert!(hinted.contains("greengate.ship.client-cert"), "{hinted}");
        assert!(hinted.contains("SSL_CLIENT_CERT"), "{hinted}");
    }

    #[test]
    fn the_hint_stays_off_when_it_would_mislead() {
        let tls = "curl: (56) LibreSSL SSL_read: error".to_string();
        assert_eq!(with_cert_hint(tls.clone(), true, true), tls);
        assert_eq!(with_cert_hint(tls.clone(), false, false), tls);
        let other = "curl: (22) The requested URL returned error: 404".to_string();
        assert_eq!(with_cert_hint(other.clone(), true, false), other);
    }
}
