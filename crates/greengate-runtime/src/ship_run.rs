//! `greengate ship [<pr>] [--wait SECONDS] [--json]`: wait for the checks of a
//! pull request, merge it pinned to the judged head, verify, and fast-forward
//! the live checkout.
//!
//! [`flow`] is the orchestration over a [`Gateway`] this module owns, with the
//! verb's options, output, signals and time budget; the pure decisions come
//! from `ship.rs`. The gateway's one production implementation is in
//! `ship_gateway.rs`: it alone spawns `gh`, `curl` and `git` for the forge and
//! fast-forwards the live checkout. `ship_command.rs` builds it and calls the
//! flow, so nothing here depends on either file.
//!
//! Exit codes (decisions ADR-0114, greengate ADR-0026): 0 merged, 10 a check
//! is red, 11 blocked or unreadable before the merge request, 12 not
//! mergeable, head behind its base, head or base moved, foreign merge or
//! policy rejection, 13 outcome unknown after the merge request, 75 checks
//! still pending or another pull request holding the merge turn at the cap, 1
//! environment or credential failure, 2 usage, 130 and 143 for a signal.

use crate::json::escape;
use crate::land::shell_word;
use crate::names::BIN;
use crate::posix_signal::{libc_signal, SIGINT, SIGPIPE, SIGTERM, SIG_DFL, SIG_IGN};
use crate::ship::{self, Change, Decision, Outcome, RefuseKind, Report, Settled, MAX_WAIT_SECONDS};
use crate::ship_turn::{Left, Line, Pace, Turn};
use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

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

pub(crate) const DEFAULT_WAIT_SECONDS: u64 = 540;
/// The first poll interval and its ceiling, in units; each grows by 1.5.
pub(crate) const FIRST_INTERVAL_UNITS: u64 = 5;
pub(crate) const MAX_INTERVAL_UNITS: u64 = 30;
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
/// time out an honest call. The Forgejo merge request has its own, longer
/// limit ([`Gateway::merge_deadline`]).
/// 570 s (the largest cap) plus one last read of 25 s stays inside the Bash
/// tool's 600 s, so `rerun:` is printed before the tool could kill the verb.
const CALL_DEADLINE_UNITS: u64 = 25;
const CALL_DEADLINE_FLOOR: Duration = Duration::from_secs(2);
/// The whole verb ends by this point: 5 s under the Bash tool's 600 s kill.
/// The re-read and the merge request start only while their calls still fit.
pub(crate) const VERB_DEADLINE: Duration = Duration::from_secs(595);
pub(crate) const FORGEJO_MERGE_KEY: &str = "greengate.ship.forgejo-merge";
/// Merge rounds at most (re-read, merge, read back) when the forge answers
/// as if a sibling merge had moved the base under this one.
const MERGE_ROUNDS: u32 = 3;
/// A forge's refusal is cut to this many characters on a `why:` line.
const MAX_DETAIL_CHARS: usize = 120;

/// Why a read of the forge failed. Each carries the text that is printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GatewayError {
    /// The forge answered that the pull request is not there.
    NotFound(String),
    /// The call failed: a refusal, a lost connection, a timeout.
    Call(String),
    /// The call answered and the answer could not be used.
    Response(String),
}

impl GatewayError {
    /// A failed call, [`GatewayError::NotFound`] when it says the pull request
    /// is not there: GitHub's "Could not resolve to a PullRequest" or an HTTP
    /// 404.
    pub(crate) fn from_call(message: String) -> Self {
        if message.contains("Could not resolve to a PullRequest")
            || http_status(&message) == Some(404)
        {
            GatewayError::NotFound(message)
        } else {
            GatewayError::Call(message)
        }
    }
}

impl std::fmt::Display for GatewayError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GatewayError::NotFound(message)
            | GatewayError::Call(message)
            | GatewayError::Response(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for GatewayError {}

/// The HTTP status a failed `gh api` (`(HTTP 422)`) or curl (`returned error:
/// 502`) names in its stderr.
pub(crate) fn http_status(stderr: &str) -> Option<u16> {
    ["(HTTP ", "returned error: "].iter().find_map(|marker| {
        let rest = &stderr[stderr.find(marker)? + marker.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (digits.len() == 3).then(|| digits.parse().ok())?
    })
}

/// Why the words after `ship` were not understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OptionsError {
    WaitNotSeconds(String),
    WaitAboveCap(u64),
    WaitWithoutValue,
    UnknownArgument(String),
    SecondPullRequest,
    NotAPullRequest(String),
}

impl std::fmt::Display for OptionsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OptionsError::WaitNotSeconds(text) => {
                write!(formatter, "--wait needs a non-negative integer, got `{text}`")
            }
            OptionsError::WaitAboveCap(seconds) => write!(
                formatter,
                "--wait {seconds} is above {MAX_WAIT_SECONDS}: the Bash tool ends a call at 600 s, so a longer cap is no cap"
            ),
            OptionsError::WaitWithoutValue => {
                formatter.write_str("--wait needs a number of seconds")
            }
            OptionsError::UnknownArgument(word) => write!(
                formatter,
                "unknown argument `{word}`; takes [<pr>] [--wait SECONDS] [--json]"
            ),
            OptionsError::SecondPullRequest => formatter.write_str("takes at most one pull request"),
            OptionsError::NotAPullRequest(word) => {
                write!(formatter, "`{word}` is not a pull request number")
            }
        }
    }
}

impl std::error::Error for OptionsError {}

/// How the verb ended: the one table of its exit codes, `--json` `status` and
/// contract `state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipStatus {
    Merged,
    /// An environment or credential failure.
    Environment,
    Usage,
    /// The pull request does not exist.
    NotFound,
    /// A check is red.
    Red,
    /// A check cannot be judged.
    Blocked,
    /// The forge could not be read before the merge request.
    Unreadable,
    ForeignMerge,
    Rejected,
    HeadMoved,
    Conflicting,
    /// The judged head does not contain the tip of its base.
    Behind,
    Closed,
    /// The merge was requested and its outcome is not known.
    OutcomeUnknown,
    /// Still pending at the cap.
    Pending,
    /// The signal of this number arrived before the merge request.
    Interrupted(i32),
}

impl ShipStatus {
    pub fn exit(self) -> i32 {
        match self {
            ShipStatus::Merged => EXIT_MERGED,
            ShipStatus::Environment => EXIT_ENVIRONMENT,
            ShipStatus::Usage => EXIT_USAGE,
            ShipStatus::NotFound => EXIT_NOT_FOUND,
            ShipStatus::Red => EXIT_RED,
            ShipStatus::Blocked | ShipStatus::Unreadable => EXIT_BLOCKED,
            ShipStatus::ForeignMerge
            | ShipStatus::Rejected
            | ShipStatus::HeadMoved
            | ShipStatus::Conflicting
            | ShipStatus::Behind
            | ShipStatus::Closed => EXIT_REFUSED,
            ShipStatus::OutcomeUnknown => EXIT_UNKNOWN,
            ShipStatus::Pending => EXIT_PENDING,
            ShipStatus::Interrupted(signal_number) => EXIT_SIGNAL_BASE + signal_number,
        }
    }

