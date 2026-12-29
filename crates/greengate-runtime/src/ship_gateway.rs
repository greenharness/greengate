//! `ship`'s adapter to the outside: [`CliGateway`], the one place that spawns
//! `gh`, `curl` and `git` for the forge and fast-forwards the live checkout
//! (`live_ff.rs`), with what it reads them with: child processes, git config,
//! the client certificate, `~/.netrc`, the pull request of a branch, and the
//! parsers of the forge's answers. `ci wait` reads the forge through it too.
//!
//! The flow that drives it, and the [`Gateway`] trait it implements, are in
//! `ship_run.rs`.

use crate::bounded_child::{run, run_with_grace, ChildRead, Limits, Stdin};
use crate::forge::{self, CheckRecord, ForgeKind, Remote};
use crate::git;
use crate::json_read::{self, Value};
use crate::live_ff;
use crate::pushrefs::MERGE_TURN_PREFIX;
use crate::ship::{self, Report};
use crate::ship_run::{
    call_deadline, deadline_of, http_status, one_line, rerun_line, restore_default_signals, say,
    BaseCheck, Gateway, GatewayError, MergeReply, MergeState, PrState, PrView, RECEIVED_SIGNAL,
    SIGNAL_SLICE,
};
use crate::ship_turn::{Left, Turn, CALL_CUT_OFF, KILL_GRACE};
use std::cell::{Cell, OnceCell};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// The Forgejo merge request is cut off after this many units: 5 past curl's
/// own `--max-time`, so curl reports its timeout before it is killed.
const FORGEJO_MERGE_DEADLINE_UNITS: u64 = forge::FORGEJO_MERGE_MAX_TIME_SECONDS + 5;
const MAX_STREAM_BYTES: usize = 4 << 20;
/// Where the merge-when-green skill installs its script, under `HOME`.
const MERGE_TURN_SCRIPT: &str = ".claude/skills/merge-when-green/merge_turn.py";
/// The git config naming another script, or `off`.
const MERGE_TURN_KEY: &str = "greengate.ship.merge-turn";
/// No call about the line runs past this point of the verb.
const SCRIPT_END: Duration = Duration::from_secs(590);
/// With less than this left a call about the line is not made.
const SCRIPT_FLOOR: Duration = Duration::from_secs(5);
const NO_TIME_LEFT: &str = "too little of the 600 s tool limit is left";
/// Shortens [`CALL_CUT_OFF`], in milliseconds of wall clock, so a test can cut
/// a call off. Only a build with debug assertions reads it.
#[cfg(debug_assertions)]
const CUT_OFF_ENV: &str = "GREENGATE_SHIP_TURN_CUT_OFF_MS";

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

enum Exec {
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

fn exec(program: &str, args: &[String], stdin: Stdin<'_>, dir: Option<&Path>) -> Exec {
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
    /// The merge line's script, looked for once; `None` when there is none.
    turn_script: OnceCell<Option<PathBuf>>,
    /// Whether the first ask for the turn was announced.
    turn_announced: Cell<bool>,
}

impl CliGateway {
    /// The gateway of `greengate ship` for pull request `pr`. `started` is the
    /// verb's first line, and `rerun_wait` the `--wait` as typed.
    pub(crate) fn new(
        remote: Remote,
        pr: u64,
        netrc: String,
        merge_enabled: bool,
        client_cert: Option<(String, Option<String>)>,
        started: Instant,
        rerun_wait: Option<u64>,
    ) -> Self {
        CliGateway {
            remote,
            pr,
            netrc,
            merge_enabled,
            client_cert,
            started,
            rerun_wait,
            turn_script: OnceCell::new(),
            turn_announced: Cell::new(false),
        }
    }

    /// A gateway for reading only (`ci wait`): no merge is ever asked of it.
    pub(crate) fn for_reading(
        remote: Remote,
        pr: u64,
        netrc: String,
        client_cert: Option<(String, Option<String>)>,
    ) -> Self {
        CliGateway::new(remote, pr, netrc, false, client_cert, Instant::now(), None)
    }

