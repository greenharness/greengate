//! `greengate ci wait (--pr N | --sha S | --run ID) [--wait SECONDS] [--json]`:
//! wait for a CI run, or for the checks of a commit, under the wait contract
//! of decisions ADR-0114 and greengate's ADR-0025.
//!
//! [`wait`] is the loop over a [`Source`]; the reading of the forge is
//! `CliSource`, which reuses `ship`'s forge reading (`CliGateway`, the
//! argv and parsers of `forge.rs`, `ship::dedupe`). `CliGateway` is in
//! `ship_gateway.rs`; its `GatewayError` is classified here from its text. The verb reads and never
//! merges; what to do once the wait ends stays with the caller.
//!
//! Exit codes: 0 passed, 10 red (the failing job or check is named), 11
//! blocked or unreadable evidence, 75 still pending at the cap, 3 the target
//! does not exist, 1 environment or credential failure, 2 usage, 130 and 143
//! for SIGINT and SIGTERM.

use crate::forge::{self, ForgeKind, Remote};
use crate::json::escape;
use crate::json_read::{self, Value};
use crate::names::BIN;
use crate::ship::{self, Outcome, Settled};
use crate::ship_gateway::{
    check_netrc, client_cert_from, config, git_output, netrc_path, CliGateway,
};
use crate::ship_run::{
    http_status, install_signal_handlers, millis_per_unit, print_stdout, Gateway, RECEIVED_SIGNAL,
    SIGNAL_SLICE,
};
use std::ffi::OsString;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

pub const SWITCHES: &[&str] = &["--json", "--help", "-h", "--"];
pub const VALUED: &[&str] = &["--pr", "--sha", "--run", "--wait"];

pub const EXIT_OK: i32 = 0;
pub const EXIT_ENVIRONMENT: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_NOT_FOUND: i32 = 3;
pub const EXIT_BAD: i32 = 10;
pub const EXIT_BLOCKED: i32 = 11;
pub const EXIT_PENDING: i32 = 75;
const EXIT_SIGNAL_BASE: i32 = 128;

const DEFAULT_CAP_SECONDS: u64 = 540;
const MAX_CAP_SECONDS: u64 = 570;
const FIRST_INTERVAL: Duration = Duration::from_secs(5);
const MAX_INTERVAL: Duration = Duration::from_secs(30);
const MAX_FAILED_READS: u32 = 5;

/// What is waited on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Pr(u64),
    Sha(String),
    Run(String),
}

impl Target {
    fn flag(&self) -> String {
        match self {
            Target::Pr(number) => format!("--pr {number}"),
            Target::Sha(sha) => format!("--sha {sha}"),
            Target::Run(id) => format!("--run {id}"),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    target: Option<Target>,
    wait: Option<u64>,
    json: bool,
    help: bool,
}

fn usage_line() -> String {
    format!("{BIN} ci wait (--pr N | --sha S | --run ID) [--wait SECONDS] [--json]")
}

fn parse_options(args: &[OsString]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut words = args.iter().map(|a| a.to_string_lossy().into_owned());
    while let Some(word) = words.next() {
        let (name, inline) = match word.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (word.clone(), None),
        };
        let mut value = |what: &str| -> Result<String, String> {
            match inline.clone() {
                Some(value) => Ok(value),
                None => words.next().ok_or(format!("{what} needs a value")),
            }
        };
        let set_target = |target: Target, options: &mut Options| -> Result<(), String> {
            if options.target.is_some() {
                return Err("takes exactly one of --pr, --sha, --run".to_string());
            }
            options.target = Some(target);
            Ok(())
        };
        match name.as_str() {
            "--help" | "-h" => options.help = true,
            "--json" => options.json = true,
            "--wait" => {
                let text = value("--wait")?;
                options.wait = Some(
                    text.parse::<u64>()
                        .map_err(|_| format!("--wait needs a non-negative integer, got `{text}`"))?,
                );
            }
            "--pr" => {
                let text = value("--pr")?;
                let digits = text.strip_prefix('#').unwrap_or(&text);
                let number = digits
                    .parse::<u64>()
                    .map_err(|_| format!("`{text}` is not a pull request number"))?;
                set_target(Target::Pr(number), &mut options)?;
            }
            "--sha" => {
                let text = value("--sha")?;
                let hex = (7..=64).contains(&text.len())
                    && text.chars().all(|c| c.is_ascii_hexdigit());
                if !hex {
                    return Err(format!("`{text}` is not a commit sha (7 to 64 hex digits)"));
                }
                set_target(Target::Sha(text.to_ascii_lowercase()), &mut options)?;
            }
            "--run" => {
                let text = value("--run")?;
                if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
                    return Err(format!("`{text}` is not a run id (digits)"));
                }
                set_target(Target::Run(text), &mut options)?;
            }
            _ => {
                return Err(format!(
                    "unknown argument `{word}`; takes (--pr N | --sha S | --run ID) [--wait SECONDS] [--json]"
                ))
            }
        }
    }
    if !options.help && options.target.is_none() {
        return Err("name what to wait on: --pr N, --sha S or --run ID".to_string());
    }
    if let Some(seconds) = options.wait {
        if seconds > MAX_CAP_SECONDS {
            return Err(format!(
                "--wait {seconds} is above {MAX_CAP_SECONDS} seconds, which the Bash tool's ten-minute kill would cut; re-run the printed `rerun:` command instead"
            ));
        }
    }
    Ok(options)
}