    /// The `--json` `status`.
    pub fn as_str(self) -> &'static str {
        match self {
            ShipStatus::Merged => "merged",
            ShipStatus::Environment => "environment",
            ShipStatus::Usage => "usage",
            ShipStatus::NotFound | ShipStatus::OutcomeUnknown => "unknown",
            ShipStatus::Red => "red",
            ShipStatus::Blocked => "blocked",
            ShipStatus::Unreadable => "unreadable",
            ShipStatus::ForeignMerge => "foreign-merge",
            ShipStatus::Rejected => "rejected",
            ShipStatus::HeadMoved => "head-moved",
            ShipStatus::Conflicting => "conflicting",
            ShipStatus::Behind => "behind",
            ShipStatus::Closed => "closed",
            ShipStatus::Pending => "pending",
            ShipStatus::Interrupted(_) => "interrupted",
        }
    }

    /// The contract's `state`.
    pub fn state(self) -> &'static str {
        match self {
            ShipStatus::Merged => "ok",
            ShipStatus::Red => "bad",
            ShipStatus::Blocked
            | ShipStatus::Unreadable
            | ShipStatus::ForeignMerge
            | ShipStatus::Rejected
            | ShipStatus::HeadMoved
            | ShipStatus::Conflicting
            | ShipStatus::Behind
            | ShipStatus::Closed
            | ShipStatus::OutcomeUnknown => "blocked",
            ShipStatus::NotFound => "unknown",
            ShipStatus::Pending => "pending",
            ShipStatus::Interrupted(_) => "stopped",
            ShipStatus::Environment | ShipStatus::Usage => "error",
        }
    }
}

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
    /// The branch the pull request merges into; empty when the forge did not
    /// say.
    pub base_ref: String,
    /// The forge reports a merge conflict.
    pub conflicting: bool,
    pub merge_state: MergeState,
}

/// Whether a head contains the tip of the base it would merge into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseCheck {
    Contains,
    Behind,
    /// git gave no answer; the text names the step that failed.
    Unread(String),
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

/// The forge and the live checkout, as the verb needs them. Implemented by
/// `CliGateway` (`ship_gateway.rs`); tests implement it with a script.
pub trait Gateway {
    fn view(&self) -> Result<PrView, GatewayError>;
    /// The reports of the judged head, normalized through `ship`'s outcome
    /// functions, each with the forge's own timestamp.
    fn checks(&self, head_sha: &str) -> Result<Vec<Report>, GatewayError>;
    /// Whether this forge may be asked to merge at all.
    fn merge_enabled(&self) -> bool;
    fn merge(&self, head_sha: &str) -> MergeReply;
    /// Ask for the turn to merge into `base`, joining its line or renewing
    /// the place in it.
    fn take_turn(&self, base: &str) -> Turn;
    /// Whether there is a line for `base` to leave.
    fn line_exists(&self, base: &str) -> bool;
    /// Give up the place in the line of `base`.
    fn leave_turn(&self, base: &str) -> Left;
    /// Whether `head` is what this worktree has checked out.
    fn head_checked_out(&self, head: &str) -> bool;
    /// Ask git whether `head` contains the tip of `origin/<base>`.
    fn base_check(&self, base: &str, head: &str) -> BaseCheck;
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
    /// From here on a SIGINT or SIGTERM ends the process at once.
    fn let_next_signal_kill(&self);
    /// A value in 0..=1 that scales each poll interval by +-20 %.
    fn jitter(&self) -> f64 {
        0.5
    }
    /// Bring the live checkout up to the merge; the text of the `live:` clause.
    fn fast_forward(&self) -> String;
}

/// `interval` scaled by +-20 % from `jitter`.
pub(crate) fn jittered(interval: Duration, jitter: f64) -> Duration {
    interval.mul_f64(0.8 + 0.4 * jitter.clamp(0.0, 1.0))
}

/// How long one forge call can take at most, the Forgejo merge excepted
/// ([`Gateway::merge_deadline`]).
pub(crate) fn call_deadline() -> Duration {
    deadline_of(CALL_DEADLINE_UNITS)
}

pub(crate) fn deadline_of(units: u64) -> Duration {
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
        ShipStatus::Pending,
        head,
        settled,
        "the checks are green but too little of the 600 s tool limit is left to merge; nothing was merged",
        vec![],
    )
}

pub(crate) fn interrupted(gateway: &dyn Gateway, head: &str, checks: &[Settled]) -> Option<Flow> {
    let signal_number = gateway.signal()?;
    Some(ended(
        ShipStatus::Interrupted(signal_number),
        head,
        checks,
        format!("signal {signal_number} received before the merge request; nothing was merged"),
        vec![],
    ))
}

/// How `flow` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    pub status: ShipStatus,
    pub sha: String,
    pub checks: Vec<Settled>,
    pub why: Option<String>,
    pub next: Vec<String>,
    /// The pull request was found merged without this run's merge request:
    /// when `ship` started, or by the read after a `behind` answer.
    pub already_merged: bool,
    /// Rounds of reading the checks.
    pub polls: u32,
    /// Time from the first line the verb ran to the end of the flow.
    pub elapsed: Duration,
}

