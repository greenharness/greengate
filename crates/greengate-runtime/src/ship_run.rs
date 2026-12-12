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
//! Exit codes: 0 merged, 10 a check is red, 11 pending or timed out (or the
//! checks could not be read) before the merge request, 12 not mergeable, head
//! moved, foreign merge or policy rejection, 13 outcome unknown after the
//! merge request, 1 environment or credential failure, 2 usage.

use crate::bounded_child::{run, ChildRead, Limits, Stdin};
use crate::forge::{self, CheckState, CheckStatus, ForgeKind, Remote};
use crate::json::escape;
use crate::json_read::{self, Value};
use crate::live_ff;
use crate::names::BIN;
use crate::posix_signal::{libc_signal, SIGINT, SIGTERM};
use crate::ship::{self, Decision, Outcome, Report, Settled};
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

pub const SWITCHES: &[&str] = &["--json"];
pub const VALUED: &[&str] = &["--wait"];

pub const EXIT_MERGED: i32 = 0;
pub const EXIT_ENVIRONMENT: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_RED: i32 = 10;
pub const EXIT_PENDING: i32 = 11;
pub const EXIT_REFUSED: i32 = 12;
pub const EXIT_UNKNOWN: i32 = 13;
/// The exit of a process ended by signal `n` is `128 + n`: 130 for SIGINT,
/// 143 for SIGTERM.
const EXIT_SIGNAL_BASE: i32 = 128;

const DEFAULT_WAIT_SECONDS: u64 = 3600;
const POLL_INTERVAL_UNITS: u64 = 15;
/// What one second of `--wait` and of the poll interval lasts, in
/// milliseconds, outside the test knob.
const MILLIS_PER_UNIT: u64 = 1000;
/// Names the milliseconds one "second" lasts, so a test that waits 5 s and
/// polls every 15 s runs in a fraction of a second.
const TIME_UNIT_ENV: &str = "GREENGATE_SHIP_TIME_UNIT_MS";
const HEARTBEAT: Duration = Duration::from_secs(60);
const MAX_FAILED_ROUNDS: u32 = 5;
const CALL_DEADLINE: Duration = Duration::from_secs(45);
const MAX_STREAM_BYTES: usize = 4 << 20;
const FORGEJO_MERGE_KEY: &str = "greengate.ship.forgejo-merge";

/// Whether a pull request is open, merged or closed without a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Open,
    Merged,
    ClosedUnmerged,
}

/// What the forge says about the pull request right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrView {
    pub state: PrState,
    pub head_sha: String,
    /// The forge reports a merge conflict.
    pub conflicting: bool,
}

/// How the forge answered the merge request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeReply {
    Accepted,
    /// The forge answered and refused: a policy, a conflict, a moved head.
    Rejected(String),
    /// No usable answer: a timeout, a lost connection.
    Unknown(String),
}

/// The forge, as `flow` needs it. Implemented by [`CliGateway`]; tests
/// implement it with a script.
pub trait Gateway {
    fn view(&self) -> Result<PrView, String>;
    fn checks(&self, head_sha: &str) -> Result<Vec<CheckStatus>, String>;
    fn merge(&self, head_sha: &str) -> MergeReply;
    /// Time since the flow began.
    fn elapsed(&self) -> Duration;
    fn pause(&self, how_long: Duration);
    /// One progress line, for stderr.
    fn note(&self, line: &str);
    /// The number of a SIGINT or SIGTERM received since the flow began.
    fn signal(&self) -> Option<i32>;
}