/// One read of the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    Pass,
    /// Red; the names of the failing jobs or checks.
    Red(Vec<String>),
    /// Cannot be told from a pass or a failure.
    Blocked(String),
    Pending(String),
    /// The pull request, commit or run does not exist.
    NotFound(String),
    /// The read itself failed.
    Failed(String),
}

/// What the loop needs: a read and the clock.
pub trait Source {
    fn read(&self) -> Read;
    fn elapsed(&self) -> Duration;
    /// Sleep, ending early on a signal.
    fn pause(&self, how_long: Duration);
    fn signal(&self) -> Option<i32>;
    /// A number in `0.0..1.0` for the poll jitter.
    fn jitter(&self) -> f64;
    /// One progress line for stderr.
    fn note(&self, line: &str);
}

/// How the wait ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub exit: i32,
    pub state: &'static str,
    pub polls: u32,
    pub elapsed: Duration,
    pub detail: String,
    pub failed: Vec<String>,
}

fn verdict(
    exit: i32,
    state: &'static str,
    polls: u32,
    elapsed: Duration,
    detail: String,
    failed: Vec<String>,
) -> Verdict {
    Verdict {
        exit,
        state,
        polls,
        elapsed,
        detail,
        failed,
    }
}

/// The next poll interval: `interval` scaled by ±20 % from `jitter`.
fn jittered(interval: Duration, jitter: f64) -> Duration {
    interval.mul_f64(0.8 + 0.4 * jitter.clamp(0.0, 1.0))
}