    pub(crate) fn netrc(&self) -> &str {
        &self.netrc
    }

    /// One read through `gh`, or through `curl` with the client certificate.
    pub(crate) fn read_forge(
        &self,
        program: &str,
        argv: Vec<String>,
    ) -> Result<String, GatewayError> {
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

    fn read_ok(&self, program: &str, argv: &[String]) -> Result<String, GatewayError> {
        self.read_ok_within(program, argv, call_deadline())
    }

    fn read_ok_within(
        &self,
        program: &str,
        argv: &[String],
        deadline: Duration,
    ) -> Result<String, GatewayError> {
        let hinted = |error: String| {
            GatewayError::from_call(with_cert_hint(
                error,
                over_curl(self.remote.kind),
                self.client_cert.is_some(),
            ))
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

fn parse_view(kind: ForgeKind, text: &str) -> Result<PrView, GatewayError> {
    let document = json_read::parse(text)
        .ok_or_else(|| GatewayError::Response("pull request response is not JSON".to_string()))?;
    let missing = |field: &str| {
        GatewayError::Response(format!("pull request response has no usable `{field}`"))
    };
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
            let base_ref = document
                .get("baseRefName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Ok(PrView {
                state,
                head_sha,
                base_ref,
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
            let base_ref = document
                .get("base")
                .and_then(|base| base.get("ref"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Ok(PrView {
                state,
                head_sha,
                base_ref,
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
    fn forgejo_checks(&self, head_sha: &str) -> Result<Vec<Report>, GatewayError> {
        let mut records: Vec<CheckRecord> = Vec::new();
        // One call's time for the whole read, so paging never outlasts the
        // 25 s the verb's deadline arithmetic allows a checks read.
        let started = Instant::now();
        for page in 1..=FORGEJO_STATUS_MAX_PAGES {
            let remaining = call_deadline().saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(GatewayError::from_call(format!(
                    "Forgejo statuses of {head_sha} took too long to read"
                )));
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
            let got = forge::parse_forgejo_status(&text)
                .map_err(|e| GatewayError::Response(e.to_string()))?;
            let fresh: Vec<CheckRecord> =
                got.into_iter().filter(|r| !records.contains(r)).collect();
            if fresh.is_empty() {
                return Ok(forgejo_reports(&records));
            }
            records.extend(fresh);
        }
        Err(GatewayError::Response(format!(
            "Forgejo statuses of {head_sha} run past {FORGEJO_STATUS_MAX_PAGES} pages"
        )))
    }
}

/// What the remote says about the line of a base.
enum RefSeen {
    Present,
    Absent,
    Unread(String),
}

/// How one call of the script ended.
struct ScriptRun {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl ScriptRun {
    /// Why the call gave no answer. The script's own `next:` line is left out:
    /// it tells the reader to delete the ref.
    fn why(&self) -> String {
        let said: Vec<&str> = self
            .stderr
            .lines()
            .filter(|line| !line.trim_start().starts_with("next:"))
            .collect();
        let said = said.join("\n");
        // It says on stdout that the ref kept moving.
        let detail = one_line(if said.is_empty() { &self.stdout } else { &said });
        match self.code {
            Some(code) if detail.is_empty() => format!("merge_turn.py exited {code}"),
            None if detail.is_empty() => "merge_turn.py was killed".to_string(),
            Some(_) | None => detail,
        }
    }
}

#[cfg(debug_assertions)]
fn cut_off() -> Duration {
    std::env::var(CUT_OFF_ENV)
        .ok()
        .and_then(|text| text.parse().ok())
        .map_or(CALL_CUT_OFF, Duration::from_millis)
}

#[cfg(not(debug_assertions))]
fn cut_off() -> Duration {
    CALL_CUT_OFF
}

/// The script `ship` takes its turn with: the configured path, else the
/// installed skill's; `None` when it is `off` or there is no file.
fn find_turn_script() -> Option<PathBuf> {
    let args = ["config", "--type=path", "--get", MERGE_TURN_KEY].map(String::from);
    let setting = match exec("git", &args, Stdin::Null, None) {
        Exec::Done {
            success: true,
            stdout,
            ..
        } => Some(stdout),
        // git's answer for a key that is not set.
        Exec::Done { code: Some(1), .. } => None,
        Exec::Done { stderr: why, .. } | Exec::Lost(why) => {
            say(&format!(
                "cannot read {MERGE_TURN_KEY}: {}; going on without the merge line",
                one_line(&why)
            ));
            return None;
        }
    };
    match setting {
        Some(setting) if setting == "off" => None,
        Some(setting) => {
            let path = PathBuf::from(setting);
            if path.is_file() {
                Some(path)
            } else {
                say(&format!(
                    "{MERGE_TURN_KEY} names no file: {} (set the script's path, or `off`); going on without the merge line",
                    path.display()
                ));
                None
            }
        }
        None => std::env::var_os("HOME")
            .map(|home| Path::new(&home).join(MERGE_TURN_SCRIPT))
            .filter(|path| path.is_file()),
    }
}

/// Whether `origin` has the line of `base`, asked with the base check's git
/// settings, within `deadline`. Its content is not read.
fn line_ref(base: &str, deadline: Duration) -> RefSeen {
    let name = format!("{MERGE_TURN_PREFIX}{base}");
    let (options, env) = git::remote_env(git::configured_ssh());
    let mut command = Command::new("git");
    command
        .args(options)
        .args(["ls-remote", "origin", &name])
        .envs(env);
    let limits = Limits {
        deadline,
        max_stream_bytes: MAX_STREAM_BYTES,
    };
    match run(&mut command, Stdin::Null, limits) {
        Ok(ChildRead::Exited { status, captured }) if status.success() => {
            let listed = String::from_utf8_lossy(&captured.stdout);
            let found = listed
                .lines()
                .any(|line| line.split('\t').nth(1) == Some(name.as_str()));
            if found {
                RefSeen::Present
            } else {
                RefSeen::Absent
            }
        }
        Ok(ChildRead::Exited { status, captured }) => {
            let stderr = one_line(&String::from_utf8_lossy(&captured.stderr));
            RefSeen::Unread(format!("git ls-remote failed ({status}): {stderr}"))
        }
        Ok(ChildRead::TimedOut(_)) => {
            RefSeen::Unread("git ls-remote did not finish in time".to_string())
        }
        Ok(ChildRead::Overflowed(_)) => {
            RefSeen::Unread("git ls-remote printed too much".to_string())
        }
        Err(e) => RefSeen::Unread(format!("git did not run: {e}")),
    }
}

impl CliGateway {
    fn turn_script(&self) -> Option<&Path> {
        self.turn_script.get_or_init(find_turn_script).as_deref()
    }

    /// What is left for a call about the line; `None` when it is too little.
    fn turn_time_left(&self) -> Option<Duration> {
        let left = SCRIPT_END.saturating_sub(self.elapsed());
        (left >= SCRIPT_FLOOR).then_some(left)
    }

    fn line_seen(&self, base: &str) -> RefSeen {
        match self.turn_time_left() {
            Some(left) => line_ref(base, call_deadline().min(left)),
            None => RefSeen::Unread(NO_TIME_LEFT.to_string()),
        }
    }

    /// `python3 <script> <verb>` for this pull request, under the cut-off.
    fn run_turn_script(
        &self,
        script: &Path,
        verb: &str,
        base: &str,
        extra: &[&str],
    ) -> Result<ScriptRun, String> {
        let left = self.turn_time_left().ok_or(NO_TIME_LEFT)?;
        let deadline = cut_off().min(left);
        let mut command = Command::new("python3");
        command
            .arg(script)
            .args([verb, "--repo", ".", "--base", base, "--pr"])
            .arg(self.pr.to_string())
            .args(extra);
        let limits = Limits {
            deadline,
            max_stream_bytes: MAX_STREAM_BYTES,
        };
        match run_with_grace(&mut command, Stdin::Null, limits, KILL_GRACE) {
            Ok(ChildRead::Exited { status, captured }) => Ok(ScriptRun {
                code: status.code(),
                stdout: String::from_utf8_lossy(&captured.stdout).trim().to_string(),
                stderr: String::from_utf8_lossy(&captured.stderr).trim().to_string(),
            }),
            Ok(ChildRead::TimedOut(_)) => Err(format!(
                "merge_turn.py did not finish in {}s",
                deadline.as_secs()
            )),
            Ok(ChildRead::Overflowed(_)) => Err("merge_turn.py printed too much".to_string()),
            Err(e) => Err(format!("python3 did not run: {e}")),
        }
    }
}

impl Gateway for CliGateway {
    fn take_turn(&self, base: &str) -> Turn {
        let Some(script) = self.turn_script() else {
            return Turn::NoLine;
        };
        match self.line_seen(base) {
            RefSeen::Present => {}
            RefSeen::Absent => return Turn::NoLine,
            RefSeen::Unread(why) => return Turn::Unusable(why),
        }
        if !self.turn_announced.replace(true) {
            say(&format!(
                "asking for the merge turn on {base}; a signal waits for it, up to {}s",
                (CALL_CUT_OFF + KILL_GRACE).as_secs()
            ));
        }
        match self.run_turn_script(script, "take", base, &["--wait", "0"]) {
            Ok(done) => match done.code {
                Some(0) => Turn::Held(done.stdout),
                // `ship` asks again by itself.
                Some(75) => Turn::Waiting(
                    done.stdout
                        .strip_suffix("; run the command again")
                        .unwrap_or(&done.stdout)
                        .to_string(),
                ),
                Some(10) => Turn::Foreign(done.stdout),
                Some(_) | None => Turn::Unusable(done.why()),
            },
            Err(why) => Turn::Unusable(why),
        }
    }

    fn line_exists(&self, base: &str) -> bool {
        // A remote that gives no answer may still hold a place: try to leave.
        self.turn_script().is_some() && !matches!(self.line_seen(base), RefSeen::Absent)
    }

    fn leave_turn(&self, base: &str) -> Left {
        let Some(script) = self.turn_script() else {
            return Left::Failed("there is no merge_turn.py".to_string());
        };
        match self.run_turn_script(script, "leave", base, &[]) {
            Ok(done) => match done.code {
                Some(0) => Left::Done,
                Some(10) => Left::NotOurs(done.stdout),
                Some(_) | None => Left::Failed(done.why()),
            },
            Err(why) => Left::Failed(why),
        }
    }

    fn let_next_signal_kill(&self) {
        restore_default_signals();
    }

    fn head_checked_out(&self, head: &str) -> bool {
        git_output(&["rev-parse", "HEAD"]).as_deref() == Some(head)
    }

    fn view(&self) -> Result<PrView, GatewayError> {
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

    fn checks(&self, head_sha: &str) -> Result<Vec<Report>, GatewayError> {
        match self.remote.kind {
            ForgeKind::Github => {
                let argv = forge::gh_checks_argv(&self.remote.repo, head_sha);
                let text = self.read_ok("gh", &argv)?;
                forge::parse_gh_checks(&text)
                    .map(|records| github_reports(&records))
                    .map_err(|e| GatewayError::Response(e.to_string()))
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

    fn base_check(&self, base: &str, head: &str) -> BaseCheck {
        base_check_in(Path::new("."), base, head, self.pr)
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
        received_signal()
    }

    fn jitter(&self) -> f64 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        f64::from(nanos % 1000) / 1000.0
    }

    /// Fast-forward the live checkout; the text for the `live:` clause, and the
    /// full note for stderr when it was left alone.
    fn fast_forward(&self) -> String {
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
}

/// Whether `head` contains the tip of `base` on the `origin` of the repository
/// at `dir`: the base is fetched (once more on failure, as sibling runs in one
/// clone contend for that ref's lock), the head of pull request `pr` too when
/// it is not here yet, then git is asked about ancestry. All the calls share
/// one [`call_deadline`].
fn base_check_in(dir: &Path, base: &str, head: &str, pr: u64) -> BaseCheck {
    if base.is_empty() {
        return BaseCheck::Unread("the pull request names no base branch".to_string());
    }
    let started = Instant::now();
    let ssh = git::configured_ssh();
    // `Ok` is git's exit code and stderr; `Err` says why there is none.
    let ask = |args: &[&str]| -> Result<(Option<i32>, String), String> {
        let (options, env) = git::remote_env(ssh);
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(dir)
            .args(options)
            .args(args)
            .envs(env);
        let limits = Limits {
            deadline: call_deadline().saturating_sub(started.elapsed()),
            max_stream_bytes: MAX_STREAM_BYTES,
        };
        match run(&mut command, Stdin::Null, limits) {
            Ok(ChildRead::Exited { status, captured }) => {
                let stderr = one_line(&String::from_utf8_lossy(&captured.stderr));
                // With nothing on stderr (git killed by a signal), the status says why.
                let detail = if stderr.is_empty() {
                    status.to_string()
                } else {
                    stderr
                };
                Ok((status.code(), detail))
            }
            Ok(ChildRead::TimedOut(_)) => Err("did not finish in time".to_string()),
            Ok(ChildRead::Overflowed(_)) => Err("printed too much".to_string()),
            Err(e) => Err(format!("did not run: {e}")),
        }
    };
    let must = |args: &[&str]| -> Result<(), String> {
        let step = format!("git {}", args.join(" "));
        match ask(args) {
            Ok((Some(0), _)) => Ok(()),
            Ok((_, stderr)) => Err(format!("{step} failed: {stderr}")),
            Err(why) => Err(format!("{step} {why}")),
        }
    };
    let remote_base = format!("refs/remotes/origin/{base}");
    let refspec = format!("+refs/heads/{base}:{remote_base}");
    let fetch_base = ["fetch", "-q", "origin", &refspec];
    if let Err(first) = must(&fetch_base) {
        if let Err(again) = must(&fetch_base) {
            return BaseCheck::Unread(format!("{again} (first try: {first})"));
        }
    }
    let commit = format!("{head}^{{commit}}");
    if must(&["cat-file", "-e", &commit]).is_err() {
        let pull_head = format!("refs/pull/{pr}/head");
        if let Err(step) = must(&["fetch", "-q", "origin", &pull_head]) {
            return BaseCheck::Unread(step);
        }
    }
    match ask(&["merge-base", "--is-ancestor", &remote_base, head]) {
        Ok((Some(0), _)) => BaseCheck::Contains,
        Ok((Some(1), _)) => BaseCheck::Behind,
        Ok((_, stderr)) => BaseCheck::Unread(format!("git merge-base failed: {stderr}")),
        Err(why) => BaseCheck::Unread(format!("git merge-base {why}")),
    }
}

/// Say what became of a merge request that did not succeed. Only an HTTP 4xx
/// answer is a rejection: curl's exit 22 (a 5xx reads as unknown) or a 4xx
/// in `gh`'s stderr. Anything else (a timeout, a lost connection, a 5xx, a
/// signal) leaves the outcome unknown until the pull request is read again.
pub(crate) fn classify_merge_failure(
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

/// Pages of open pull requests read before the list is taken as unreadable.
const FORGEJO_PULL_MAX_PAGES: usize = 40;

/// Why the pull request of the current branch could not be named.
pub(crate) enum Resolve {
    /// The forge answered: this branch has no pull request. An unknown target.
    NoPullRequest(String),
    /// The question could not be asked or its answer not read.
    Failed(String),
    /// This signal arrived while the list was being read.
    Interrupted(i32),
}

pub(crate) fn resolve_pr(
    remote: &Remote,
    netrc: &str,
    cert_argv: &[String],
) -> Result<u64, Resolve> {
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
        ForgeKind::Forgejo => forgejo_pr_of_branch(remote, &branch, netrc, cert_argv),
    }
}

/// The signal the verb was sent, when one arrived.
fn received_signal() -> Option<i32> {
    match RECEIVED_SIGNAL.load(Ordering::SeqCst) {
        0 => None,
        signal_number => Some(signal_number),
    }
}

/// `head.ref` of a listed pull request, when it is a string.
fn head_ref(candidate: &Value) -> Option<&str> {
    candidate.get("head")?.get("ref")?.as_str()
}

/// The open pull request of `branch`, asked page by page while `Link` names a
/// next one. Absence is answered only once the list was read to its end.
fn forgejo_pr_of_branch(
    remote: &Remote,
    branch: &str,
    netrc: &str,
    cert_argv: &[String],
) -> Result<u64, Resolve> {
    // holds-until: a pull request closing between two pages can hide the branch
    // (exit 3; run ship again); ends if that must not happen, by reading the
    // list again before answering absence.
    // One call's time for the whole list.
    let started = Instant::now();
    for page in 1..=FORGEJO_PULL_MAX_PAGES {
        let unread = |cause: String| {
            Resolve::Failed(format!(
                "cannot list pull requests on the forge (page {page}): {cause}"
            ))
        };
        if let Some(signal_number) = received_signal() {
            return Err(Resolve::Interrupted(signal_number));
        }
        let remaining = call_deadline().saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(unread("the list did not finish in time".to_string()));
        }
        let mut argv = forge::forgejo_pr_list_argv(&remote.host, &remote.repo, page, netrc);
        argv.extend(cert_argv.iter().cloned());
        let answer = exec_within("curl", &argv, Stdin::Null, None, remaining);
        if let Some(signal_number) = received_signal() {
            return Err(Resolve::Interrupted(signal_number));
        }
        let response = match answer {
            Exec::Done {
                success: true,
                stdout,
                ..
            } => stdout,
            Exec::Done { stderr, .. } if !stderr.is_empty() => {
                return Err(unread(one_line(&stderr)));
            }
            Exec::Done {
                code: Some(code), ..
            } => return Err(unread(format!("curl exited {code}"))),
            Exec::Done { code: None, .. } => {
                return Err(unread("curl was ended by a signal".to_string()));
            }
            Exec::Lost(why) => return Err(unread(why)),
        };
        let listed = forge::parse_list_response(&response).map_err(|e| unread(e.to_string()))?;
        let pulls = match json_read::parse(listed.body) {
            Some(Value::Arr(pulls)) => pulls,
            Some(Value::Null | Value::Bool(_) | Value::Num(_) | Value::Str(_) | Value::Obj(_))
            | None => return Err(unread("the response is not a JSON array".to_string())),
        };
        if let Some(candidate) = pulls
            .iter()
            .find(|candidate| head_ref(candidate) == Some(branch))
        {
            return json_number(candidate.get("number")).ok_or_else(|| {
                unread(format!("the pull request of branch {branch} has no number"))
            });
        }
        if pulls.iter().any(|candidate| head_ref(candidate).is_none()) {
            return Err(unread("an entry has no readable `head.ref`".to_string()));
        }
        if !listed.has_next {
            return Err(Resolve::NoPullRequest(format!(
                "no open pull request found for branch {branch}"
            )));
        }
    }
    Err(Resolve::Failed(format!(
        "no pull request of branch {branch} in {FORGEJO_PULL_MAX_PAGES} pages of open ones, and the list goes on"
    )))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ship::Outcome;

    fn record(name: &str, status: &str, conclusion: Option<&str>, at: u64) -> CheckRecord {
        CheckRecord {
            context: name.into(),
            status: status.into(),
            conclusion: conclusion.map(str::to_string),
            at: Some(at),
        }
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
    fn each_forge_view_names_its_base_and_a_view_without_one_still_parses() {
        let base_of = |kind, text| parse_view(kind, text).unwrap().base_ref;
        assert_eq!(
            base_of(
                ForgeKind::Github,
                r#"{"state":"OPEN","headRefOid":"abc","baseRefName":"main"}"#
            ),
            "main"
        );
        assert_eq!(
            base_of(
                ForgeKind::Forgejo,
                r#"{"state":"open","head":{"sha":"abc"},"base":{"ref":"release/1"}}"#
            ),
            "release/1"
        );
        assert_eq!(
            base_of(ForgeKind::Github, r#"{"state":"OPEN","headRefOid":"abc"}"#),
            ""
        );
        assert_eq!(
            base_of(
                ForgeKind::Forgejo,
                r#"{"state":"open","head":{"sha":"abc"}}"#
            ),
            ""
        );
    }

    /// git in `dir` with no inherited `GIT_*` and no user config; its stdout.
    fn git_in(dir: &Path, args: &[&str]) -> String {
        let mut command = Command::new("git");
        command.arg("-C").arg(dir).args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ]);
        command.args(args);
        crate::hooks::common::strip_git_env(&mut command);
        command.env("GIT_CONFIG_GLOBAL", "/dev/null");
        let out = command.output().expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A bare origin whose `main` has one commit, a clone of it, and a second
    /// clone that moves the origin. Removed on drop.
    struct Origin {
        root: std::path::PathBuf,
    }

    impl Origin {
        fn new(tag: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("greengate-base-check-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root); // a leftover of an earlier run, if any
            std::fs::create_dir_all(&root).expect("mkdir");
            let origin = Origin { root };
            git_in(
                &origin.root,
                &["init", "-q", "--bare", "-b", "main", "bare"],
            );
            git_in(&origin.root, &["clone", "-q", "bare", "other"]);
            git_in(
                &origin.other(),
                &["symbolic-ref", "HEAD", "refs/heads/main"],
            );
            origin.commit("base");
            git_in(&origin.other(), &["push", "-q", "origin", "main"]);
            git_in(&origin.root, &["clone", "-q", "bare", "clone"]);
            origin
        }

        fn clone_dir(&self) -> std::path::PathBuf {
            self.root.join("clone")
        }

        fn other(&self) -> std::path::PathBuf {
            self.root.join("other")
        }

        /// An empty commit in the second clone; its sha.
        fn commit(&self, message: &str) -> String {
            git_in(
                &self.other(),
                &["commit", "-q", "--allow-empty", "-m", message],
            );
            git_in(&self.other(), &["rev-parse", "HEAD"])
        }
    }

    impl Drop for Origin {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root); // best-effort: a scratch path
        }
    }

    #[test]
    fn a_head_containing_its_base_is_contains_and_an_advanced_base_is_behind() {
        // `configured_ssh` asks git in the process cwd: see `crate::TEST_CWD`.
        let _cwd = crate::lock_cwd();
        let origin = Origin::new("advance");
        let clone = origin.clone_dir();
        let head = git_in(&clone, &["rev-parse", "HEAD"]);
        assert_eq!(base_check_in(&clone, "main", &head, 1), BaseCheck::Contains);
        origin.commit("sibling");
        git_in(&origin.other(), &["push", "-q", "origin", "main"]);
        assert_eq!(base_check_in(&clone, "main", &head, 1), BaseCheck::Behind);
    }

    #[test]
    fn a_head_only_under_the_pull_ref_is_fetched_and_judged() {
        let _cwd = crate::lock_cwd();
        let origin = Origin::new("pull-ref");
        let clone = origin.clone_dir();
        let head = origin.commit("the pull request");
        git_in(
            &origin.other(),
            &["push", "-q", "origin", "HEAD:refs/pull/1/head"],
        );
        assert_eq!(base_check_in(&clone, "main", &head, 1), BaseCheck::Contains);
    }

    #[test]
    fn an_unreachable_origin_or_an_unnamed_base_is_unread() {
        let _cwd = crate::lock_cwd();
        let origin = Origin::new("unreachable");
        let clone = origin.clone_dir();
        let head = git_in(&clone, &["rev-parse", "HEAD"]);
        assert!(matches!(
            base_check_in(&clone, "", &head, 1),
            BaseCheck::Unread(_)
        ));
        let gone = origin.root.join("gone").display().to_string();
        git_in(&clone, &["remote", "set-url", "origin", &gone]);
        let answer = base_check_in(&clone, "main", &head, 1);
        assert!(
            matches!(&answer, BaseCheck::Unread(step) if step.starts_with("git fetch -q origin +refs/heads/main:")),
            "{answer:?}"
        );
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