fn interrupted(gw: &dyn Gateway, head: &str, checks: &[Settled]) -> Option<Flow> {
    let sig = gw.signal()?;
    Some(ended(
        EXIT_SIGNAL_BASE + sig,
        "interrupted",
        head,
        checks,
        format!("signal {sig} received before the merge request; nothing was merged"),
        vec!["greengate ship".to_string()],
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
    }
}

fn merged(sha: &str, checks: &[Settled], already_merged: bool) -> Flow {
    Flow {
        exit: EXIT_MERGED,
        status: "merged",
        sha: sha.to_string(),
        checks: checks.to_vec(),
        why: None,
        next: Vec::new(),
        already_merged,
    }
}

fn to_report(status: &CheckStatus) -> Report {
    let outcome = match status.state {
        CheckState::Pass | CheckState::Skipped => Outcome::Pass,
        CheckState::Fail => Outcome::Red,
        CheckState::Pending => Outcome::Pending,
    };
    Report {
        context: status.name.clone(),
        outcome,
        at: 0,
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

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

/// Read the pull request again after a merge request and say what became of it.
fn verify(gw: &dyn Gateway, head: &str, checks: &[Settled], reply: MergeReply) -> Flow {
    let view = gw.view();
    match (&reply, view) {
        (_, Ok(v)) if v.state == PrState::Merged && v.head_sha == head => {
            merged(head, checks, false)
        }
        (_, Ok(v)) if v.state == PrState::Merged => ended(
            EXIT_REFUSED,
            "foreign-merge",
            head,
            checks,
            format!(
                "merged at another head {}, not the judged {}",
                short(&v.head_sha),
                short(head)
            ),
            vec![],
        ),
        (MergeReply::Rejected(why), _) => ended(
            EXIT_REFUSED,
            "rejected",
            head,
            checks,
            format!("the forge refused the merge: {why}"),
            vec![format!("{BIN} ship")],
        ),
        (_, Ok(_)) => ended(
            EXIT_UNKNOWN,
            "unknown",
            head,
            checks,
            "the merge was requested but the pull request does not read as merged",
            vec!["read the pull request, then re-run: greengate ship".to_string()],
        ),
        (_, Err(e)) => ended(
            EXIT_UNKNOWN,
            "unknown",
            head,
            checks,
            format!("the merge was requested and the outcome could not be read: {e}"),
            vec!["read the pull request, then re-run: greengate ship".to_string()],
        ),
    }
}

/// Poll to the deadline, decide, merge pinned to the judged head and verify.
/// Nothing is merged on any exit but 0, 12 after a rejection, and 13.
pub fn flow(gw: &dyn Gateway, wait: Duration, interval: Duration) -> Flow {
    let first = match gw.view() {
        Ok(v) => v,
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
    let head = first.head_sha.clone();
    match first.state {
        PrState::Merged => return merged(&head, &[], true),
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
        PrState::Open if first.conflicting => {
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

    gw.note(&format!(
        "waiting on checks for {}, deadline {}s",
        short(&head),
        wait.as_secs()
    ));
    let mut failed_rounds = 0u32;
    let mut last_line = String::new();
    let mut last_said = Duration::ZERO;
    let mut settled: Vec<Settled> = Vec::new();
    loop {
        if let Some(stopped) = interrupted(gw, &head, &settled) {
            return stopped;
        }
        match gw.checks(&head) {
            Err(e) => {
                failed_rounds += 1;
                gw.note(&format!(
                    "check read failed ({failed_rounds}/{MAX_FAILED_ROUNDS}): {e}"
                ));
                if failed_rounds >= MAX_FAILED_ROUNDS {
                    return ended(
                        EXIT_PENDING,
                        "pending",
                        &head,
                        &settled,
                        format!("checks could not be read {MAX_FAILED_ROUNDS} times in a row: {e}"),
                        vec!["greengate ship".to_string()],
                    );
                }
            }
            Ok(statuses) => {
                failed_rounds = 0;
                let reports: Vec<Report> = statuses.iter().map(to_report).collect();
                settled = ship::dedupe(&reports);
                match ship::decide(&settled, false) {
                    Decision::Proceed => break,
                    Decision::Refuse { code, .. } if code == ship::EXIT_RED => {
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
                    Decision::Refuse { code, .. }
                        if code == ship::EXIT_BLOCKED && settled.is_empty() => {}
                    Decision::Refuse { reason, .. } => {
                        return ended(
                            EXIT_PENDING,
                            "blocked",
                            &head,
                            &settled,
                            reason,
                            vec!["greengate ship".to_string()],
                        );
                    }
                    Decision::Pending => {}
                }
                let line = summary(&settled);
                let now = gw.elapsed();
                if line != last_line || now.saturating_sub(last_said) >= HEARTBEAT {
                    gw.note(&line);
                    last_line = line;
                    last_said = now;
                }
            }
        }
        let elapsed = gw.elapsed();
        if elapsed >= wait {
            let pending = names_where(&settled, Outcome::Pending).join(", ");
            return ended(
                EXIT_PENDING,
                "pending",
                &head,
                &settled,
                format!("checks still pending at the deadline: {pending}"),
                vec!["greengate ship --wait <seconds>".to_string()],
            );
        }
        gw.pause(interval.min(wait - elapsed));
    }

    match gw.view() {
        Ok(v) if v.state == PrState::Merged && v.head_sha == head => {
            return merged(&head, &settled, false)
        }
        Ok(v) if v.state == PrState::Open && v.head_sha == head && !v.conflicting => {}
        Ok(v) => {
            return ended(
                EXIT_REFUSED,
                "head-moved",
                &head,
                &settled,
                format!(
                    "the pull request changed before the merge (head {}, judged {})",
                    short(&v.head_sha),
                    short(&head)
                ),
                vec!["greengate ship".to_string()],
            )
        }
        Err(e) => {
            return ended(
                EXIT_PENDING,
                "pending",
                &head,
                &settled,
                format!("cannot re-read the pull request before the merge: {e}"),
                vec!["greengate ship".to_string()],
            )
        }
    }
    if let Some(stopped) = interrupted(gw, &head, &settled) {
        return stopped;
    }
    gw.note(&format!(
        "merging {} pinned to the judged head",
        short(&head)
    ));
    let reply = gw.merge(&head);
    let result = verify(gw, &head, &settled, reply);
    if let Some(sig) = gw.signal() {
        gw.note(&format!(
            "signal {sig} arrived after the merge request; verification finished first"
        ));
    }
    result
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    pr: Option<u64>,
    wait: Option<u64>,
    json: bool,
}

fn parse_options(args: &[OsString]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut it = args.iter().map(|a| a.to_string_lossy().into_owned());
    let seconds = |text: &str| {
        text.parse::<u64>()
            .map_err(|_| format!("--wait needs a non-negative integer, got `{text}`"))
    };
    while let Some(word) = it.next() {
        if word == "--json" {
            options.json = true;
        } else if word == "--wait" {
            let value = it.next().ok_or("--wait needs a number of seconds")?;
            options.wait = Some(seconds(&value)?);
        } else if let Some(value) = word.strip_prefix("--wait=") {
            options.wait = Some(seconds(value)?);
        } else if word.starts_with('-') {
            return Err(format!(
                "unknown argument `{word}`; takes [<pr>] [--wait SECONDS] [--json]"
            ));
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

enum Exec {
    Done {
        success: bool,
        stdout: String,
        stderr: String,
    },
    /// Did not run, timed out or overflowed.
    Lost(String),
}

fn exec(program: &str, args: &[String], stdin: Stdin<'_>, dir: Option<&Path>) -> Exec {
    let mut command = Command::new(program);
    command
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1");
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let limits = Limits {
        deadline: CALL_DEADLINE,
        max_stream_bytes: MAX_STREAM_BYTES,
    };
    match run(&mut command, stdin, limits) {
        Ok(ChildRead::Exited { status, captured }) => Exec::Done {
            success: status.success(),
            stdout: String::from_utf8_lossy(&captured.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&captured.stderr).trim().to_string(),
        },
        Ok(ChildRead::TimedOut(_)) => Exec::Lost(format!("{program} did not finish in time")),
        Ok(ChildRead::Overflowed(_)) => Exec::Lost(format!("{program} printed too much")),
        Err(e) => Exec::Lost(format!("{program} did not run: {e}")),
    }
}

fn git_out(args: &[&str]) -> Option<String> {
    let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
    match exec("git", &args, Stdin::Null, None) {
        Exec::Done {
            success: true,
            stdout,
            ..
        } if !stdout.is_empty() => Some(stdout),
        _ => None,
    }
}

fn num(value: Option<&Value>) -> Option<u64> {
    match value? {
        Value::Num(text) => text.parse().ok(),
        _ => None,
    }
}

/// The forge through `gh`, `curl` and `git`.
pub struct CliGateway {
    remote: Remote,
    pr: u64,
    netrc: String,
    client_cert: Option<(String, Option<String>)>,
    started: Instant,
}

impl CliGateway {
    fn forgejo(&self, mut argv: Vec<String>) -> Vec<String> {
        if let Some((cert, key)) = &self.client_cert {
            argv.extend(["--cert".to_string(), cert.clone()]);
            if let Some(key) = key {
                argv.extend(["--key".to_string(), key.clone()]);
            }
        }
        argv
    }

    fn read_ok(&self, program: &str, argv: &[String]) -> Result<String, String> {
        match exec(program, argv, Stdin::Null, None) {
            Exec::Done {
                success: true,
                stdout,
                ..
            } => Ok(stdout),
            Exec::Done { stderr, stdout, .. } => {
                Err(if stderr.is_empty() { stdout } else { stderr })
            }
            Exec::Lost(why) => Err(why),
        }
    }
}

fn parse_view(kind: ForgeKind, text: &str) -> Result<PrView, String> {
    let value = json_read::parse(text).ok_or("pull request response is not JSON")?;
    let missing = |field: &str| format!("pull request response has no usable `{field}`");
    match kind {
        ForgeKind::Github => {
            let state = match value.get("state").and_then(Value::as_str) {
                Some("OPEN") => PrState::Open,
                Some("MERGED") => PrState::Merged,
                Some("CLOSED") => PrState::ClosedUnmerged,
                _ => return Err(missing("state")),
            };
            let head_sha = value
                .get("headRefOid")
                .and_then(Value::as_str)
                .ok_or_else(|| missing("headRefOid"))?
                .to_string();
            Ok(PrView {
                state,
                head_sha,
                conflicting: value.get("mergeable").and_then(Value::as_str) == Some("CONFLICTING"),
            })
        }
        ForgeKind::Forgejo => {
            let merged = matches!(value.get("merged"), Some(Value::Bool(true)));
            let state = match value.get("state").and_then(Value::as_str) {
                _ if merged => PrState::Merged,
                Some("open") => PrState::Open,
                Some("closed") => PrState::ClosedUnmerged,
                _ => return Err(missing("state")),
            };
            let head_sha = value
                .get("head")
                .and_then(|h| h.get("sha"))
                .and_then(Value::as_str)
                .ok_or_else(|| missing("head.sha"))?
                .to_string();
            Ok(PrView {
                state,
                head_sha,
                conflicting: matches!(value.get("mergeable"), Some(Value::Bool(false))),
            })
        }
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
                &self.forgejo(forge::forgejo_pr_view_argv(
                    &self.remote.host,
                    &self.remote.repo,
                    self.pr,
                    &self.netrc,
                )),
            )?,
        };
        parse_view(self.remote.kind, &text)
    }

    fn checks(&self, head_sha: &str) -> Result<Vec<CheckStatus>, String> {
        match self.remote.kind {
            ForgeKind::Github => {
                // `gh pr checks` exits non-zero for red and pending checks
                // and still prints the JSON.
                let argv = forge::gh_checks_argv(&self.remote.repo, self.pr);
                match exec("gh", &argv, Stdin::Null, None) {
                    Exec::Done { stdout, .. } if !stdout.is_empty() => {
                        forge::parse_gh_checks(&stdout).map_err(|e| e.to_string())
                    }
                    Exec::Done { stderr, .. } if stderr.contains("no checks reported") => {
                        Ok(Vec::new())
                    }
                    Exec::Done { stderr, .. } => Err(stderr),
                    Exec::Lost(why) => Err(why),
                }
            }
            ForgeKind::Forgejo => {
                let text = self.read_ok(
                    "curl",
                    &self.forgejo(forge::forgejo_status_argv(
                        &self.remote.host,
                        &self.remote.repo,
                        head_sha,
                        &self.netrc,
                    )),
                )?;
                forge::parse_forgejo_status(&text).map_err(|e| e.to_string())
            }
        }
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
                self.forgejo(forge::forgejo_merge_argv(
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
        match exec(program, &argv, stdin, None) {
            Exec::Done { success: true, .. } => MergeReply::Accepted,
            Exec::Done { stderr, stdout, .. } => {
                MergeReply::Rejected(if stdout.is_empty() { stderr } else { stdout })
            }
            Exec::Lost(why) => MergeReply::Unknown(why),
        }
    }

    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    fn pause(&self, how_long: Duration) {
        let until = Instant::now() + how_long;
        while self.signal().is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(SIGNAL_SLICE));
        }
    }

    fn note(&self, line: &str) {
        say(line);
    }

    fn signal(&self) -> Option<i32> {
        match RECEIVED_SIGNAL.load(Ordering::SeqCst) {
            0 => None,
            sig => Some(sig),
        }
    }
}

const SIGNAL_SLICE: Duration = Duration::from_millis(200);

/// Set by [`on_signal`], read between poll rounds; 0 when none arrived.
static RECEIVED_SIGNAL: AtomicI32 = AtomicI32::new(0);

/// Async-signal-safe: one atomic store, no allocation, no lock, no wait.
extern "C" fn on_signal(sig: i32) {
    RECEIVED_SIGNAL.store(sig, Ordering::SeqCst);
}

fn install_signal_handlers() {
    for sig in [SIGINT, SIGTERM] {
        // SAFETY: `on_signal` only stores to an atomic.
        unsafe { libc_signal(sig, on_signal as *const () as usize) };
    }
}

/// The length of one "second" of `--wait` and of the poll interval. The
/// override is read only in a build with debug assertions, which is the build
/// the integration tests run; a release binary ignores it.
fn millis_per_unit() -> u64 {
    if cfg!(debug_assertions) {
        if let Some(millis) = std::env::var(TIME_UNIT_ENV)
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            return millis;
        }
    }
    MILLIS_PER_UNIT
}

fn say(line: &str) {
    let _ = writeln!(std::io::stderr(), "{BIN}: ship: {line}");
}

fn out(line: &str) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

fn outcome_word(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Pass => "pass",
        Outcome::Pending => "pending",
        Outcome::Red => "red",
        Outcome::Blocked => "blocked",
    }
}

fn json_report(pr: u64, flow: &Flow, live: &str) -> String {
    let checks: Vec<String> = flow
        .checks
        .iter()
        .map(|c| {
            format!(
                "{{\"name\":\"{}\",\"outcome\":\"{}\"}}",
                escape(&c.context),
                outcome_word(c.outcome)
            )
        })
        .collect();
    format!(
        "{{\"status\":\"{}\",\"exit\":{},\"pr\":{pr},\"sha\":\"{}\",\"checks\":[{}],\"live\":\"{}\"}}",
        flow.status,
        flow.exit,
        escape(&flow.sha),
        checks.join(","),
        escape(live)
    )
}

fn live_checkout() -> Option<String> {
    let listing = git_out(&["worktree", "list", "--porcelain"])?;
    let first = listing.lines().next()?;
    first.strip_prefix("worktree ").map(str::to_string)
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
            let at = git_out(&["-C", &dir, "rev-parse", "--short", "HEAD"]).unwrap_or_default();
            format!("fast-forwarded to {at}")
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

fn config(key: &str) -> Option<String> {
    git_out(&["config", "--get", key])
}

fn fail(options: &Options, why: &str, next: &str, exit: i32) -> i32 {
    say(&format!("why: {why}"));
    if !next.is_empty() {
        say(&format!("next: {next}"));
    }
    if options.json {
        out(&format!(
            "{{\"status\":\"{}\",\"exit\":{exit},\"pr\":{},\"sha\":\"\",\"checks\":[],\"live\":\"\"}}",
            if exit == EXIT_USAGE { "usage" } else { "environment" },
            options.pr.unwrap_or(0)
        ));
    }
    exit
}

fn resolve_pr(remote: &Remote, netrc: &str, cert: &[String]) -> Result<u64, String> {
    let branch = git_out(&["symbolic-ref", "--short", "HEAD"])
        .ok_or("no pull request given and HEAD is not on a branch")?;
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
            .map(|a| (*a).to_string())
            .collect();
            let Exec::Done {
                success: true,
                stdout,
                ..
            } = exec("gh", &argv, Stdin::Null, None)
            else {
                return Err(format!("no pull request found for branch {branch}"));
            };
            json_read::parse(&stdout)
                .and_then(|v| num(v.get("number")))
                .ok_or_else(|| format!("no pull request found for branch {branch}"))
        }
        ForgeKind::Forgejo => {
            let mut argv = forge::forgejo_pr_view_argv(&remote.host, &remote.repo, 0, netrc);
            argv.pop();
            argv.push(format!(
                "https://{}/api/v1/repos/{}/pulls?state=open&limit=100",
                remote.host, remote.repo
            ));
            argv.extend(cert.iter().cloned());
            let Exec::Done {
                success: true,
                stdout,
                ..
            } = exec("curl", &argv, Stdin::Null, None)
            else {
                return Err("cannot list pull requests on the forge".to_string());
            };
            let Some(Value::Arr(items)) = json_read::parse(&stdout) else {
                return Err("pull request list is not a JSON array".to_string());
            };
            items
                .iter()
                .find(|item| {
                    item.get("head")
                        .and_then(|h| h.get("ref"))
                        .and_then(Value::as_str)
                        == Some(branch.as_str())
                })
                .and_then(|item| num(item.get("number")))
                .ok_or_else(|| format!("no open pull request found for branch {branch}"))
        }
    }
}

fn netrc_path() -> Result<String, String> {
    if let Some(path) = std::env::var_os("NETRC") {
        return Ok(path.to_string_lossy().into_owned());
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set, so ~/.netrc cannot be found")?;
    Ok(Path::new(&home)
        .join(".netrc")
        .to_string_lossy()
        .into_owned())
}

fn check_netrc(path: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    forge::check_netrc_mode(meta.permissions().mode()).map_err(|e| e.to_string())
}

pub fn command(args: &[OsString]) -> i32 {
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
                &format!("{BIN} ship [<pr>] [--wait SECONDS] [--json]"),
                EXIT_USAGE,
            );
        }
    };
    let Some(url) = git_out(&["remote", "get-url", "origin"]) else {
        return fail(
            &options,
            "cannot read the origin remote",
            "run inside a clone with an origin",
            EXIT_ENVIRONMENT,
        );
    };
    let kind_override = config("greengate.ship.forge").and_then(|v| ForgeKind::from_config(&v));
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

    let mut netrc = String::new();
    let mut cert_argv: Vec<String> = Vec::new();
    let mut client_cert = None;
    if remote.kind == ForgeKind::Forgejo {
        let enabled = config(FORGEJO_MERGE_KEY)
            .is_some_and(|v| matches!(v.as_str(), "on" | "true" | "1" | "yes"));
        if !enabled {
            return fail(
                &options,
                "merging on Forgejo is off",
                &format!("git config {FORGEJO_MERGE_KEY} on"),
                EXIT_ENVIRONMENT,
            );
        }
        netrc = match netrc_path().and_then(|p| check_netrc(&p).map(|()| p)) {
            Ok(path) => path,
            Err(why) => return fail(&options, &why, "chmod 600 ~/.netrc", EXIT_ENVIRONMENT),
        };
        if let Some(cert) = config("greengate.ship.client-cert") {
            let key = config("greengate.ship.client-key");
            cert_argv.extend(["--cert".to_string(), cert.clone()]);
            if let Some(key) = &key {
                cert_argv.extend(["--key".to_string(), key.clone()]);
            }
            client_cert = Some((cert, key));
        }
    }

    if options.pr.is_none() {
        match resolve_pr(&remote, &netrc, &cert_argv) {
            Ok(pr) => options.pr = Some(pr),
            Err(why) => {
                return fail(
                    &options,
                    &why,
                    &format!("{BIN} ship <pr>"),
                    EXIT_ENVIRONMENT,
                )
            }
        }
    }
    let pr = options.pr.unwrap_or(0);
    let unit = millis_per_unit();
    let wait = Duration::from_millis(
        options
            .wait
            .unwrap_or(DEFAULT_WAIT_SECONDS)
            .saturating_mul(unit),
    );
    let interval = Duration::from_millis(POLL_INTERVAL_UNITS * unit);
    let gateway = CliGateway {
        remote,
        pr,
        netrc,
        client_cert,
        started: Instant::now(),
    };
    install_signal_handlers();
    let result = flow(&gateway, wait, interval);
    conclude(&options, pr, &result)
}

fn conclude(options: &Options, pr: u64, result: &Flow) -> i32 {
    let live = if result.exit == EXIT_MERGED {
        fast_forward()
    } else {
        String::new()
    };
    if let Some(why) = &result.why {
        say(&format!("why: {why}"));
    }
    for line in &result.next {
        say(&format!("next: {line}"));
    }
    if options.json {
        out(&json_report(pr, result, &live));
    } else if result.exit == EXIT_MERGED {
        let verb = if result.already_merged {
            "already merged"
        } else {
            "merged"
        };
        let mut line = format!("{verb} #{pr} {}; live: {live}", short(&result.sha));
        line.truncate(79);
        out(&line);
    }
    result.exit
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Script {
        views: RefCell<Vec<Result<PrView, String>>>,
        rounds: RefCell<Vec<Result<Vec<CheckStatus>, String>>>,
        reply: MergeReply,
        merges: RefCell<u32>,
        clock: RefCell<Duration>,
        signal: RefCell<Option<i32>>,
        signal_on_merge: Option<i32>,
    }

    impl Script {
        fn new(
            rounds: Vec<Result<Vec<CheckStatus>, String>>,
            views: Vec<Result<PrView, String>>,
        ) -> Self {
            Script {
                views: RefCell::new(views),
                rounds: RefCell::new(rounds),
                reply: MergeReply::Accepted,
                merges: RefCell::new(0),
                clock: RefCell::new(Duration::ZERO),
                signal: RefCell::new(None),
                signal_on_merge: None,
            }
        }
    }

    impl Gateway for Script {
        fn view(&self) -> Result<PrView, String> {
            let mut views = self.views.borrow_mut();
            if views.len() > 1 {
                views.remove(0)
            } else {
                views[0].clone()
            }
        }
        fn checks(&self, _: &str) -> Result<Vec<CheckStatus>, String> {
            let mut rounds = self.rounds.borrow_mut();
            if rounds.len() > 1 {
                rounds.remove(0)
            } else {
                rounds[0].clone()
            }
        }
        fn merge(&self, _: &str) -> MergeReply {
            *self.merges.borrow_mut() += 1;
            if let Some(sig) = self.signal_on_merge {
                *self.signal.borrow_mut() = Some(sig);
            }
            self.reply.clone()
        }
        fn elapsed(&self) -> Duration {
            *self.clock.borrow()
        }
        fn pause(&self, how_long: Duration) {
            *self.clock.borrow_mut() += how_long;
        }
        fn note(&self, _: &str) {}
        fn signal(&self) -> Option<i32> {
            *self.signal.borrow()
        }
    }

    fn open(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Open,
            head_sha: sha.into(),
            conflicting: false,
        })
    }

    fn merged_at(sha: &str) -> Result<PrView, String> {
        Ok(PrView {
            state: PrState::Merged,
            head_sha: sha.into(),
            conflicting: false,
        })
    }

    fn check(name: &str, state: CheckState) -> CheckStatus {
        CheckStatus {
            name: name.into(),
            state,
        }
    }

    const SHA: &str = "0123456789abcdef";

    fn run_script(script: &Script, wait: u64) -> Flow {
        flow(script, Duration::from_secs(wait), Duration::from_secs(15))
    }

    #[test]
    fn a_red_check_exits_10_without_a_merge_request() {
        let script = Script::new(
            vec![Ok(vec![
                check("build", CheckState::Fail),
                check("lint", CheckState::Pass),
            ])],
            vec![open(SHA)],
        );
        let result = run_script(&script, 3600);
        assert_eq!(result.exit, EXIT_RED);
        assert!(result.why.unwrap().contains("build"));
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_pending_check_at_the_deadline_exits_11_without_a_merge_request() {
        let script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pending)])],
            vec![open(SHA)],
        );
        let result = run_script(&script, 60);
        assert_eq!(result.exit, EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
        assert!(*script.clock.borrow() >= Duration::from_secs(60));
    }

    #[test]
    fn wait_zero_reads_once_and_exits_11_when_pending() {
        let script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pending)])],
            vec![open(SHA)],
        );
        assert_eq!(run_script(&script, 0).exit, EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn five_unreadable_rounds_exit_11_not_10() {
        let script = Script::new(vec![Err("boom".into())], vec![open(SHA)]);
        let result = run_script(&script, 3600);
        assert_eq!(result.exit, EXIT_PENDING);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn green_checks_merge_and_verify() {
        let script = Script::new(
            vec![
                Ok(vec![check("build", CheckState::Pending)]),
                Ok(vec![check("build", CheckState::Pass)]),
            ],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        let result = run_script(&script, 3600);
        assert_eq!(result.exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
        assert!(!result.already_merged);
    }

    #[test]
    fn an_already_merged_pr_is_not_merged_again() {
        let script = Script::new(vec![Ok(vec![])], vec![merged_at(SHA)]);
        let result = run_script(&script, 3600);
        assert_eq!((result.exit, result.already_merged), (EXIT_MERGED, true));
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_moved_head_before_the_merge_exits_12() {
        let script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pass)])],
            vec![open(SHA), open("fedcba9876543210")],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn an_unreadable_outcome_after_the_merge_exits_13() {
        let script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pass)])],
            vec![open(SHA), open(SHA), Err("down".into())],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_UNKNOWN);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_foreign_merge_exits_12() {
        let script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pass)])],
            vec![open(SHA), open(SHA), merged_at("fedcba9876543210")],
        );
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
    }

    #[test]
    fn a_rejected_merge_exits_12() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pass)])],
            vec![open(SHA), open(SHA), open(SHA)],
        );
        script.reply = MergeReply::Rejected("policy".into());
        assert_eq!(run_script(&script, 3600).exit, EXIT_REFUSED);
    }

    #[test]
    fn a_signal_before_the_merge_request_exits_143_without_merging() {
        let script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pass)])],
            vec![open(SHA)],
        );
        *script.signal.borrow_mut() = Some(SIGTERM);
        let result = run_script(&script, 3600);
        assert_eq!(result.exit, 143);
        assert_eq!(*script.merges.borrow(), 0);
        assert_eq!(result.next, vec!["greengate ship".to_string()]);
    }

    #[test]
    fn a_sigint_before_the_merge_request_exits_130() {
        let script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pending)])],
            vec![open(SHA)],
        );
        *script.signal.borrow_mut() = Some(SIGINT);
        assert_eq!(run_script(&script, 3600).exit, 130);
        assert_eq!(*script.merges.borrow(), 0);
    }

    #[test]
    fn a_signal_after_the_merge_request_still_verifies() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pass)])],
            vec![open(SHA), open(SHA), merged_at(SHA)],
        );
        script.signal_on_merge = Some(SIGINT);
        let result = run_script(&script, 3600);
        assert_eq!(result.exit, EXIT_MERGED);
        assert_eq!(*script.merges.borrow(), 1);
    }

    #[test]
    fn a_signal_after_an_unreadable_merge_outcome_exits_13() {
        let mut script = Script::new(
            vec![Ok(vec![check("build", CheckState::Pass)])],
            vec![open(SHA), open(SHA), Err("down".into())],
        );
        script.signal_on_merge = Some(SIGTERM);
        assert_eq!(run_script(&script, 3600).exit, EXIT_UNKNOWN);
    }

    #[test]
    fn options_parse() {
        let args = |words: &[&str]| -> Vec<OsString> { words.iter().map(OsString::from).collect() };
        assert_eq!(
            parse_options(&args(&["12", "--wait", "30", "--json"])),
            Ok(Options {
                pr: Some(12),
                wait: Some(30),
                json: true
            })
        );
        assert_eq!(parse_options(&args(&["--wait=0"])).unwrap().wait, Some(0));
        assert!(parse_options(&args(&["--wait", "-1"])).is_err());
        assert!(parse_options(&args(&["x"])).is_err());
        assert!(parse_options(&args(&["1", "2"])).is_err());
    }
}