/// Read until the target ends, the cap passes, or a signal arrives. `unit` is
/// the length of one "second" (a test shortens it); `cap` is in the same unit.
pub fn wait(
    source: &dyn Source,
    cap: Duration,
    first_interval: Duration,
    max_interval: Duration,
) -> Verdict {
    let mut interval = first_interval;
    let mut polls = 0u32;
    let mut failed_in_a_row = 0u32;
    let mut read_once = false;
    let mut last: String;
    loop {
        if let Some(signal_number) = source.signal() {
            return verdict(
                EXIT_SIGNAL_BASE + signal_number,
                "interrupted",
                polls,
                source.elapsed(),
                format!("signal {signal_number} received; the wait stopped, nothing else changed"),
                vec![],
            );
        }
        polls += 1;
        let reading = source.read();
        let elapsed = source.elapsed();
        let ended = |exit, state, detail: String, failed| {
            verdict(exit, state, polls, elapsed, detail, failed)
        };
        match reading {
            Read::Pass => return ended(EXIT_OK, "ok", "every check passed".to_string(), vec![]),
            Read::Red(names) => {
                let detail = format!("failed: {}", names.join(", "));
                return ended(EXIT_BAD, "bad", detail, names);
            }
            Read::Blocked(why) => return ended(EXIT_BLOCKED, "blocked", why, vec![]),
            Read::NotFound(why) => return ended(EXIT_NOT_FOUND, "unknown", why, vec![]),
            Read::Pending(why) => {
                failed_in_a_row = 0;
                read_once = true;
                last = why;
            }
            Read::Failed(why) => {
                failed_in_a_row += 1;
                last = why;
                if failed_in_a_row >= MAX_FAILED_READS {
                    return unreadable(read_once, polls, elapsed, last);
                }
            }
        }
        if elapsed >= cap {
            if failed_in_a_row > 0 {
                return unreadable(read_once, polls, elapsed, last);
            }
            return ended(EXIT_PENDING, "pending", last, vec![]);
        }
        source.note(&format!(
            "{last}; next read in about {}s",
            interval.as_secs()
        ));
        let remaining = cap.saturating_sub(elapsed);
        source.pause(jittered(interval, source.jitter()).min(remaining));
        interval = interval.mul_f64(1.5).min(max_interval);
    }
}

fn unreadable(read_once: bool, polls: u32, elapsed: Duration, detail: String) -> Verdict {
    if read_once {
        verdict(EXIT_BLOCKED, "unreadable", polls, elapsed, detail, vec![])
    } else {
        verdict(
            EXIT_ENVIRONMENT,
            "environment",
            polls,
            elapsed,
            detail,
            vec![],
        )
    }
}

// ---- reading the forge -------------------------------------------------

/// A run's overall outcome from its `status` and `conclusion` on GitHub.
/// `startup_failure` and `stale` are red here, where `ship` blocks on them.
fn github_run_outcome(status: &str, conclusion: Option<&str>) -> Outcome {
    match conclusion {
        Some("startup_failure" | "stale") if status == "completed" => Outcome::Red,
        _ => ship::github_outcome(status, conclusion),
    }
}

/// A Forgejo Actions run's `status`.
fn forgejo_run_outcome(status: &str) -> Outcome {
    match status {
        "success" | "skipped" => Outcome::Pass,
        "waiting" | "running" | "queued" | "pending" => Outcome::Pending,
        "failure" | "cancelled" | "error" => Outcome::Red,
        _ => Outcome::Blocked,
    }
}

/// One Actions run as read from either forge.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RunDoc {
    outcome: Outcome,
    head_sha: Option<String>,
    word: String,
}

fn parse_run(kind: ForgeKind, text: &str) -> Result<RunDoc, String> {
    let document = json_read::parse(text).ok_or("run response is not JSON")?;
    let status = document
        .get("status")
        .and_then(Value::as_str)
        .ok_or("run response has no usable `status`")?;
    match kind {
        ForgeKind::Github => {
            let conclusion = document.get("conclusion").and_then(Value::as_str);
            Ok(RunDoc {
                outcome: github_run_outcome(status, conclusion),
                head_sha: document
                    .get("head_sha")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                word: conclusion.map_or_else(|| status.to_string(), |c| format!("{status}/{c}")),
            })
        }
        ForgeKind::Forgejo => Ok(RunDoc {
            outcome: forgejo_run_outcome(status),
            head_sha: ["commit_sha", "head_sha"]
                .iter()
                .find_map(|name| document.get(name).and_then(Value::as_str))
                .map(str::to_string),
            word: status.to_string(),
        }),
    }
}

/// The jobs of a GitHub run that did not pass.
fn failed_jobs(text: &str) -> Result<Vec<String>, String> {
    let document = json_read::parse(text).ok_or("jobs response is not JSON")?;
    Ok(document
        .get("jobs")
        .map(Value::items)
        .unwrap_or_default()
        .iter()
        .filter(|job| {
            matches!(
                job.get("conclusion").and_then(Value::as_str),
                Some("failure" | "cancelled" | "timed_out" | "startup_failure" | "action_required")
            )
        })
        .filter_map(|job| job.get("name").and_then(Value::as_str).map(str::to_string))
        .collect())
}