pub(crate) fn ended(
    status: ShipStatus,
    sha: &str,
    checks: &[Settled],
    why: impl Into<String>,
    next: Vec<String>,
) -> Flow {
    Flow {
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
        status: ShipStatus::Merged,
        sha: sha.to_string(),
        checks: checks.to_vec(),
        why: None,
        next: Vec::new(),
        already_merged: by == MergedBy::Earlier,
        polls: 0,
        elapsed: Duration::ZERO,
    }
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
    view: Result<PrView, GatewayError>,
    requests: u32,
) -> Flow {
    match (reply, view) {
        (_, Ok(pr)) if pr.state == PrState::Merged && pr.head_sha == head => {
            merged(head, checks, MergedBy::ThisRun)
        }
        (_, Ok(pr)) if pr.state == PrState::Merged => ended(
            ShipStatus::ForeignMerge,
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
                ShipStatus::Rejected,
                head,
                checks,
                retryable_refusals(detail, requests),
                vec![format!("{BIN} ship")],
            )
        }
        // A refusal read back as moved, closed or unreadable: the forge said
        // no, so nothing merged.
        (MergeReply::Rejected(why) | MergeReply::Raced(why), _) => ended(
            ShipStatus::Rejected,
            head,
            checks,
            format!("the forge refused the merge: {}", one_line(why)),
            vec![format!("{BIN} ship")],
        ),
        (MergeReply::Accepted | MergeReply::Unknown(_), Ok(_)) => ended(
            ShipStatus::OutcomeUnknown,
            head,
            checks,
            "the merge was requested but the pull request does not read as merged",
            vec!["read the pull request, then re-run: greengate ship".to_string()],
        ),
        (MergeReply::Accepted | MergeReply::Unknown(_), Err(e)) => ended(
            ShipStatus::OutcomeUnknown,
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
pub(crate) fn one_line(detail: &str) -> String {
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
    /// An end inside the rounds: `why` leads, the refusals so far follow it,
    /// and `next` is what the caller says to do.
    fn ended(
        &self,
        status: ShipStatus,
        head: &str,
        checks: &[Settled],
        why: &str,
        next: Vec<String>,
    ) -> Flow {
        let why = match self {
            Prior::NoRequest => why.to_string(),
            Prior::Refused { detail, requests } => {
                format!("{why}; {}", retryable_refusals(detail, *requests))
            }
        };
        ended(status, head, checks, why, next)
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
                ShipStatus::Rejected,
                head,
                checks,
                &format!("signal {signal_number} received between merge rounds"),
                vec![gateway.rerun_command()],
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
                    Prior::NoRequest => ended(ShipStatus::Unreadable, head, checks, why, vec![]),
                    // The last request was read back open: nothing merged.
                    Prior::Refused { .. } => prior.ended(
                        ShipStatus::Rejected,
                        head,
                        checks,
                        &why,
                        vec![gateway.rerun_command()],
                    ),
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
                ShipStatus::Environment,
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

/// Ask, before a merge request, whether `head` contains its base. `Some` ends
/// the flow with no merge request: the head is behind (after one more read of
/// the pull request), git gave no answer, or a signal arrived meanwhile.
fn refused_by_base(
    gateway: &dyn Gateway,
    head: &str,
    base: &str,
    checks: &[Settled],
    prior: &Prior,
) -> Option<Flow> {
    gateway.note(&format!(
        "checking {} contains origin/{base}; a signal waits for it, up to {}s",
        short_sha(head),
        call_deadline().as_secs()
    ));
    let answer = gateway.base_check(base, head);
    if let Some(stopped) = stopped_between_rounds(gateway, head, checks, prior) {
        return Some(stopped);
    }
    match answer {
        BaseCheck::Contains => None,
        BaseCheck::Behind => Some(behind_unless_merged(gateway, head, base, checks, prior)),
        BaseCheck::Unread(step) => {
            // 11 says no merge request was sent.
            let status = match prior {
                Prior::NoRequest => ShipStatus::Unreadable,
                Prior::Refused { .. } => ShipStatus::Rejected,
            };
            Some(prior.ended(
                status,
                head,
                checks,
                &format!(
                    "cannot check that head {} contains origin/{base}: {step}",
                    short_sha(head)
                ),
                vec![gateway.rerun_command()],
            ))
        }
    }
}

/// A head git answered behind. The pull request is read once more first: a
/// sibling `ship`, a person or the forge may have merged it meanwhile, and
/// its own merge commit is then the base tip the head does not contain.
fn behind_unless_merged(
    gateway: &dyn Gateway,
    head: &str,
    base: &str,
    checks: &[Settled],
    prior: &Prior,
) -> Flow {
    let view = gateway.view();
    if let Ok(view) = &view {
        if view.state == PrState::Merged && view.head_sha == head {
            return merged(head, checks, MergedBy::Earlier);
        }
    }
    if let Some(stopped) = stopped_between_rounds(gateway, head, checks, prior) {
        return stopped;
    }
    let merged_note = match view {
        Ok(view) if view.state != PrState::Open || view.head_sha != head => {
            return prior.ended(
                ShipStatus::HeadMoved,
                head,
                checks,
                &format!(
                    "the pull request changed before the merge (head {}, judged {})",
                    short_sha(&view.head_sha),
                    short_sha(head)
                ),
                vec![gateway.rerun_command()],
            );
        }
        Ok(_) => "nothing was merged".to_string(),
        Err(e) => {
            gateway.note(&format!(
                "pull request read after the base check failed: {e}"
            ));
            format!("this run merged nothing; the pull request could not be re-read: {e}")
        }
    };
    prior.ended(
        ShipStatus::Behind,
        head,
        checks,
        &format!(
            "head {} does not contain origin/{base}; {merged_note}; run these on the pull request's branch",
            short_sha(head)
        ),
        vec![
            format!("git rebase {}", shell_word(&format!("origin/{base}"))),
            format!("{BIN} land --force"),
            gateway.rerun_command(),
        ],
    )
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
    turn_base: Option<&str>,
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
                ShipStatus::HeadMoved,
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
        // The turn is for one base: a retargeted pull request has none.
        if let Some(taken_for) = turn_base {
            if !pr.base_ref.is_empty() && pr.base_ref != taken_for {
                return prior.ended(
                    ShipStatus::HeadMoved,
                    head,
                    checks,
                    &format!(
                        "the pull request changed before the merge (base {}, was {taken_for})",
                        pr.base_ref
                    ),
                    vec![gateway.rerun_command()],
                );
            }
        }
        let retry = if pr.conflicting {
            if round == MERGE_ROUNDS {
                return prior.ended(
                    ShipStatus::Conflicting,
                    head,
                    checks,
                    &still_unmergeable_why(),
                    vec![format!("{BIN} ship")],
                );
            }
            format!("not mergeable ({round}/{MERGE_ROUNDS}), forge may be re-testing")
        } else {
            if gateway.merge_enabled() {
                if let Some(stopped) = refused_by_base(gateway, head, &pr.base_ref, checks, &prior)
                {
                    return stopped;
                }
            }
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
            ShipStatus::Unreadable,
            &view.head_sha,
            &[],
            format!("cannot re-read the pull request: {e}"),
            vec![gateway.rerun_command()],
        ))),
        None if may_be_retesting(&view) => Err(Box::new(ended(
            ShipStatus::Conflicting,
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
            ShipStatus::Conflicting,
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
    let mut run = Run::default();
    let mut verdict = run.judge_and_merge(gateway, wait, first_interval, max_interval);
    run.line.leave(gateway, &verdict);
    verdict.polls = run.polls;
    verdict.elapsed = gateway.elapsed();
    verdict
}

/// What one run of the verb has done so far, whatever way it ends.
#[derive(Debug, Default)]
struct Run {
    /// Rounds of reading the checks.
    polls: u32,
    line: Line,
}

impl Run {
    fn judge_and_merge(
        &mut self,
        gateway: &dyn Gateway,
        wait: Duration,
        first_interval: Duration,
        max_interval: Duration,
    ) -> Flow {
        let mut interval = first_interval;
        let mut read_once = false;
        let initial_view = match gateway.view() {
            Ok(pr) => pr,
            Err(e @ GatewayError::NotFound(_)) => {
                return ended(
                    ShipStatus::NotFound,
                    "",
                    &[],
                    format!("no such pull request: {e}"),
                    vec![],
                )
            }
            Err(e @ (GatewayError::Call(_) | GatewayError::Response(_))) => {
                return ended(
                    ShipStatus::Environment,
                    "",
                    &[],
                    format!("cannot read the pull request: {e}"),
                    vec![],
                )
            }
        };
        // Known from the first read on, so an early end can leave the line.
        self.line.base = line_base(gateway, &initial_view);
        let paused = may_be_retesting(&initial_view);
        let initial_view = match settle_opening_view(gateway, initial_view, first_interval) {
            Ok(view) => view,
            Err(stopped) => return *stopped,
        };
        let head = initial_view.head_sha.clone();
        self.line.base = line_base(gateway, &initial_view);
        match initial_view.state {
            PrState::Merged => return merged(&head, &[], MergedBy::Earlier),
            PrState::ClosedUnmerged => {
                return ended(
                    ShipStatus::Closed,
                    &head,
                    &[],
                    "the pull request is closed without a merge",
                    vec![],
                )
            }
            PrState::Open if initial_view.conflicting => {
                return ended(
                    ShipStatus::Conflicting,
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
            self.polls += 1;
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
                        let status = if read_once {
                            ShipStatus::Unreadable
                        } else {
                            ShipStatus::Environment
                        };
                        return ended(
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
                            gateway
                                .pause(UNKNOWN_REREAD.min(wait.saturating_sub(gateway.elapsed())));
                            view = gateway.view().ok();
                        }
                        if let Some(stopped) = view.and_then(|view| conflict_verdict(&view, &head))
                        {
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
                            ShipStatus::Red,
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
                                ShipStatus::Blocked,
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
                    let status = if read_once {
                        ShipStatus::Unreadable
                    } else {
                        ShipStatus::Environment
                    };
                    return ended(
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
                return ended(ShipStatus::Pending, &head, &settled, why, vec![]);
            }
            gateway.pause(jittered(interval, gateway.jitter()).min(wait - elapsed));
            interval = interval.mul_f64(1.5).min(max_interval);
        }

        let pace = Pace {
            wait,
            retry: first_interval,
            poll: max_interval,
        };
        if let Err(stopped) = self.line.wait_for_turn(gateway, &head, &settled, pace) {
            return *stopped;
        }
        merge_rounds(
            gateway,
            &head,
            &settled,
            first_interval,
            self.line.turn_base(),
        )
    }
}

/// The base whose merge line this run has to do with: only where it may merge
/// and the forge named the base.
fn line_base(gateway: &dyn Gateway, view: &PrView) -> Option<String> {
    (gateway.merge_enabled() && !view.base_ref.is_empty()).then(|| view.base_ref.clone())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Options {
    pub(crate) pr: Option<u64>,
    pub(crate) wait: Option<u64>,
    pub(crate) json: bool,
    pub(crate) help: bool,
}

/// The verb's one-line usage, printed by `--help` and named by a usage error.
pub(crate) fn usage_line() -> String {
    format!("{BIN} ship [<pr>] [--wait SECONDS] [--json]")
}

pub(crate) fn parse_options(args: &[OsString]) -> Result<Options, OptionsError> {
    let mut options = Options::default();
    let mut words = args.iter().map(|a| a.to_string_lossy().into_owned());
    let seconds = |text: &str| {
        let value = text
            .parse::<u64>()
            .map_err(|_| OptionsError::WaitNotSeconds(text.to_string()))?;
        if value > MAX_WAIT_SECONDS {
            return Err(OptionsError::WaitAboveCap(value));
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
                let seconds_text = words.next().ok_or(OptionsError::WaitWithoutValue)?;
                options.wait = Some(seconds(&seconds_text)?);
            } else if let Some(seconds_text) = word.strip_prefix("--wait=") {
                options.wait = Some(seconds(seconds_text)?);
            } else {
                return Err(OptionsError::UnknownArgument(word));
            }
        } else if options.pr.is_some() {
            return Err(OptionsError::SecondPullRequest);
        } else {
            let digits = word.strip_prefix('#').unwrap_or(&word);
            options.pr = Some(
                digits
                    .parse()
                    .map_err(|_| OptionsError::NotAPullRequest(word.clone()))?,
            );
        }
    }
    Ok(options)
}

pub(crate) const SIGNAL_SLICE: Duration = Duration::from_millis(200);

/// Give SIGINT and SIGTERM their default action back: the next one ends the
/// process.
pub(crate) fn restore_default_signals() {
    for signal_number in [SIGINT, SIGTERM] {
        // SAFETY: SIG_DFL is a valid disposition.
        unsafe { libc_signal(signal_number, SIG_DFL) };
    }
}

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
            state: flow.status.state(),
            elapsed_s: flow.elapsed.as_secs(),
            cap_s: report.cap_s,
            polls: flow.polls,
            why: flow.why.as_deref().unwrap_or(""),
            rerun: report.rerun.unwrap_or(""),
        },
        flow.status.as_str(),
        flow.status.exit(),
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

pub(crate) fn fail(options: &Options, why: &str, next: &str, status: ShipStatus) -> i32 {
    say(&format!("why: {why}"));
    if !next.is_empty() {
        say(&format!("next: {next}"));
    }
    if options.json {
        print_stdout(&json_object(
            &Contract {
                state: status.state(),
                elapsed_s: 0,
                cap_s: options.wait.unwrap_or(DEFAULT_WAIT_SECONDS),
                polls: 0,
                why,
                rerun: "",
            },
            status.as_str(),
            status.exit(),
            options.pr.unwrap_or(0),
            "",
            &[],
            "",
        ));
    }
    status.exit()
}

pub(crate) fn conclude(gateway: &dyn Gateway, options: &Options, pr: u64, verdict: &Flow) -> i32 {
    let live = if verdict.status == ShipStatus::Merged {
        gateway.fast_forward()
    } else {
        String::new()
    };
    if let Some(why) = &verdict.why {
        say(&format!("why: {why}"));
    }
    for line in &verdict.next {
        say(&format!("next: {line}"));
    }
    let can_wait_again = matches!(
        verdict.status,
        ShipStatus::Pending | ShipStatus::Interrupted(_)
    );
    let rerun = can_wait_again.then(|| rerun_line(pr, options.wait));
    if options.json {
        print_stdout(&json_report(&Report2 {
            pr,
            flow: verdict,
            live: &live,
            cap_s: options.wait.unwrap_or(DEFAULT_WAIT_SECONDS),
            rerun: rerun.as_deref(),
        }));
    } else if verdict.status == ShipStatus::Merged {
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
    verdict.status.exit()
}

/// The exact command that waits again: `--wait` only when it is not the default.
pub(crate) fn rerun_line(pr: u64, wait: Option<u64>) -> String {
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
    use crate::forge::{CheckRecord, ForgeKind};
    use crate::json_read;
    use crate::ship_gateway::{
        classify_merge_failure, forgejo_reports, github_reports, json_number,
    };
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
        /// Answers given to the base checks, one each; then `Contains`.
        base_checks: RefCell<VecDeque<BaseCheck>>,
        /// The base and head of each base check.
        base_asked: RefCell<Vec<(String, String)>>,
        signal_on_base_check: Option<i32>,
        /// Raise it during the base check of this number only, from 1.
        signal_on_base_check_number: usize,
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
        /// The calls of `fast_forward`.
        forwards: RefCell<u32>,
        /// Answers to the asks for the turn, one each; then `NoLine`.
        turns: RefCell<VecDeque<Turn>>,
        /// What one ask for the turn costs on the clock.
        turn_cost: Duration,
        /// The bases whose line was left.
        left: RefCell<Vec<String>>,
        next_signal_kills: RefCell<bool>,
        /// `next_signal_kills` when it was asked whether there is a line.
        killable_at_line_check: RefCell<Option<bool>>,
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
                base_checks: RefCell::new(VecDeque::new()),
                base_asked: RefCell::new(Vec::new()),
                signal_on_base_check: None,
                signal_on_base_check_number: 1,
                call_cost: Duration::ZERO,
                merge_limit: None,
                jitter: 0.0,
                checked: RefCell::new(Vec::new()),
                merged_heads: RefCell::new(Vec::new()),
                deadlines: RefCell::new(Vec::new()),
                forwards: RefCell::new(0),
                turns: RefCell::new(VecDeque::new()),
                turn_cost: Duration::ZERO,
                left: RefCell::new(Vec::new()),
                next_signal_kills: RefCell::new(false),
                killable_at_line_check: RefCell::new(None),
            }
        }
    }

    impl Gateway for Script {
        fn view(&self) -> Result<PrView, GatewayError> {
            *self.clock.borrow_mut() += self.call_cost;
            *self.viewed.borrow_mut() += 1;
            if let Some((call, signal_number)) = self.signal_on_view {
                if *self.viewed.borrow() == call {
                    *self.signal.borrow_mut() = Some(signal_number);
                }
            }
            let mut views = self.views.borrow_mut();
            let view = if views.len() > 1 {
                views.remove(0)
            } else {
                views[0].clone()
            };
            view.map_err(GatewayError::from_call)
        }
        fn checks(&self, sha: &str) -> Result<Vec<Report>, GatewayError> {
            self.checked.borrow_mut().push(sha.into());
            let mut rounds = self.rounds.borrow_mut();
            let round = if rounds.len() > 1 {
                rounds.remove(0)
            } else {
                rounds[0].clone()
            };
            round.map_err(GatewayError::from_call)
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
        fn base_check(&self, base: &str, head: &str) -> BaseCheck {
            self.base_asked
                .borrow_mut()
                .push((base.into(), head.into()));
            if self.base_asked.borrow().len() == self.signal_on_base_check_number {
                if let Some(signal_number) = self.signal_on_base_check {
                    *self.signal.borrow_mut() = Some(signal_number);
                }
            }
            self.base_checks
                .borrow_mut()
                .pop_front()
                .unwrap_or(BaseCheck::Contains)
        }
        fn take_turn(&self, _: &str) -> Turn {
            *self.clock.borrow_mut() += self.turn_cost;
            self.turns.borrow_mut().pop_front().unwrap_or(Turn::NoLine)
        }
        fn line_exists(&self, _: &str) -> bool {
            *self.killable_at_line_check.borrow_mut() = Some(*self.next_signal_kills.borrow());
            true
        }
        fn leave_turn(&self, base: &str) -> Left {
            self.left.borrow_mut().push(base.into());
            Left::Done
        }
        fn let_next_signal_kill(&self) {
            *self.next_signal_kills.borrow_mut() = true;
        }
        fn head_checked_out(&self, _: &str) -> bool {
            false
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
        fn fast_forward(&self) -> String {
            *self.forwards.borrow_mut() += 1;
            "scripted".to_string()
        }
    }

    fn open(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Open,
            head_sha: sha.into(),
            base_ref: "main".into(),
            conflicting: false,
            merge_state: MergeState::Other,
        })
    }

    fn merged_at(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Merged,
            head_sha: sha.into(),
            base_ref: "main".into(),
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_BLOCKED, "blocked")
        );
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
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_ENVIRONMENT, "environment")
        );
        assert_eq!(*script.merges.borrow(), 0);
        let mut red = Script::new(
            vec![Ok(vec![check("build", Outcome::Red)])],
            vec![open(SHA)],
        );
        red.merge_allowed = false;
        assert_eq!(run_script(&red, 3600).status.exit(), EXIT_RED);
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
        assert_eq!(verdict.status.exit(), EXIT_RED);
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
        assert_eq!(verdict.status.exit(), EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
        assert!(*script.clock.borrow() >= Duration::from_secs(60));
    }

    #[test]
    fn wait_zero_reads_once_and_exits_75_when_pending() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pending)])],
            vec![open(SHA)],
        );
        assert_eq!(run_script(&script, 0).status.exit(), EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn five_unreadable_rounds_with_no_good_read_exit_1() {
        let script = Script::new(vec![Err("boom".into())], vec![open(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_BLOCKED, "unreadable")
        );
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
        assert_eq!(verdict.status.exit(), EXIT_PENDING);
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_NOT_FOUND, "unknown")
        );
        assert_eq!(verdict.status.state(), "unknown");
        let other = Script::new(vec![Ok(vec![])], vec![Err("dns failure".into())]);
        assert_eq!(run_script(&other, 60).status.exit(), EXIT_ENVIRONMENT);
    }

    #[test]
    fn a_failed_reread_before_the_merge_is_retried_five_times_then_ends_11() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), Err("down".into())],
        );
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_BLOCKED, "unreadable")
        );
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_PENDING, "pending")
        );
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_PENDING, "pending")
        );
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
        assert_eq!(verdict.status.exit(), EXIT_MERGED);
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
        assert_eq!(verdict.status.exit(), EXIT_PENDING);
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
        assert_eq!(run_script(&fits, 570).status.exit(), EXIT_MERGED);
        assert_eq!(*fits.merges.borrow(), 1);

        let late = long_merge(views(), 241, 0);
        let verdict = run_script(&late, 570);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_PENDING, "pending")
        );
        assert_eq!(*late.merges.borrow(), 0);
    }

    #[test]
    fn with_merging_off_no_time_is_kept_for_a_long_merge() {
        let mut script = long_merge(vec![open(SHA)], 241, 0);
        script.merge_allowed = false;
        let verdict = run_script(&script, 570);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_ENVIRONMENT, "environment")
        );
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_reread_that_overruns_leaves_no_room_for_a_long_merge() {
        // The re-read starts at 240 s, in time, and ends at 270 s: the merge
        // and the verify read (330 s) no longer fit.
        let script = long_merge(vec![open(SHA), open(SHA), merged_at(SHA)], 210, 30);
        assert_eq!(run_script(&script, 570).status.exit(), EXIT_PENDING);
        assert_eq!(*script.viewed.borrow(), 2);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_long_merge_that_lost_a_race_is_not_asked_again_without_room() {
        let mut script = long_merge(vec![open(SHA)], 240, 0);
        script.reply = raced();
        assert_eq!(run_script(&script, 570).status.exit(), EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 1);
        assert!(script.pauses.borrow().is_empty());
    }

    #[test]
    fn the_note_before_a_long_merge_names_its_limit() {
        let merging = |script: &Script| {
            assert_eq!(run_script(script, 570).status.exit(), EXIT_MERGED);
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

    fn unusable() -> Turn {
        Turn::Unusable("no answer".into())
    }

    /// A green pull request whose asks for the turn are answered by `turns`.
    fn in_line(turns: Vec<Turn>) -> Script {
        let mut script = Script::new(
            vec![Ok(vec![check("a", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        script.turns = RefCell::new(turns.into());
        script
    }

    #[test]
    fn an_empty_waiting_answer_still_counts_as_a_known_line() {
        let script = in_line(vec![
            Turn::Waiting(String::new()),
            unusable(),
            unusable(),
            unusable(),
        ]);
        let verdict = run_script(&script, 540);
        assert_eq!(verdict.status, ShipStatus::Pending);
        assert_eq!(*script.merges.borrow(), 0);
        assert!(script.left.borrow().is_empty(), "the place is kept");
    }

    #[test]
    fn a_line_that_was_never_read_is_passed_over_after_three_tries() {
        let script = in_line(vec![unusable(), unusable(), unusable()]);
        let verdict = run_script(&script, 540);
        assert_eq!(verdict.status, ShipStatus::Merged);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn an_unusable_answer_between_two_waits_starts_the_count_again() {
        let waiting = || Turn::Waiting("waiting: #5".into());
        let script = in_line(vec![
            waiting(),
            unusable(),
            unusable(),
            waiting(),
            unusable(),
            unusable(),
            Turn::Held("held".into()),
        ]);
        let verdict = run_script(&script, 540);
        assert_eq!(verdict.status, ShipStatus::Merged);
        assert_eq!(*script.left.borrow(), ["main"]);
    }

    #[test]
    fn slow_unusable_answers_near_the_cap_end_75_before_the_tool_limit() {
        for already_waited in [false, true] {
            let mut turns = vec![unusable(), unusable(), unusable()];
            if already_waited {
                turns.insert(0, Turn::Waiting("waiting: #5".into()));
            }
            let mut script = in_line(turns);
            script.clock = RefCell::new(Duration::from_secs(540));
            script.turn_cost = Duration::from_secs(25);
            let verdict = run_script(&script, 570);
            assert_eq!(verdict.status, ShipStatus::Pending, "{already_waited}");
            assert_eq!(*script.merges.borrow(), 0);
            assert!(verdict.elapsed <= VERB_DEADLINE, "{:?}", verdict.elapsed);
        }
    }

    #[test]
    fn after_a_signal_a_second_one_may_end_the_leave() {
        let mut script = in_line(vec![Turn::Waiting("waiting: #5".into())]);
        script.signal_on_pause = Some(15);
        let verdict = run_script(&script, 540);
        assert_eq!(verdict.status, ShipStatus::Interrupted(15));
        assert!(*script.next_signal_kills.borrow());
        assert_eq!(*script.left.borrow(), ["main"]);
    }

    #[test]
    fn a_signal_during_the_check_poll_lets_a_second_one_kill_before_any_remote_call() {
        let mut script = Script::new(
            vec![Ok(vec![check("a", Outcome::Pending)])],
            vec![open(SHA)],
        );
        script.signal_on_pause = Some(2);
        let verdict = run_script(&script, 540);
        assert_eq!(verdict.status, ShipStatus::Interrupted(2));
        assert_eq!(*script.killable_at_line_check.borrow(), Some(true));
        assert_eq!(*script.left.borrow(), ["main"]);
    }

    #[test]
    fn an_expired_place_gives_a_why_with_one_label() {
        let script = in_line(vec![Turn::Waiting(
            "place expired; rejoined at position 2; waiting: #5 holds the turn".into(),
        )]);
        let verdict = run_script(&script, 0);
        assert_eq!(verdict.status, ShipStatus::Pending);
        assert_eq!(
            verdict.why.as_deref(),
            Some("place expired; rejoined at position 2; #5 holds the turn")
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
        assert_eq!(verdict.status.exit(), EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
        assert!(!verdict.already_merged);
    }

    #[test]
    fn an_already_merged_pr_is_not_merged_again() {
        let script = Script::new(vec![Ok(vec![])], vec![merged_at(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.already_merged),
            (EXIT_MERGED, true)
        );
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_moved_head_before_the_merge_exits_12() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open("fedcba9876543210")],
        );
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_REFUSED);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn an_unreadable_outcome_after_the_merge_exits_13() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), Err("down".into())],
        );
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_UNKNOWN);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_foreign_merge_exits_12() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at("fedcba9876543210")],
        );
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_REFUSED);
    }

    #[test]
    fn a_rejected_merge_exits_12() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), open(SHA)],
        );
        script.reply = MergeReply::Rejected("policy".into());
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_REFUSED);
    }

    #[test]
    fn a_rejected_merge_that_landed_anyway_exits_0() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        script.reply = MergeReply::Rejected("policy".into());
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
    }

    #[test]
    fn a_rejected_merge_that_landed_at_another_head_exits_12() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), merged_at(OTHER_SHA)],
        );
        script.reply = MergeReply::Rejected("policy".into());
        let flow = run_script(&script, 3600);
        assert_eq!(flow.status.exit(), EXIT_REFUSED);
        assert_eq!(flow.status.as_str(), "foreign-merge");
    }

    #[test]
    fn a_signal_before_the_merge_request_exits_143_without_merging() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA)],
        );
        *script.signal.borrow_mut() = Some(SIGTERM);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.status.exit(), 143);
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
        assert_eq!(run_script(&script, 3600).status.exit(), 130);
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
        assert_eq!(verdict.status.exit(), EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_signal_after_an_unreadable_merge_outcome_exits_13() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", Outcome::Pass)])],
            vec![open(SHA), open(SHA), Err("down".into())],
        );
        script.signal_on_merge = Some(SIGTERM);
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_UNKNOWN);
    }

    #[test]
    fn an_unknown_github_conclusion_blocks_the_merge() {
        let reports = github_reports(&[
            record("build", "completed", Some("success"), 10),
            record("lint", "completed", Some("mystery"), 10),
        ]);
        let script = Script::new(vec![Ok(reports)], vec![open(SHA)]);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.status.exit(), EXIT_BLOCKED);
        assert_eq!(verdict.status.as_str(), "blocked");
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_newer_failure_beats_an_older_success_by_real_timestamps() {
        let reports = github_reports(&[
            record("ci", "completed", Some("failure"), 200),
            record("ci", "completed", Some("success"), 100),
        ]);
        let script = Script::new(vec![Ok(reports)], vec![open(SHA)]);
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_RED);
        let newer_success = github_reports(&[
            record("ci", "completed", Some("failure"), 100),
            record("ci", "completed", Some("success"), 200),
        ]);
        let script = Script::new(
            vec![Ok(newer_success)],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
    }

    #[test]
    fn an_unknown_merge_reply_exits_13_and_a_4xx_rejection_exits_12() {
        let views = || vec![open(SHA), open(SHA), open(SHA)];
        let mut script = Script::new(vec![Ok(vec![check("build", Outcome::Pass)])], views());
        script.reply = classify_merge_failure(ForgeKind::Forgejo, Some(28), "timed out", "");
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_UNKNOWN);
        let mut script = Script::new(vec![Ok(vec![check("build", Outcome::Pass)])], views());
        script.reply = classify_merge_failure(ForgeKind::Forgejo, Some(22), "", "");
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_REFUSED);
    }

    fn unmergeable(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Open,
            head_sha: sha.into(),
            base_ref: "main".into(),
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

    fn base_answers(script: &Script, answers: &[BaseCheck]) {
        script.base_checks.borrow_mut().extend(answers.to_vec());
    }

    fn unread() -> BaseCheck {
        BaseCheck::Unread("git fetch origin main failed: no route".to_string())
    }

    #[test]
    fn a_behind_answer_for_a_pull_request_merged_meanwhile_reports_it_merged() {
        // The opening read, the round's re-read, then the read after `behind`.
        let script = Script::new(green(), vec![open(SHA), open(SHA), merged_at(SHA)]);
        base_answers(&script, &[BaseCheck::Behind]);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.status.exit(), EXIT_MERGED);
        assert!(verdict.already_merged);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_behind_answer_for_a_pull_request_moved_meanwhile_ends_head_moved() {
        let script = Script::new(green(), vec![open(SHA), open(SHA), open(OTHER_SHA)]);
        base_answers(&script, &[BaseCheck::Behind]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "head-moved")
        );
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_signal_during_the_read_after_a_behind_answer_ends_130() {
        let mut script = Script::new(green(), vec![open(SHA), open(SHA), open(SHA)]);
        script.signal_on_view = Some((3, SIGINT));
        base_answers(&script, &[BaseCheck::Behind]);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.status.exit(), 130);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_failed_read_after_a_behind_answer_still_ends_behind_and_says_so() {
        let script = Script::new(
            green(),
            vec![open(SHA), open(SHA), Err("no route".to_string()), open(SHA)],
        );
        base_answers(&script, &[BaseCheck::Behind]);
        let verdict = run_script(&script, 3600);
        assert_eq!(verdict.status.as_str(), "behind");
        assert!(verdict
            .why
            .unwrap()
            .contains("this run merged nothing; the pull request could not be re-read"));
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_head_behind_its_base_at_the_merge_round_is_not_merged() {
        let script = Script::new(green(), vec![open(SHA)]);
        base_answers(&script, &[BaseCheck::Behind]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "behind")
        );
        assert_eq!(*script.merges.borrow(), 0);
        assert_eq!(
            *script.base_asked.borrow(),
            vec![("main".to_string(), SHA.to_string())]
        );
        assert_eq!(
            verdict.why.unwrap(),
            "head 0123456 does not contain origin/main; nothing was merged; run these on the pull request's branch"
        );
        assert!(note_at(&script, "checking 0123456 contains origin/main").is_some());
    }

    #[test]
    fn an_unread_base_before_any_request_ends_11_without_merging() {
        let script = Script::new(green(), vec![open(SHA)]);
        base_answers(&script, &[unread()]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_BLOCKED, "unreadable")
        );
        assert_eq!(*script.merges.borrow(), 0);
        assert_eq!(
            verdict.why.unwrap(),
            "cannot check that head 0123456 contains origin/main: git fetch origin main failed: no route"
        );
        assert_eq!(verdict.next, vec!["greengate ship 7".to_string()]);
    }

    #[test]
    fn a_lost_race_then_behind_is_not_merged_again_and_says_how_to_go_on() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        base_answers(&script, &[BaseCheck::Contains, BaseCheck::Behind]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "behind")
        );
        assert_eq!(*script.merges.borrow(), 1);
        assert!(verdict
            .why
            .unwrap()
            .contains("branch; the forge refused the merge once"));
        assert_eq!(
            verdict.next,
            vec![
                "git rebase origin/main".to_string(),
                "greengate land --force".to_string(),
                "greengate ship 7".to_string(),
            ]
        );
    }

    #[test]
    fn a_lost_race_then_an_unread_base_ends_12_rejected() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        base_answers(&script, &[BaseCheck::Contains, unread()]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "rejected")
        );
        assert_eq!(*script.merges.borrow(), 1);
        assert_eq!(verdict.next, vec!["greengate ship 7".to_string()]);
    }

    #[test]
    fn a_signal_during_the_base_check_ends_130_without_merging() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.signal_on_base_check = Some(SIGINT);
        base_answers(&script, &[BaseCheck::Behind]);
        assert_eq!(run_script(&script, 3600).status.exit(), 130);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_signal_during_a_base_check_after_a_request_ends_12() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        script.signal_on_base_check = Some(SIGINT);
        script.signal_on_base_check_number = 2;
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "rejected")
        );
        assert_eq!(script.base_asked.borrow().len(), 2);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn with_merging_off_git_is_never_asked_about_the_base() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.merge_allowed = false;
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_ENVIRONMENT);
        assert!(script.base_asked.borrow().is_empty());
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
        assert_eq!(verdict.status.exit(), EXIT_MERGED);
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "rejected")
        );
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
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
        let mut script = Script::new(green(), vec![open(SHA), open(SHA), merged_at(OTHER_SHA)]);
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "foreign-merge")
        );
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_lost_race_with_an_unreadable_read_back_ends_12_not_13() {
        let mut script = Script::new(green(), vec![open(SHA), open(SHA), Err("down".into())]);
        script.reply = raced();
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "rejected")
        );
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_signal_after_a_lost_race_ends_12_never_130_or_143() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        script.signal_on_merge = Some(SIGTERM);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "rejected")
        );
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
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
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
            (verdict.status.exit(), verdict.status.as_str()),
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
            (verdict.status.exit(), verdict.status.as_str()),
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
            (verdict.status.exit(), verdict.status.as_str()),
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
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
        assert_eq!(*script.checked.borrow(), vec![OTHER_SHA.to_string()]);
        assert_eq!(*script.merged_heads.borrow(), vec![OTHER_SHA.to_string()]);
    }

    #[test]
    fn a_red_new_head_on_a_re_read_exits_10() {
        let script = Script::new(
            vec![Ok(vec![check("build", Outcome::Red)])],
            vec![unmergeable(SHA), open(OTHER_SHA)],
        );
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_RED);
        assert_eq!(*script.checked.borrow(), vec![OTHER_SHA.to_string()]);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_re_read_showing_merged_or_closed_ends_without_reading_checks() {
        let script = Script::new(green(), vec![unmergeable(SHA), merged_at(SHA)]);
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
        assert!(script.checked.borrow().is_empty());
        let closed = unmergeable(SHA).map(|view| PrView {
            state: PrState::ClosedUnmerged,
            ..view
        });
        let script = Script::new(green(), vec![unmergeable(SHA), closed]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "closed")
        );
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
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
        assert!(note_at(&script, "pull request read failed (2/3): down").is_some());
    }

    #[test]
    fn a_failed_last_re_read_ends_11_with_the_rerun_line() {
        let script = Script::new(green(), vec![unmergeable(SHA), Err("down".into())]);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_BLOCKED, "unreadable")
        );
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
        assert_eq!(run_script(&script, 3600).status.exit(), 143);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_signal_during_the_last_first_read_ends_143_not_11_or_12() {
        for last in [unmergeable(SHA), Err("killed".into())] {
            let mut script = Script::new(green(), vec![unmergeable(SHA), unmergeable(SHA), last]);
            script.signal_on_view = Some((3, SIGTERM));
            assert_eq!(run_script(&script, 3600).status.exit(), 143);
            assert_eq!(*script.merges.borrow(), 0);
        }
    }

    #[test]
    fn a_signal_during_a_read_that_shows_merged_still_ends_0() {
        let mut script = Script::new(green(), vec![unmergeable(SHA), merged_at(SHA)]);
        script.signal_on_view = Some((2, SIGTERM));
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
    }

    #[test]
    fn wait_zero_still_reads_a_re_tested_pull_request_again() {
        let script = Script::new(
            green(),
            vec![unmergeable(SHA), open(SHA), open(SHA), merged_at(SHA)],
        );
        assert_eq!(run_script(&script, 0).status.exit(), EXIT_MERGED);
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
        assert_eq!(run_script(&script, 540).status.exit(), EXIT_MERGED);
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
            assert_eq!(run_script(&script, 3600).status.exit(), EXIT_MERGED);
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
            (verdict.status.exit(), verdict.status.as_str()),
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "rejected")
        );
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
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_REFUSED, "rejected")
        );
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
        assert_eq!(run_script(&script, 3600).status.exit(), 143);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_pause_that_does_not_fit_the_deadline_ends_75_after_one_request() {
        let mut script = Script::new(green(), vec![open(SHA)]);
        script.reply = raced();
        // 520 s + 3 calls of 25 s fit 595 s; the 4 s pause before round 2 does not.
        *script.clock.borrow_mut() = Duration::from_secs(520);
        let verdict = run_script(&script, 3600);
        assert_eq!(
            (verdict.status.exit(), verdict.status.as_str()),
            (EXIT_PENDING, "pending")
        );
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

    fn view_in(merge_state: MergeState) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Open,
            head_sha: SHA.into(),
            base_ref: "main".into(),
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
        assert_eq!(verdict.status.exit(), EXIT_REFUSED);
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
        assert_eq!(run_script(&script, 3600).status.exit(), EXIT_REFUSED);
        assert!(*script.clock.borrow() >= UNKNOWN_REREAD);
    }

    #[test]
    fn zero_checks_at_the_deadline_say_so_and_exit_75() {
        let script = Script::new(vec![Ok(vec![])], vec![open(SHA)]);
        let verdict = run_script(&script, 30);
        assert_eq!(verdict.status.exit(), EXIT_PENDING);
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
        let over = parse_options(&args(&["--wait", "571"]))
            .unwrap_err()
            .to_string();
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
        let after = parse_options(&args(&["--", "--json"]))
            .unwrap_err()
            .to_string();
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
        assert_eq!(verdict.status.exit(), EXIT_PENDING);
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
        for (status, exit, state) in [
            (ShipStatus::Merged, 0, "ok"),
            (ShipStatus::Red, 10, "bad"),
            (ShipStatus::Blocked, 11, "blocked"),
            (ShipStatus::Rejected, 12, "blocked"),
            (ShipStatus::OutcomeUnknown, 13, "blocked"),
            (ShipStatus::Pending, 75, "pending"),
            (ShipStatus::Interrupted(2), 130, "stopped"),
            (ShipStatus::Interrupted(15), 143, "stopped"),
            (ShipStatus::Environment, 1, "error"),
            (ShipStatus::Usage, 2, "error"),
        ] {
            assert_eq!((status.exit(), status.state()), (exit, state), "{status:?}");
        }
    }

    #[test]
    fn every_status_has_its_exit_word_and_state() {
        for (status, exit, word, state) in [
            (ShipStatus::Merged, 0, "merged", "ok"),
            (ShipStatus::Environment, 1, "environment", "error"),
            (ShipStatus::Usage, 2, "usage", "error"),
            (ShipStatus::NotFound, 3, "unknown", "unknown"),
            (ShipStatus::Red, 10, "red", "bad"),
            (ShipStatus::Blocked, 11, "blocked", "blocked"),
            (ShipStatus::Unreadable, 11, "unreadable", "blocked"),
            (ShipStatus::ForeignMerge, 12, "foreign-merge", "blocked"),
            (ShipStatus::Rejected, 12, "rejected", "blocked"),
            (ShipStatus::HeadMoved, 12, "head-moved", "blocked"),
            (ShipStatus::Conflicting, 12, "conflicting", "blocked"),
            (ShipStatus::Behind, 12, "behind", "blocked"),
            (ShipStatus::Closed, 12, "closed", "blocked"),
            (ShipStatus::OutcomeUnknown, 13, "unknown", "blocked"),
            (ShipStatus::Pending, 75, "pending", "pending"),
            (ShipStatus::Interrupted(2), 130, "interrupted", "stopped"),
            (ShipStatus::Interrupted(15), 143, "interrupted", "stopped"),
        ] {
            assert_eq!(
                (status.exit(), status.as_str(), status.state()),
                (exit, word, state),
                "{status:?}"
            );
        }
    }

    #[test]
    fn a_gateway_error_prints_its_message_and_only_a_missing_pr_is_not_found() {
        for (error, text) in [
            (GatewayError::NotFound("gone".into()), "gone"),
            (GatewayError::Call("down".into()), "down"),
            (GatewayError::Response("garbled".into()), "garbled"),
        ] {
            assert_eq!(error.to_string(), text);
        }
        for gone in ["Could not resolve to a PullRequest", "gh: x (HTTP 404)"] {
            assert_eq!(
                GatewayError::from_call(gone.into()),
                GatewayError::NotFound(gone.into())
            );
        }
        assert_eq!(
            GatewayError::from_call("gh: x (HTTP 422)".into()),
            GatewayError::Call("gh: x (HTTP 422)".into())
        );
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
    fn each_options_error_prints_what_was_wrong() {
        for (error, text) in [
            (
                OptionsError::WaitNotSeconds("x".into()),
                "--wait needs a non-negative integer, got `x`",
            ),
            (
                OptionsError::WaitAboveCap(571),
                "--wait 571 is above 570: the Bash tool ends a call at 600 s, so a longer cap is no cap",
            ),
            (
                OptionsError::WaitWithoutValue,
                "--wait needs a number of seconds",
            ),
            (
                OptionsError::UnknownArgument("--x".into()),
                "unknown argument `--x`; takes [<pr>] [--wait SECONDS] [--json]",
            ),
            (
                OptionsError::SecondPullRequest,
                "takes at most one pull request",
            ),
            (
                OptionsError::NotAPullRequest("x".into()),
                "`x` is not a pull request number",
            ),
        ] {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn only_a_merged_run_fast_forwards_the_live_checkout() {
        let forwards_of = |status| {
            let script = Script::new(vec![Ok(vec![])], vec![open(SHA)]);
            let verdict = ended(status, SHA, &[], "why", vec![]);
            conclude(&script, &Options::default(), 7, &verdict);
            script.forwards.into_inner()
        };
        assert_eq!(forwards_of(ShipStatus::Merged), 1);
        for status in [
            ShipStatus::Environment,
            ShipStatus::Red,
            ShipStatus::Rejected,
            ShipStatus::OutcomeUnknown,
            ShipStatus::Pending,
            ShipStatus::Interrupted(15),
        ] {
            assert_eq!(forwards_of(status), 0, "{status:?}");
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
        assert_eq!(verdict.status.exit(), 130);
        assert!(verdict.next.is_empty());
    }
}