/// Settle a commit's checks into one reading: red outranks blocked, blocked
/// outranks pending, and no checks yet is pending (they may not be created).
fn settle(settled: &[Settled]) -> Read {
    let names = |wanted: Outcome| -> Vec<String> {
        settled
            .iter()
            .filter(|s| s.outcome == wanted)
            .map(|s| s.context.clone())
            .collect()
    };
    let red = names(Outcome::Red);
    let blocked = names(Outcome::Blocked);
    let pending = names(Outcome::Pending);
    if !red.is_empty() {
        Read::Red(red)
    } else if !blocked.is_empty() {
        Read::Blocked(format!("cannot tell: {}", blocked.join(", ")))
    } else if !pending.is_empty() {
        Read::Pending(format!(
            "{} of {} checks pending: {}",
            pending.len(),
            settled.len(),
            pending.join(", ")
        ))
    } else if settled.is_empty() {
        Read::Pending("no checks reported yet".to_string())
    } else {
        Read::Pass
    }
}

fn classify_error(error: String) -> Read {
    let gone = error.contains("Could not resolve to a") || error.contains("no pull requests found");
    match http_status(&error) {
        Some(404 | 422) => Read::NotFound(error),
        _ if gone => Read::NotFound(error),
        _ => Read::Failed(error),
    }
}

/// The forge through `gh`, `curl` and `git`, for one target.
struct CliSource {
    gateway: CliGateway,
    remote: Remote,
    target: Target,
    started: Instant,
}

impl CliSource {
    fn read_sha(&self, sha: &str) -> Read {
        match self.gateway.checks(sha) {
            Ok(reports) => settle(&ship::dedupe(&reports)),
            Err(error) => classify_error(error.to_string()),
        }
    }

    fn read_run(&self, id: &str) -> Read {
        let kind = self.remote.kind;
        let text = match kind {
            ForgeKind::Github => self
                .gateway
                .read_forge("gh", forge::gh_run_argv(&self.remote.repo, id)),
            ForgeKind::Forgejo => self.gateway.read_forge(
                "curl",
                forge::forgejo_run_argv(
                    &self.remote.host,
                    &self.remote.repo,
                    id,
                    self.gateway.netrc(),
                ),
            ),
        };
        let run = match text
            .map_err(|error| error.to_string())
            .and_then(|text| parse_run(kind, &text))
        {
            Ok(run) => run,
            Err(error) => return classify_error(error),
        };
        match run.outcome {
            Outcome::Pass => Read::Pass,
            Outcome::Pending => Read::Pending(format!("run {id} is {}", run.word)),
            Outcome::Blocked => Read::Blocked(format!("run {id} is {}: cannot tell", run.word)),
            Outcome::Red => {
                let mut names = self.failed_names(id, &run).unwrap_or_else(|why| {
                    vec![format!(
                        "run {id} ({}; job names unreadable: {why})",
                        run.word
                    )]
                });
                if names.is_empty() {
                    names.push(format!("run {id} ({})", run.word));
                }
                Read::Red(names)
            }
        }
    }

    /// The failing jobs: GitHub's jobs endpoint; on Forgejo (no per-run jobs
    /// API) the red commit statuses of the run's head sha.
    fn failed_names(&self, id: &str, run: &RunDoc) -> Result<Vec<String>, String> {
        match self.remote.kind {
            ForgeKind::Github => self
                .gateway
                .read_forge("gh", forge::gh_run_jobs_argv(&self.remote.repo, id))
                .map_err(|error| error.to_string())
                .and_then(|text| failed_jobs(&text)),
            ForgeKind::Forgejo => match run.head_sha.as_deref() {
                None => Ok(vec![]),
                Some(sha) => self
                    .gateway
                    .checks(sha)
                    .map_err(|error| error.to_string())
                    .map(|reports| {
                        ship::dedupe(&reports)
                            .into_iter()
                            .filter(|s| s.outcome == Outcome::Red)
                            .map(|s| s.context)
                            .collect()
                    }),
            },
        }
    }
}

impl Source for CliSource {
    fn read(&self) -> Read {
        match &self.target {
            Target::Sha(sha) => self.read_sha(sha),
            Target::Pr(_) => match self.gateway.view() {
                Ok(view) => self.read_sha(&view.head_sha),
                Err(error) => classify_error(error.to_string()),
            },
            Target::Run(id) => self.read_run(id),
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

    fn note(&self, line: &str) {
        say(line);
    }
}

fn rerun_command(target: &Target, cap_seconds: u64) -> String {
    format!("{BIN} ci wait {} --wait {cap_seconds}", target.flag())
}

// ---- the verb ----------------------------------------------------------

fn say(line: &str) {
    if writeln!(std::io::stderr(), "{BIN}: ci wait: {line}").is_err() {
        // A closed stderr: the exit code still carries the verdict.
    }
}

fn say_bare(line: &str) {
    if writeln!(std::io::stderr(), "{line}").is_err() {
        // A closed stderr: the exit code still carries the verdict.
    }
}

fn json_report(options_target: &Target, v: &Verdict, cap_seconds: u64, rerun: &str) -> String {
    let failed: Vec<String> = v
        .failed
        .iter()
        .map(|name| format!("\"{}\"", escape(name)))
        .collect();
    format!(
        "{{\"verb\":\"ci wait\",\"target\":\"{}\",\"state\":\"{}\",\"exit\":{},\"elapsed_s\":{},\"cap_s\":{cap_seconds},\"polls\":{},\"detail\":\"{}\",\"failed\":[{}],\"rerun\":\"{}\"}}",
        escape(&options_target.flag()),
        v.state,
        v.exit,
        v.elapsed.as_secs(),
        v.polls,
        escape(&v.detail),
        failed.join(","),
        escape(rerun),
    )
}

/// Print what the wait came to: the stderr lines and the `--json` object. At
/// 75, 130 and 143 `rerun: <command>` is the last stderr line.
fn conclude(options: &Options, target: &Target, v: &Verdict, cap_seconds: u64) -> i32 {
    let rerun = rerun_command(target, cap_seconds);
    say(&format!("{}: {}", v.state, v.detail));
    for name in &v.failed {
        say_bare(&format!("failed: {name}"));
    }
    if options.json {
        print_stdout(&json_report(target, v, cap_seconds, &rerun));
    }
    if matches!(v.exit, EXIT_PENDING) || v.exit > EXIT_SIGNAL_BASE {
        say_bare(&format!("rerun: {rerun}"));
    }
    v.exit
}

fn fail(options: &Options, why: &str, next: &str, exit: i32) -> i32 {
    say(&format!("why: {why}"));
    if !next.is_empty() {
        say(&format!("next: {next}"));
    }
    if options.json {
        let state = if exit == EXIT_USAGE {
            "usage"
        } else {
            "environment"
        };
        print_stdout(&format!(
            "{{\"verb\":\"ci wait\",\"target\":\"\",\"state\":\"{state}\",\"exit\":{exit},\"elapsed_s\":0,\"cap_s\":0,\"polls\":0,\"detail\":\"{}\",\"failed\":[],\"rerun\":\"\"}}",
            escape(why)
        ));
    }
    exit
}

/// `greengate ci <args>`: only `wait` exists.
pub fn command(args: &[OsString]) -> i32 {
    install_signal_handlers();
    let json = args.iter().any(|a| a == "--json");
    let Some((verb, rest)) = args.split_first() else {
        return fail(
            &Options {
                json,
                ..Options::default()
            },
            "ci takes a verb: wait",
            &usage_line(),
            EXIT_USAGE,
        );
    };
    if verb != "wait" {
        return fail(
            &Options {
                json,
                ..Options::default()
            },
            &format!(
                "unknown ci verb `{}`; only `wait` exists",
                verb.to_string_lossy()
            ),
            &usage_line(),
            EXIT_USAGE,
        );
    }
    let options = match parse_options(rest) {
        Ok(options) => options,
        Err(why) => {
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
    let Some(target) = options.target.clone() else {
        return fail(&options, "no target", &usage_line(), EXIT_USAGE);
    };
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
            );
        }
    };
    let mut netrc = String::new();
    let mut client_cert = None;
    if remote.kind == ForgeKind::Forgejo {
        netrc = match netrc_path().and_then(|path| check_netrc(&path).map(|()| path)) {
            Ok(path) => path,
            Err(why) => return fail(&options, &why, "chmod 600 ~/.netrc", EXIT_ENVIRONMENT),
        };
        client_cert = client_cert_from(config, |name| std::env::var(name).ok());
    }
    let cap_seconds = options.wait.unwrap_or(DEFAULT_CAP_SECONDS);
    let unit = millis_per_unit();
    let cap = Duration::from_millis(cap_seconds.saturating_mul(unit));
    let pr = match &target {
        Target::Pr(number) => *number,
        Target::Sha(_) | Target::Run(_) => 0,
    };
    let source = CliSource {
        gateway: CliGateway::for_reading(remote.clone(), pr, netrc, client_cert.clone()),
        remote: remote.clone(),
        target: target.clone(),
        started: Instant::now(),
    };
    let first = Duration::from_millis(FIRST_INTERVAL.as_secs() * unit);
    let longest = Duration::from_millis(MAX_INTERVAL.as_secs() * unit);
    let outcome = wait(&source, cap, first, longest);
    conclude(&options, &target, &outcome, cap_seconds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Script {
        reads: RefCell<Vec<Read>>,
        clock: Cell<Duration>,
        signal: Cell<Option<i32>>,
        slept: RefCell<Vec<Duration>>,
    }

    impl Script {
        fn new(reads: Vec<Read>) -> Self {
            Script {
                reads: RefCell::new(reads),
                clock: Cell::new(Duration::ZERO),
                signal: Cell::new(None),
                slept: RefCell::new(vec![]),
            }
        }
    }

    impl Source for Script {
        fn read(&self) -> Read {
            let mut reads = self.reads.borrow_mut();
            if reads.len() > 1 {
                reads.remove(0)
            } else {
                reads[0].clone()
            }
        }
        fn elapsed(&self) -> Duration {
            self.clock.get()
        }
        fn pause(&self, how_long: Duration) {
            self.slept.borrow_mut().push(how_long);
            self.clock.set(self.clock.get() + how_long);
        }
        fn signal(&self) -> Option<i32> {
            self.signal.get()
        }
        fn jitter(&self) -> f64 {
            0.5
        }
        fn note(&self, _: &str) {}
    }

    const S: Duration = Duration::from_secs(1);

    fn run(script: &Script, cap_seconds: u64) -> Verdict {
        wait(script, S * cap_seconds as u32, S * 5, S * 30)
    }

    fn pending() -> Read {
        Read::Pending("1 of 2 checks pending: build".to_string())
    }

    #[test]
    fn ok_ends_at_zero() {
        let v = run(&Script::new(vec![pending(), Read::Pass]), 540);
        assert_eq!((v.exit, v.state, v.polls), (0, "ok", 2));
    }

    #[test]
    fn bad_names_the_failing_job() {
        let v = run(
            &Script::new(vec![Read::Red(vec!["test (ubuntu)".into()])]),
            540,
        );
        assert_eq!((v.exit, v.state), (10, "bad"));
        assert_eq!(v.failed, ["test (ubuntu)"]);
        assert!(v.detail.contains("test (ubuntu)"));
    }

    #[test]
    fn pending_at_the_cap_is_75_and_stays_inside_it() {
        let script = Script::new(vec![pending()]);
        let v = run(&script, 60);
        assert_eq!((v.exit, v.state), (75, "pending"));
        assert!(v.elapsed <= S * 60, "{:?}", v.elapsed);
        assert!(script.slept.borrow().iter().all(|d| *d <= S * 36));
    }

    #[test]
    fn a_cap_of_zero_reads_once() {
        let v = run(&Script::new(vec![pending()]), 0);
        assert_eq!((v.exit, v.polls), (75, 1));
        let ok = run(&Script::new(vec![Read::Pass]), 0);
        assert_eq!(ok.exit, 0);
    }

    #[test]
    fn an_unknown_target_is_3() {
        let v = run(&Script::new(vec![Read::NotFound("HTTP 404".into())]), 540);
        assert_eq!((v.exit, v.state), (3, "unknown"));
    }

    #[test]
    fn blocked_evidence_is_11() {
        let v = run(
            &Script::new(vec![Read::Blocked("cannot tell: x".into())]),
            540,
        );
        assert_eq!(v.exit, 11);
    }

    #[test]
    fn five_failed_reads_end_11_after_a_good_one_else_1() {
        let after = run(
            &Script::new(vec![pending(), Read::Failed("net".into())]),
            540,
        );
        assert_eq!((after.exit, after.polls), (11, 6));
        let never = run(&Script::new(vec![Read::Failed("net".into())]), 540);
        assert_eq!((never.exit, never.polls), (1, 5));
    }

    #[test]
    fn a_signal_stops_the_wait_with_128_plus() {
        let script = Script::new(vec![pending()]);
        script.signal.set(Some(15));
        let v = run(&script, 540);
        assert_eq!((v.exit, v.polls), (143, 0));
    }

    #[test]
    fn intervals_grow_by_half_and_cap_at_thirty() {
        let script = Script::new(vec![pending()]);
        run(&script, 540);
        let slept = script.slept.borrow();
        assert_eq!(slept[0], S * 5);
        assert!(slept[1] > slept[0] && slept.iter().all(|d| *d <= S * 30));
    }

    fn argv(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    #[test]
    fn options_need_exactly_one_target_and_a_cap_at_most_570() {
        assert!(parse_options(&argv(&[])).is_err());
        assert!(parse_options(&argv(&["--pr", "1", "--run", "2"])).is_err());
        assert!(parse_options(&argv(&["--run", "x"])).is_err());
        assert!(parse_options(&argv(&["--sha", "zz"])).is_err());
        assert!(parse_options(&argv(&["--run", "2", "--wait", "571"])).is_err());
        let ok = parse_options(&argv(&["--run", "2", "--wait=570", "--json"])).unwrap();
        assert_eq!(ok.target, Some(Target::Run("2".into())));
        assert_eq!(ok.wait, Some(570));
        assert!(ok.json);
        assert_eq!(
            parse_options(&argv(&["--pr", "#7"])).unwrap().target,
            Some(Target::Pr(7))
        );
    }

    #[test]
    fn rerun_names_the_same_target_and_cap() {
        assert_eq!(
            rerun_command(&Target::Run("42".into()), 540),
            "greengate ci wait --run 42 --wait 540"
        );
    }

    #[test]
    fn github_run_fixtures() {
        let ok = r#"{"status":"completed","conclusion":"success","head_sha":"abc"}"#;
        assert_eq!(
            parse_run(ForgeKind::Github, ok).unwrap().outcome,
            Outcome::Pass
        );
        let bad = r#"{"status":"completed","conclusion":"failure","head_sha":"abc"}"#;
        assert_eq!(
            parse_run(ForgeKind::Github, bad).unwrap().outcome,
            Outcome::Red
        );
        let startup = r#"{"status":"completed","conclusion":"startup_failure"}"#;
        assert_eq!(
            parse_run(ForgeKind::Github, startup).unwrap().outcome,
            Outcome::Red
        );
        let stale = r#"{"status":"completed","conclusion":"stale"}"#;
        assert_eq!(
            parse_run(ForgeKind::Github, stale).unwrap().outcome,
            Outcome::Red
        );
        let running = r#"{"status":"in_progress","conclusion":null}"#;
        assert_eq!(
            parse_run(ForgeKind::Github, running).unwrap().outcome,
            Outcome::Pending
        );
        assert!(parse_run(ForgeKind::Github, "not json").is_err());
    }

    #[test]
    fn github_jobs_name_the_failures() {
        let jobs = r#"{"total_count":3,"jobs":[
            {"name":"lint","conclusion":"success"},
            {"name":"test (ubuntu)","conclusion":"failure"},
            {"name":"deploy","conclusion":"skipped"}]}"#;
        assert_eq!(failed_jobs(jobs).unwrap(), ["test (ubuntu)"]);
    }

    #[test]
    fn forgejo_run_fixtures() {
        let ok = r#"{"id":5,"status":"success","commit_sha":"abc"}"#;
        let run = parse_run(ForgeKind::Forgejo, ok).unwrap();
        assert_eq!(
            (run.outcome, run.head_sha.as_deref()),
            (Outcome::Pass, Some("abc"))
        );
        let bad = r#"{"id":5,"status":"failure","head_sha":"abc"}"#;
        assert_eq!(
            parse_run(ForgeKind::Forgejo, bad).unwrap().outcome,
            Outcome::Red
        );
        let running = r#"{"id":5,"status":"running"}"#;
        assert_eq!(
            parse_run(ForgeKind::Forgejo, running).unwrap().outcome,
            Outcome::Pending
        );
        let odd = r#"{"id":5,"status":"mystery"}"#;
        assert_eq!(
            parse_run(ForgeKind::Forgejo, odd).unwrap().outcome,
            Outcome::Blocked
        );
    }

    fn settled(context: &str, outcome: Outcome) -> Settled {
        Settled {
            context: context.to_string(),
            outcome,
        }
    }

    #[test]
    fn settling_checks_follows_ships_ranking() {
        assert_eq!(settle(&[settled("a", Outcome::Pass)]), Read::Pass);
        assert!(matches!(settle(&[]), Read::Pending(_)));
        assert!(matches!(
            settle(&[settled("a", Outcome::Pending), settled("b", Outcome::Pass)]),
            Read::Pending(_)
        ));
        assert!(matches!(
            settle(&[
                settled("a", Outcome::Blocked),
                settled("b", Outcome::Pending)
            ]),
            Read::Blocked(_)
        ));
        assert_eq!(
            settle(&[settled("a", Outcome::Red), settled("b", Outcome::Blocked)]),
            Read::Red(vec!["a".to_string()])
        );
    }

    #[test]
    fn an_http_404_or_422_is_an_unknown_target() {
        assert!(matches!(
            classify_error("gh: Not Found (HTTP 404)".into()),
            Read::NotFound(_)
        ));
        assert!(matches!(
            classify_error("curl: (22) The requested URL returned error: 404".into()),
            Read::NotFound(_)
        ));
        assert!(matches!(
            classify_error("gh: boom (HTTP 502)".into()),
            Read::Failed(_)
        ));
    }

    #[test]
    fn a_422_the_gateway_does_not_call_not_found_is_still_an_unknown_target() {
        let error = crate::ship_run::GatewayError::from_call("gh: No commit (HTTP 422)".into());
        assert!(matches!(
            classify_error(error.to_string()),
            Read::NotFound(_)
        ));
    }

    #[test]
    fn a_missing_pr_is_unknown_and_a_dns_failure_is_not() {
        for gone in [
            "GraphQL: Could not resolve to a PullRequest with the number of 9",
            "no pull requests found for branch x",
        ] {
            assert!(
                matches!(classify_error(gone.into()), Read::NotFound(_)),
                "{gone}"
            );
        }
        assert!(matches!(
            classify_error("curl: (6) Could not resolve host: x".into()),
            Read::Failed(_)
        ));
    }

    #[test]
    fn the_json_object_has_the_contract_fields() {
        let v = verdict(
            75,
            "pending",
            3,
            Duration::from_secs(540),
            "x \"y\"".into(),
            vec![],
        );
        let text = json_report(
            &Target::Run("9".into()),
            &v,
            540,
            "greengate ci wait --run 9 --wait 540",
        );
        for field in [
            "verb",
            "target",
            "state",
            "exit",
            "elapsed_s",
            "cap_s",
            "polls",
            "detail",
            "rerun",
        ] {
            assert!(text.contains(&format!("\"{field}\":")), "{field}");
        }
        assert!(json_read::parse(&text).is_some());
    }
}
