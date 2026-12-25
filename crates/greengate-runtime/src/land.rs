//! `amont land` — push the current branch, then prove the remote ref moved.
//!
//! A push that exits 0 says the remote ACCEPTED something. It does not say the
//! branch now points where you pushed it: a forge that loses an accepted ref
//! update, a replica that has not caught up, and a `| tail` that threw the
//! exit status away all end the same way, a green terminal and a stale
//! branch. The proof is one question asked of the remote afterwards, and this
//! verb asks it every time, so nobody has to remember to.
//!
//! Before every push attempt it runs a pre-stage (ADR-0018): the heavy gates
//! the push owes run in a child `amont rehearse --wait`, told the push's real
//! ref line, with no connection open; the push's own hook then finds them
//! stamped and runs only the unscoped checks. The stamps, the attestation and
//! those checks stay in the pre-push hook; `land` neither re-implements nor
//! skips them.
//!
//! Exit codes (`2` stays the binary-wide usage error):
//!
//! | code | status         | meaning                                              |
//! |------|----------------|------------------------------------------------------|
//! | 0    | `landed`       | the remote ref equals the pushed sha                 |
//! | 1    | `refused`      | a gate, a hook, the server, or a precondition said no |
//! | 2    | `usage`        | wrong invocation                                     |
//! | 3    | `unreachable`  | the remote could not be reached, or the push was    |
//! |      | / `unverified` | accepted but could not be checked                    |
//! | 4    | `not-observed` | accepted, but the expected tip was not observed      |
//! | 5    | `answer-needed`| a push gate asks which tests cover the change        |
//! |      |                | (`test-selected`); nothing was pushed                |
//! | 128+n| `interrupted`  | killed by signal n                                   |
//! | 0    | `detached`     | `--detach`: a worker was started; the receipt says  |
//! |      |                | how it ended (`--wait` reads it)                     |
//!
//! `--wait <receipt>` exits with the code of the status the receipt ended in,
//! and with 1 (a refusal; its `worker <pid> died` lines tell it apart) when
//! the worker died without finalizing it.
//!
//! `4` is deliberately worded as "not observed". Equality proves the tip was
//! seen; inequality does not prove an update was lost, because another writer
//! may have advanced or replaced the ref in between. The observed sha is
//! reported so the person can tell which.

use crate::names::BIN;
use std::ffi::OsString;
use std::io::{IsTerminal, Read, Write};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::attest::{classify_push_stderr, PushFailure};
use crate::git::{self, Probe};
use crate::hooks::pull_rebase::PUSH_AGAIN;
use crate::json;
use crate::rehearsal::signal_of;

/// The line the hook of land's own push prints, first, when the pushed
/// range's remote side is not the one land's pre-stage ran against: the
/// remote moved under land (ADR-0018). Matched in the push's output, never
/// the prose after it.
pub const LAND_REMOTE_MOVED: &str = "greengate-land: remote-moved";
/// The line that hook prints, first, when the range is the pre-stage's but a
/// gate it owes carries no evidence: a defect, named with the gates.
pub const LAND_EVIDENCE_MISSING: &str = "greengate-land: evidence-missing";

/// Re-reads of the remote after a mismatch, and the pause between them.
/// Spent only when the first read disagrees: at most 6 s.
const REREADS: u32 = 3;
const REREAD_PAUSE: Duration = Duration::from_secs(2);

/// A landing receipt older than this is deleted by the next land.
const RECEIPT_KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Whether a non-fast-forward may replace the remote ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A plain push: the server refuses anything but a fast-forward.
    Plain,
    /// `--force`: replace the ref, but only if it still holds the tip that
    /// was read (`--force-with-lease` on that exact sha).
    Force,
}

/// How the run ended. One value per exit code family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Landed,
    Refused,
    Usage,
    Unreachable,
    Unverified,
    NotObserved,
    /// The pre-stage's `test-selected` asked back: the push owes an answer
    /// in [`crate::test_select::ANSWER`], and nothing was pushed.
    AnswerNeeded,
    /// Killed by this signal number.
    Interrupted(i32),
}

impl Status {
    pub fn code(self) -> i32 {
        match self {
            Status::Landed => 0,
            Status::Refused => 1,
            Status::Usage => 2,
            Status::Unreachable | Status::Unverified => 3,
            Status::NotObserved => 4,
            Status::AnswerNeeded => 5,
            Status::Interrupted(sig) => 128 + sig,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Landed => "landed",
            Status::Refused => "refused",
            Status::Usage => "usage",
            Status::Unreachable => "unreachable",
            Status::Unverified => "unverified",
            Status::NotObserved => "not-observed",
            Status::AnswerNeeded => "answer-needed",
            Status::Interrupted(_) => "interrupted",
        }
    }
}

/// Everything the output is made of. Filled in as the run learns things, so
/// a run that stops early still prints what it knew.
#[derive(Debug, Clone)]
pub struct Report {
    pub branch: String,
    pub remote: String,
    pub push_url: String,
    pub pushed: String,
    /// `refs/heads/<rb>`, the ref the push writes; empty until known.
    pub dst: String,
    pub remote_before: String,
    pub remote_after: String,
    pub retried: bool,
    pub status: Status,
    /// Commands the person can run next, printed whole, one per line.
    pub next: Vec<String>,
    /// The push gates the pushed range owes (ADR-0018), and what the
    /// pre-stage did about them.
    pub gates_owed: Vec<String>,
    pub prestage: PrestageState,
    /// The owed gates that did not pass, and why, sorted by name (f34):
    /// read back from the records the pre-stage left. Empty when the
    /// pre-stage was interrupted, asked back, or refused before any gate ran.
    pub(crate) gates_unpassed: Vec<crate::land_outcomes::Unpassed>,
    /// Why a refusal is the one it is, when it has a stable name
    /// (`behind-base`).
    pub(crate) reason: Option<&'static str>,
    /// What the base check learned (ADR-0031); `None` before it ran.
    pub(crate) base: Option<crate::land_base::BaseFacts>,
}

/// `"unpassed":[{"gate":…,"outcome":…}]`, always emitted.
fn unpassed_field(unpassed: &[crate::land_outcomes::Unpassed]) -> String {
    let items: Vec<String> = unpassed
        .iter()
        .map(|entry| {
            json::object(&[
                json::string_field("gate", &entry.gate),
                json::string_field("outcome", entry.outcome.as_str()),
            ])
        })
        .collect();
    format!("\"unpassed\":{}", json::array(&items))
}

/// What land's pre-stage did (ADR-0018), as `--json` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrestageState {
    /// It did not get that far.
    NotRun,
    /// Every owed gate already had its evidence: nothing ran.
    Stamped,
    /// It ran the owed gates, and they passed.
    Ran,
    /// A gate failed: nothing was pushed.
    Failed,
    /// It could not run, or was not allowed to: nothing was pushed.
    Refused,
    /// A signal stopped it: nothing was pushed.
    Interrupted,
}

impl PrestageState {
    pub fn as_str(self) -> &'static str {
        match self {
            PrestageState::NotRun => "",
            PrestageState::Stamped => "stamped",
            PrestageState::Ran => "ran",
            PrestageState::Failed => "failed",
            PrestageState::Refused => "refused",
            PrestageState::Interrupted => "interrupted",
        }
    }
}

impl Report {
    pub(crate) fn new(status: Status) -> Self {
        Report {
            branch: String::new(),
            remote: String::new(),
            push_url: String::new(),
            pushed: String::new(),
            dst: String::new(),
            remote_before: String::new(),
            remote_after: String::new(),
            retried: false,
            status,
            next: Vec::new(),
            gates_owed: Vec::new(),
            prestage: PrestageState::NotRun,
            gates_unpassed: Vec::new(),
            reason: None,
            base: None,
        }
    }

    pub(crate) fn json(&self) -> String {
        let mut fields = vec![
            json::string_field("branch", &self.branch),
            json::string_field("remote", &self.remote),
            json::string_field("push_url", &self.push_url),
            json::string_field("pushed", &self.pushed),
            json::string_field("ref", &self.dst),
            json::string_field("remote_before", &self.remote_before),
            json::string_field("remote_after", &self.remote_after),
            json::bool_field("retried", self.retried),
            json::string_field("status", self.status.as_str()),
            format!(
                "\"gates\":{}",
                json::object(&[
                    json::string_array_field("owed", &self.gates_owed),
                    json::string_field("prestage", self.prestage.as_str()),
                    unpassed_field(&self.gates_unpassed),
                ])
            ),
        ];
        fields.extend(self.base_fields());
        if self.reason.is_some() {
            fields.push(json::string_field("dst", &self.dst));
            fields.push(json::string_array_field("next", &self.next));
        }
        json::object(&fields)
    }

    /// `reason` and the base check's facts, for the documents that carry them.
    pub(crate) fn base_fields(&self) -> Vec<String> {
        let mut fields = Vec::new();
        if let Some(reason) = self.reason {
            fields.push(json::string_field("reason", reason));
        }
        if let Some(base) = &self.base {
            fields.extend(base.json_fields());
        }
        fields
    }
}

/// The widest the closing verdict line may be.
const VERDICT_WIDTH: usize = 80;

/// `…` in the middle of `s` so it fits `max` columns. Counts chars, which is
/// right for branch names (ASCII in practice, and a wide glyph only makes the
/// line shorter than the budget, never longer).
pub fn truncate_middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    if max <= 1 {
        return "…".chars().take(max).collect();
    }
    let keep = max - 1;
    let head = keep.div_ceil(2);
    let tail = keep - head;
    let front: String = s.chars().take(head).collect();
    let back: String = s.chars().skip(n - tail).collect();
    format!("{front}…{back}")
}

pub(crate) fn short(sha: &str) -> String {
    if sha.is_empty() {
        "-------".to_string()
    } else {
        sha.chars().take(7).collect()
    }
}

/// The last line printed: plain text, no colour, no glyphs, at most 80
/// columns whatever the branch is called. Outcome word, the two shas, then
/// the branch in whatever room is left.
pub fn verdict(status: Status, before: &str, after: &str, branch: &str) -> String {
    verdict_word(status.as_str(), before, after, branch)
}

pub(crate) fn verdict_word(word: &str, before: &str, after: &str, branch: &str) -> String {
    let head = format!("{word} {}..{}", short(before), short(after));
    let room = VERDICT_WIDTH.saturating_sub(head.chars().count() + 1);
    if branch.is_empty() || room == 0 {
        return head;
    }
    format!("{head} {}", truncate_middle(branch, room))
}

/// The tip `ls-remote <url> <ref>` printed; empty when it printed nothing
/// (the ref does not exist).
pub fn parse_tip(ls_remote: &str) -> String {
    ls_remote
        .lines()
        .find_map(|l| l.split_whitespace().next())
        .unwrap_or("")
        .to_string()
}

/// What a read of the remote ref came to.
enum Seen {
    Tip(String),
    Unreachable,
}

fn read_tip(url: &str, rb: &str, budget: u64) -> Seen {
    read_ref(url, &format!("refs/heads/{rb}"), budget)
}

/// Where `refname` stands on `url`: empty when absent.
fn read_ref(url: &str, refname: &str, budget: u64) -> Seen {
    match git::probe_remote_stdout(&["ls-remote", url, refname], budget) {
        (Probe::Exit(0), out) => Seen::Tip(parse_tip(&out)),
        _ => Seen::Unreachable,
    }
}

/// What the command line of `land` said.
#[derive(Default)]
pub(crate) struct Options {
    pub(crate) force: bool,
    pub(crate) json: bool,
    pub(crate) dry_run: bool,
    pub(crate) detach: bool,
    pub(crate) worker: bool,
    pub(crate) tag: Option<String>,
    pub(crate) receipt: Option<String>,
    pub(crate) lock_fd: Option<i32>,
    pub(crate) wait: Option<String>,
    pub(crate) quiet: bool,
    /// `--max-wait SECONDS`: the cap of `--wait`, in seconds.
    pub(crate) max_wait: Option<u64>,
}

impl Options {
    /// Whether the base fetch may print its progress line (`--quiet` hides it).
    pub(crate) fn progress(&self) -> crate::land_base::Progress {
        if self.quiet {
            crate::land_base::Progress::Hidden
        } else {
            crate::land_base::Progress::Shown
        }
    }

    pub(crate) fn mode(&self) -> Mode {
        if self.force {
            Mode::Force
        } else {
            Mode::Plain
        }
    }

    /// The flags a rerun of this land keeps, as typed. Only the unix-only
    /// detached land reruns a land, so other targets do not build it.
    #[cfg(unix)]
    pub(crate) fn rerun_flags(&self) -> Vec<String> {
        let mut flags = Vec::new();
        if self.force {
            flags.push("--force".to_string());
        }
        if self.json {
            flags.push("--json".to_string());
        }
        if self.quiet {
            flags.push("--quiet".to_string());
        }
        if let Some(tag) = &self.tag {
            flags.push("--tag".to_string());
            flags.push(tag.clone());
        }
        flags
    }
}

/// The flags `land` takes alone. greengate's dispatcher allowlist reads this
/// list, and `parse_options` refuses any other before its `match`.
pub const SWITCHES: &[&str] = &[
    "--force",
    "--json",
    "--dry-run",
    "--detach",
    "--worker",
    "--quiet",
];

/// The flags `land` takes with a value; only `--tag`, `--wait` and `--max-wait` take
/// it inline, as `--flag=value`.
pub const VALUED: &[&str] = &["--tag", "--wait", "--max-wait", "--receipt", "--lock-fd"];

fn unknown_argument(word: &str) -> String {
    format!(
        "unknown argument `{word}`; takes only [--force] [--json] [--dry-run] \
         [--quiet] [--tag <name>] [--detach], or --wait <receipt> [--max-wait SECONDS] [--json]"
    )
}

/// The cap of `--wait`, in seconds: 0 reads the receipt once, above
/// [`crate::ship_run::MAX_WAIT_SECONDS`] a call the Bash tool would kill first.
fn cap_seconds(text: &str) -> Result<u64, String> {
    let max = crate::ship_run::MAX_WAIT_SECONDS;
    match text.parse::<u64>() {
        Ok(n) if n <= max => Ok(n),
        Ok(n) => Err(format!(
            "--max-wait {n} is above {max}: the Bash tool ends a call at 600 s, so a longer cap is no cap"
        )),
        Err(_) => Err(format!("--max-wait needs a non-negative integer, got `{text}`")),
    }
}

fn parse_options(args: &[OsString]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut it = args.iter().map(|a| a.to_string_lossy().into_owned());
    let tag_needs_name = || "--tag needs a tag name".to_string();
    let value_of = |flag: &str, it: &mut dyn Iterator<Item = String>| match it.next() {
        Some(v) if !v.is_empty() && !v.starts_with('-') => Ok(v),
        _ => Err(format!("{flag} needs a value")),
    };
    let mut others = 0usize;
    while let Some(a) = it.next() {
        // The lists first: an arm below is unreachable until its flag is on
        // `SWITCHES` or `VALUED`, which the dispatcher's allowlist reads too.
        let name = a.split_once('=').map_or(a.as_str(), |(n, _)| n);
        if name.starts_with('-') && !SWITCHES.contains(&name) && !VALUED.contains(&name) {
            return Err(unknown_argument(&a));
        }
        match a.as_str() {
            "--force" => {
                options.force = true;
                others += 1;
            }
            // `--wait` takes `--json` too, so it is not counted against it.
            "--json" => options.json = true,
            "--dry-run" => {
                options.dry_run = true;
                others += 1;
            }
            "--detach" => {
                options.detach = true;
                others += 1;
            }
            "--worker" => {
                options.worker = true;
                others += 1;
            }
            "--quiet" => {
                options.quiet = true;
                others += 1;
            }
            "--tag" => {
                match it.next() {
                    Some(name) if !name.is_empty() && !name.starts_with('-') => {
                        options.tag = Some(name)
                    }
                    _ => return Err(tag_needs_name()),
                }
                others += 1;
            }
            "--receipt" => {
                options.receipt = Some(value_of("--receipt", &mut it)?);
                others += 1;
            }
            "--lock-fd" => {
                let raw = value_of("--lock-fd", &mut it)?;
                options.lock_fd = Some(
                    raw.parse::<i32>()
                        .map_err(|_| "--lock-fd needs a descriptor number".to_string())?,
                );
                others += 1;
            }
            "--wait" => options.wait = Some(value_of("--wait", &mut it)?),
            "--max-wait" => {
                options.max_wait = Some(cap_seconds(&value_of("--max-wait", &mut it)?)?)
            }
            other if other.starts_with("--tag=") => match &other["--tag=".len()..] {
                "" => return Err(tag_needs_name()),
                name => {
                    options.tag = Some(name.to_string());
                    others += 1;
                }
            },
            other if other.starts_with("--max-wait=") => {
                options.max_wait = Some(cap_seconds(&other["--max-wait=".len()..])?)
            }
            other if other.starts_with("--wait=") => match &other["--wait=".len()..] {
                "" => return Err("--wait needs a receipt path".to_string()),
                path => options.wait = Some(path.to_string()),
            },
            other => return Err(unknown_argument(other)),
        }
    }
    if options.wait.is_some() && others > 0 {
        return Err("--wait takes a receipt, --max-wait and --json, and no other flag".to_string());
    }
    if options.max_wait.is_some() && options.wait.is_none() {
        return Err("--max-wait is the cap of --wait <receipt>; it takes nothing else".to_string());
    }
    if options.detach && options.dry_run {
        return Err("--detach cannot be combined with --dry-run".to_string());
    }
    if options.tag.is_some() && options.mode() == Mode::Force {
        return Err("a tag is never forced; --tag takes no --force".to_string());
    }
    if options.worker && (options.receipt.is_none() || options.lock_fd.is_none()) {
        return Err("--worker is internal: it needs --receipt and --lock-fd".to_string());
    }
    Ok(options)
}

/// `amont land [--force] [--json] [--dry-run] [--detach]`,
/// `amont land --tag <name> [--json] [--dry-run] [--detach]`, or
/// `amont land --wait <receipt> [--max-wait SECONDS] [--json]`.
pub fn command(args: &[OsString]) -> i32 {
    let json_out = args.iter().any(|a| a == "--json");
    let options = match parse_options(args) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("{BIN}: land: {why}");
            // A usage error of `--wait` prints the wait contract's object.
            #[cfg(unix)]
            if json_out {
                if let Some(target) = wait_target(args) {
                    let cap = crate::ship_run::DEFAULT_WAIT_SECONDS;
                    println!("{}", crate::land_detach::usage_json(&target, cap, &why));
                    return 2;
                }
            }
            return finish(&Report::new(Status::Usage), json_out);
        }
    };
    let (dry_run, mode) = (options.dry_run, options.mode());
    if let Some(receipt) = &options.wait {
        let output = if options.json {
            WaitOutput::Json
        } else {
            WaitOutput::Text
        };
        return wait_on(receipt, options.max_wait, output);
    }
    if options.worker {
        return worker_of(&options);
    }
    if options.detach {
        return launch_of(&options);
    }
    if let Some(name) = options.tag.clone() {
        // `parse_options` already refused --tag with --force (usage, exit 2).
        if dry_run {
            let (report, verdict) = dry_run_tag(&name);
            say_dry_run(&report, verdict);
            if json_out {
                println!("{}", dry_run_json(&report, verdict, mode));
            }
            return i32::from(verdict != "would-land");
        }
        let started = now_nanos();
        let report = land_tag(&name, None);
        write_receipt(&report, started, now_nanos());
        return finish(&report, json_out);
    }
    if dry_run {
        let (report, verdict) = dry_run_branch();
        say_dry_run(&report, verdict);
        if json_out {
            println!("{}", dry_run_json(&report, verdict, mode));
        }
        return i32::from(verdict != "would-land");
    }
    let started = now_nanos();
    let report = land(mode, None, options.progress());
    write_receipt(&report, started, now_nanos());
    finish(&report, json_out)
}

#[cfg(unix)]
fn launch_of(options: &Options) -> i32 {
    crate::land_detach::launch(options)
}

#[cfg(not(unix))]
fn launch_of(options: &Options) -> i32 {
    eprintln!("{BIN}: land: --detach needs a unix host");
    finish(&Report::new(Status::Usage), options.json)
}

#[cfg(unix)]
fn worker_of(options: &Options) -> i32 {
    crate::land_detach::worker(options)
}

#[cfg(not(unix))]
fn worker_of(options: &Options) -> i32 {
    eprintln!("{BIN}: land: --worker needs a unix host");
    finish(&Report::new(Status::Usage), options.json)
}

/// What `--wait` prints: its text lines, or one `--json` object.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WaitOutput {
    Text,
    Json,
}

/// The receipt `--wait` names, in either spelling (`--wait r`, `--wait=r`),
/// or `None` when the arguments have no `--wait`.
#[cfg(unix)]
fn wait_target(args: &[OsString]) -> Option<String> {
    let words: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    words.iter().enumerate().find_map(|(at, word)| {
        if word == "--wait" {
            Some(words.get(at + 1).cloned().unwrap_or_default())
        } else {
            word.strip_prefix("--wait=").map(str::to_string)
        }
    })
}

#[cfg(unix)]
fn wait_on(receipt: &str, cap: Option<u64>, output: WaitOutput) -> i32 {
    crate::land_detach::wait(
        receipt,
        cap.unwrap_or(crate::ship_run::DEFAULT_WAIT_SECONDS),
        output,
    )
}

#[cfg(not(unix))]
fn wait_on(_receipt: &str, _cap: Option<u64>, _output: WaitOutput) -> i32 {
    eprintln!("{BIN}: land: --wait needs a unix host");
    finish(&Report::new(Status::Usage), false)
}

/// `word` single-quoted, so it pastes into any shell.
pub(crate) fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// `word` as one shell word, single-quoted when it needs it.
pub(crate) fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=:".contains(c));
    if plain {
        word.to_string()
    } else {
        quoted(word)
    }
}

/// The JSON document a usage error prints under `--json`, so a script that
/// parses stdout never has to special-case exit 2.
pub fn usage_json() -> String {
    Report::new(Status::Usage).json()
}

pub(crate) fn finish(report: &Report, json_out: bool) -> i32 {
    for line in &report.next {
        eprintln!("    {line}");
    }
    for line in unpassed_lines(&report.gates_unpassed) {
        eprintln!("{line}");
    }
    eprintln!(
        "{}",
        verdict(
            report.status,
            &report.remote_before,
            &report.remote_after,
            shown_ref(report)
        )
    );
    // The one line after the verdict (docs/configuration.md): an ask-back
    // ends on what to do, built from the same command as `next`, never
    // wrapped, so `tail -n1` reads it whole.
    if report.status == Status::AnswerNeeded {
        let again = report.next.first().map_or(BIN, String::as_str);
        eprintln!("{}", answer_line(again));
    }
    if json_out {
        println!("{}", report.json());
    }
    report.status.code()
}

/// How many gate names one summary line names before `and N more`.
const SUMMARY_NAMES: usize = 5;

/// The lines naming owed gates that did not pass (f34), printed before the
/// verdict. Plain text, no colour: `gate <name> did not pass (<outcome>)`.
/// When every one is `unknown` and there are several, one summary line: the
/// records could not be read, and a line per gate would say it N times.
pub(crate) fn unpassed_lines(unpassed: &[crate::land_outcomes::Unpassed]) -> Vec<String> {
    use crate::land_outcomes::UnpassedOutcome;
    let all_unknown = unpassed
        .iter()
        .all(|entry| entry.outcome == UnpassedOutcome::Unknown);
    if unpassed.len() > 1 && all_unknown {
        let names: Vec<String> = unpassed
            .iter()
            .take(SUMMARY_NAMES)
            .map(|entry| crate::ui::printable(&entry.gate))
            .collect();
        let more = match unpassed.len().saturating_sub(SUMMARY_NAMES) {
            0 => String::new(),
            n => format!(" (+{n} more)"),
        };
        return vec![format!(
            "gates {}{more} did not pass (unknown)",
            names.join(", ")
        )];
    }
    unpassed
        .iter()
        .map(|entry| {
            format!(
                "gate {} did not pass ({})",
                crate::ui::printable(&entry.gate),
                entry.outcome.as_str()
            )
        })
        .collect()
}

/// The land to run again for a push to `dst`: the tag's own land for
/// `refs/tags/<t>`, the branch's otherwise. The tag is one shell word, so
/// the line that names it pastes whole (a tag may hold `;` or `$`).
pub(crate) fn again_for(dst: &str) -> String {
    match dst.strip_prefix("refs/tags/") {
        Some(tag) => format!("{BIN} land --tag {}", shell_word(tag)),
        None => format!("{BIN} land"),
    }
}

/// The last line of an ask-back: where to answer, and what to run then.
pub(crate) fn answer_line(again: &str) -> String {
    format!(
        "answer in {}, then run: {again}",
        crate::test_select::ANSWER
    )
}

/// What the verdict line names: the branch, or for a tag land (which has none)
/// the tag.
pub(crate) fn shown_ref(report: &Report) -> &str {
    if report.branch.is_empty() {
        report.dst.strip_prefix("refs/tags/").unwrap_or(&report.dst)
    } else {
        &report.branch
    }
}

pub(crate) fn refuse(mut report: Report, why: &str, next: &[&str]) -> Report {
    eprintln!("{BIN}: land: {why}");
    report.status = Status::Refused;
    report.next = next.iter().map(|s| s.to_string()).collect();
    report
}

/// What steps 1 and 2 learned: where the push goes and what it is called there.
pub(crate) struct Resolved {
    remote: String,
    rb: String,
    url: String,
    has_upstream: bool,
}

/// The one push URL of `remote`, or the refusal saying why there is not one.
fn one_push_url(remote: &str, mut report: Report) -> Result<(String, Report), Box<Report>> {
    let Some(urls) = git::stdout(&["remote", "get-url", "--push", "--all", remote]) else {
        return Err(Box::new(refuse(
            report,
            &format!("no remote named {remote:?}"),
            &["git remote -v"],
        )));
    };
    let urls: Vec<&str> = urls.lines().filter(|l| !l.is_empty()).collect();
    if urls.len() != 1 {
        return Err(Box::new(refuse(
            report,
            &format!(
                "{remote:?} has {} push destinations; land verifies exactly one",
                urls.len()
            ),
            &[&format!("git remote get-url --push --all {remote}")],
        )));
    }
    let url = urls[0].to_string();
    report.push_url = redact_url(&url);
    Ok((url, report))
}

/// `url` as a report may print it: a password, or any user part of an
/// http(s) URL (a token rides there), becomes `***`. The push itself uses
/// the URL unchanged.
fn redact_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string(); // scp-like `git@host:path` or a path: no secret
    };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(authority_end);
    let Some((user, host)) = authority.rsplit_once('@') else {
        return url.to_string();
    };
    let user = if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        "***".to_string()
    } else {
        match user.split_once(':') {
            Some((name, _)) => format!("{name}:***"),
            None => user.to_string(),
        }
    };
    format!("{scheme}://{user}@{host}{path}")
}

/// Steps 1 and 2: the branch, its upstream, the refusals, and the one push
/// URL. Reads local git state only: no network, nothing written. `Err` is the
/// refused report, already explained on stderr.
pub(crate) fn resolve() -> Result<(Resolved, Report), Box<Report>> {
    let mut report = Report::new(Status::Refused);

    // 1. What are we pushing, and where to.
    let Some(branch) = git::stdout(&["symbolic-ref", "--quiet", "--short", "HEAD"]) else {
        return Err(Box::new(refuse(
            report,
            "HEAD is detached; there is no branch to land",
            &[],
        )));
    };
    report.branch = branch.clone();
    let upstream_remote = git::stdout(&["config", "--get", &format!("branch.{branch}.remote")]);
    let upstream_merge = git::stdout(&["config", "--get", &format!("branch.{branch}.merge")]);
    // `.` is a branch tracking another LOCAL branch (`branch.autoSetupMerge`
    // does that for `git switch -c`): not a remote upstream, so it names
    // neither where to push nor what to call the branch there.
    let (upstream_remote, upstream_merge) = match upstream_remote.as_deref() {
        Some(".") => (None, None),
        _ => (upstream_remote, upstream_merge),
    };
    // A branch cut from `main` tracks `main` (`git worktree add -b <b>
    // origin/main` does that): its base, not where it publishes. Following
    // it would refuse every such branch as a push to `main`; plain `git
    // push` refuses the name mismatch too. So it lands under its own name on
    // that remote, and the upstream is set to it afterwards, as `git push -u`
    // would. A renamed upstream that is not `main` or `master` still decides.
    let upstream_merge = upstream_merge.filter(|m| {
        let tracked = m.strip_prefix("refs/heads/").unwrap_or(m);
        !is_protected(tracked) || is_protected(&branch)
    });
    let has_upstream = upstream_remote.is_some() && upstream_merge.is_some();
    let remote = upstream_remote.unwrap_or_else(|| "origin".to_string());
    let rb = upstream_merge
        .as_deref()
        .and_then(|m| m.strip_prefix("refs/heads/"))
        .unwrap_or(&branch)
        .to_string();
    report.remote = remote.clone();
    report.dst = format!("refs/heads/{rb}");

    if is_protected(&branch) || is_protected(&rb) {
        return Err(Box::new(refuse(
            report,
            "main and master change by pull request, never by a push",
            &["git switch -c <name>"],
        )));
    }
    if git::stdout(&["status", "--porcelain", "--untracked-files=no"])
        .is_some_and(|s| !s.is_empty())
    {
        return Err(Box::new(refuse(
            report,
            "tracked files have uncommitted changes; the push would not include them",
            &["git status", "git stash"],
        )));
    }

    // 2. The endpoint the push will really use.
    let (url, report) = one_push_url(&remote, report)?;
    Ok((
        Resolved {
            remote,
            rb,
            url,
            has_upstream,
        },
        report,
    ))
}

/// `pin` is the sha a detached land judged at launch: it pushes that sha and
/// nothing else, and never takes the retry after a hook that moved HEAD.
/// `progress` says whether the base fetch's progress line may be printed.
pub(crate) fn land(mode: Mode, pin: Option<&str>, progress: crate::land_base::Progress) -> Report {
    let settings = crate::config::Settings::default();
    let budget = crate::hooks::common::network_probe_budget(&settings);
    let (
        Resolved {
            remote,
            rb,
            url,
            has_upstream,
        },
        mut report,
    ) = match resolve() {
        Ok(r) => r,
        Err(refused) => return *refused,
    };

    // ADR-0031: a branch behind its base is refused before any gate runs,
    // unless its trial merge is clean and no path overlaps.
    let launch = if pin.is_some() {
        Launch::Detached
    } else {
        Launch::Foreground
    };
    let head = git::stdout(&["rev-parse", "HEAD"]).unwrap_or_default();
    let how = crate::land_base::How::Real { budget, progress };
    report = match crate::land_base::check(&remote, &head, how) {
        crate::land_base::Outcome::Go(facts) => {
            say_accepted(&facts, launch);
            report.base = Some(facts);
            report
        }
        crate::land_base::Outcome::Behind(facts) => {
            report.pushed = head;
            return refuse_behind(report, facts, launch);
        }
    };

    // Where the ref stands.
    let mut expected_old = match read_tip(&url, &rb, budget) {
        Seen::Tip(t) => t,
        Seen::Unreachable => {
            report.status = Status::Unreachable;
            eprintln!("{BIN}: land: could not read {rb} from {remote}");
            report.next = vec![format!("git ls-remote {remote} refs/heads/{rb}")];
            return report;
        }
    };
    report.remote_before = expected_old.clone();

    // 3. Push, once, and once more only if the hook moved HEAD for us.
    let mut attempt = 0;
    let pushed = loop {
        let Some(sha) = git::stdout(&["rev-parse", "HEAD"]) else {
            return refuse(report, "cannot resolve HEAD", &[]);
        };
        if let Some(judged) = pin {
            if let Some(refusal) = head_moved(&report, judged, &sha) {
                return refusal;
            }
        }
        report.pushed = sha.clone();
        // An accepted behind head is bound to the sha it judged: a HEAD that
        // moved since never inherits the acceptance.
        if let Some(facts) = report
            .base
            .as_ref()
            .filter(|f| f.accepted() && f.head != sha)
        {
            let facts = facts.clone();
            return refuse_unjudged(report, facts, "HEAD moved since the base check", launch);
        }
        let lease = match mode {
            Mode::Force => Some(expected_old.as_str()),
            Mode::Plain => None,
        };
        // ADR-0018: every heavy gate this push owes runs HERE, before git
        // connects — on every attempt, so a hook that moved HEAD gets its new
        // sha pre-staged too.
        let local_ref = format!("refs/heads/{}", report.branch);
        let dst = format!("refs/heads/{rb}");
        report = match prestage(&local_ref, &sha, &dst, &expected_old, (&remote, &url))
            .into_report(report)
        {
            ControlFlow::Continue(report) => report,
            ControlFlow::Break(stopped) => return *stopped,
        };
        if let Some(judged) = pin {
            let now = git::stdout(&["rev-parse", "HEAD"]).unwrap_or_default();
            if let Some(refusal) = head_moved(&report, judged, &now) {
                return refusal;
            }
        }
        let land_env = format!("{sha} {}", or_zeros(&expected_old));
        let run = push(&url, &sha, &dst, lease, &land_env);
        match run.outcome {
            PushOutcome::Done => {
                if report.base.as_ref().is_some_and(|f| f.accepted()) {
                    journal(&report, "behind-base-accepted");
                }
                break sha;
            }
            PushOutcome::Signal(sig) => {
                report.status = Status::Interrupted(sig);
                return report;
            }
            PushOutcome::Failed => {}
        }
        let head_now = git::stdout(&["rev-parse", "HEAD"]).unwrap_or_default();
        let hook_moved_head = run.seen.contains(PUSH_AGAIN)
            && head_now != sha
            && (expected_old.is_empty()
                || git::succeeds(&["merge-base", "--is-ancestor", &expected_old, &head_now]));
        if pin.is_some() && hook_moved_head {
            eprintln!(
                "{BIN}: land: the pre-push hook moved HEAD {} -> {}; a detached land never \
                 pushes a sha it did not judge",
                short(&sha),
                short(&head_now)
            );
            report.status = Status::Refused;
            report.next = vec![format!("{BIN} land --detach")];
            return report;
        }
        if attempt == 0 && hook_moved_head {
            attempt = 1;
            report.retried = true;
            eprintln!(
                "{BIN}: land: retrying once: pre-push hook fast-forwarded HEAD {} -> {}",
                short(&sha),
                short(&head_now)
            );
            match read_tip(&url, &rb, budget) {
                Seen::Tip(t) => {
                    expected_old = t;
                    report.remote_before = expected_old.clone();
                }
                Seen::Unreachable => {
                    report.status = Status::Unreachable;
                    report.next = vec![format!("git ls-remote {remote} refs/heads/{rb}")];
                    return report;
                }
            }
            // An accepted behind head was judged, not the commit the hook
            // made: judge that one too, and refuse what cannot be judged.
            if let Some(judged) = report.base.clone().filter(|f| f.accepted()) {
                let how = crate::land_base::How::Real { budget, progress };
                report.pushed = head_now.clone();
                match crate::land_base::check(&remote, &head_now, how) {
                    crate::land_base::Outcome::Behind(facts) => {
                        return refuse_behind(report, facts, launch);
                    }
                    crate::land_base::Outcome::Go(crate::land_base::BaseFacts {
                        skipped: Some(skip),
                        ..
                    }) => {
                        let why = format!("the pre-push hook moved HEAD and {skip}");
                        return refuse_unjudged(report, judged, &why, launch);
                    }
                    crate::land_base::Outcome::Go(facts) => {
                        say_accepted(&facts, launch);
                        report.base = Some(facts);
                    }
                }
            }
            continue;
        }
        // The hook of land's own push refused (ADR-0018): matched on its
        // sentinel lines, never on the prose.
        if run.seen.contains(crate::land::LAND_REMOTE_MOVED) {
            report.status = Status::Refused;
            report.next = vec![format!("{BIN} land")];
            return report;
        }
        if run.seen.contains(crate::land::LAND_EVIDENCE_MISSING) {
            report.status = Status::Refused;
            report.next = vec![format!("{BIN} rehearse --wait"), format!("{BIN} land")];
            return report;
        }
        report.status = status_of_failed_push(&run.stderr);
        return report;
    };

    // 4. The proof.
    let mut observed = Seen::Unreachable;
    for i in 0..=REREADS {
        if i > 0 {
            std::thread::sleep(crate::clock::scaled(REREAD_PAUSE));
        }
        observed = read_tip(&url, &rb, budget);
        if matches!(&observed, Seen::Tip(t) if *t == pushed) {
            break;
        }
    }
    match observed {
        Seen::Tip(t) if t == pushed => {
            report.remote_after = t;
            report.status = Status::Landed;
            move_tracking_ref(&remote, &rb, &pushed);
            if !has_upstream {
                set_upstream(&remote, &rb);
            }
        }
        Seen::Tip(t) => {
            report.remote_after = t;
            report.status = Status::NotObserved;
            eprintln!(
                "{BIN}: land: the remote accepted the push but {rb} reads {}, not {}",
                short(&report.remote_after),
                short(&pushed)
            );
            report.next = vec![format!("git ls-remote {remote} refs/heads/{rb}")];
        }
        Seen::Unreachable => {
            report.status = Status::Unverified;
            eprintln!("{BIN}: land: the push was accepted but {rb} could not be read back");
            report.next = vec![format!("git ls-remote {remote} refs/heads/{rb}")];
        }
    }
    report
}

/// The base check of `land --detach`, at launch: the refusal when the branch
/// is behind its base, so no worker is started. `None` when the land may go
/// on, or when the worker's own `resolve()` is the one to refuse.
#[cfg(unix)]
pub(crate) fn behind_at_launch(progress: crate::land_base::Progress) -> Option<Report> {
    let settings = crate::config::Settings::default();
    let budget = crate::hooks::common::network_probe_budget(&settings);
    let (Resolved { remote, .. }, mut report) = resolve().ok()?;
    let head = git::stdout(&["rev-parse", "HEAD"])?;
    let how = crate::land_base::How::Real { budget, progress };
    match crate::land_base::check(&remote, &head, how) {
        crate::land_base::Outcome::Go(facts) => {
            // The worker's stderr goes to its log: say it here too.
            say_accepted(&facts, Launch::Detached);
            None
        }
        crate::land_base::Outcome::Behind(facts) => {
            report.pushed = head;
            Some(refuse_behind(report, facts, Launch::Detached))
        }
    }
}

/// Which land a behind-base refusal answers: the second `next` command repeats
/// its flags, and only a real land writes the journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Launch {
    DryRun,
    Foreground,
    Detached,
}

/// The most conflicted paths stderr names before `and N more`.
const CONFLICTS_SHOWN: usize = 5;

/// `3 commits behind`, or `behind` when git did not count them.
fn behind_words(facts: &crate::land_base::BaseFacts) -> String {
    facts.behind.map_or_else(
        || "behind".to_string(),
        |n| format!("{n} commit{} behind", if n == 1 { "" } else { "s" }),
    )
}

/// `<label> (N): a, b and M more` on stderr, when `paths` is not empty.
fn say_paths(label: &str, paths: &[String]) {
    if paths.is_empty() {
        return;
    }
    let shown: Vec<String> = paths
        .iter()
        .take(CONFLICTS_SHOWN)
        .map(|path| shell_word(path))
        .collect();
    let more = match paths.len().saturating_sub(CONFLICTS_SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    eprintln!(
        "{BIN}: land: {label} ({}): {}{more}",
        paths.len(),
        shown.join(", ")
    );
}

/// The two lines of a behind head the land goes on with (ADR-0031); nothing
/// for any other `Go`.
fn say_accepted(facts: &crate::land_base::BaseFacts, launch: Launch) {
    let Some(tree) = &facts.trial_merge else {
        return;
    };
    eprintln!(
        "{BIN}: land: the branch is {} {}",
        behind_words(facts),
        facts.base
    );
    let end = if launch == Launch::DryRun {
        "would land"
    } else {
        "landing"
    };
    eprintln!(
        "{BIN}: land: trial merge clean (tree {}), no path overlaps; {end}",
        short(tree)
    );
}

/// The refusal of a branch behind its base (ADR-0031): the lines on stderr,
/// `next`, and, for a real land, the journal line.
fn refuse_behind(report: Report, facts: crate::land_base::BaseFacts, launch: Launch) -> Report {
    eprintln!(
        "{BIN}: land: the branch is {} {}; rebase first",
        behind_words(&facts),
        facts.base
    );
    say_paths("conflicts", &facts.conflicts);
    if let Some(overlap) = &facts.overlap {
        say_paths("changed on both sides", overlap);
    }
    if let Some(why) = &facts.unread {
        eprintln!("{BIN}: land: could not judge the trial merge: {why}");
    }
    let named: Vec<String> = facts.carry.files().iter().map(|f| shell_word(f)).collect();
    let why = if named.is_empty() {
        String::new()
    } else {
        format!(" ({})", named.join(", "))
    };
    eprintln!(
        "{BIN}: land: after the rebase, the review carries (advisory, until f428): {}{why}",
        facts.carry.word()
    );
    refused_behind(report, facts, launch)
}

/// The refusal of an accepted behind head whose commit is no longer the one
/// judged (a HEAD that moved, or a hook retry the check could not judge):
/// nothing claims a merge was judged.
fn refuse_unjudged(
    report: Report,
    mut facts: crate::land_base::BaseFacts,
    why: &str,
    launch: Launch,
) -> Report {
    eprintln!(
        "{BIN}: land: {why}; the new commit was not checked against {}",
        facts.base
    );
    eprintln!("{BIN}: land: nothing was pushed");
    // Every answer of the check was about the commit judged, not this one.
    facts.trial_merge = None;
    facts.head = report.pushed.clone();
    facts.unread = Some(why.to_string());
    facts.overlap = None;
    facts.behind = None;
    facts.conflicts.clear();
    facts.carry = crate::land_base::Carry::Unknown;
    refused_behind(report, facts, launch)
}

/// What every `behind-base` refusal sets: status, reason, `next`, the facts
/// and, for a real land, the journal line.
fn refused_behind(
    mut report: Report,
    facts: crate::land_base::BaseFacts,
    launch: Launch,
) -> Report {
    let mut land = format!("{BIN} land");
    if launch == Launch::Detached {
        land.push_str(" --detach");
    }
    // Phase 3 of the plan drops this `--force`: until land leases a rebased
    // branch itself, a plain re-land after the rebase is a non-fast-forward.
    land.push_str(" --force");
    report.status = Status::Refused;
    report.reason = Some("behind-base");
    report.next = vec![format!("git rebase {}", shell_word(&facts.base)), land];
    report.base = Some(facts);
    if launch != Launch::DryRun {
        journal(&report, "behind-base");
    }
    report
}

/// `<git-common-dir>/greengate/land-journal.jsonl`: one line per real
/// refusal (`behind-base`), and one per accepted behind head once its push
/// was accepted (`behind-base-accepted`). A write that fails is said on
/// stderr and never fails the land.
fn journal(report: &Report, reason: &str) {
    let Some(facts) = &report.base else {
        return;
    };
    let mut fields = vec![
        json::int_field("ts", now_nanos() / 1_000_000_000),
        json::string_field("branch", &report.branch),
        json::string_field("base", &facts.base),
        json::opt_int_field(
            "behind",
            facts.behind.map(|n| i64::try_from(n).unwrap_or(i64::MAX)),
        ),
        json::string_field("carry", facts.carry.word()),
        json::string_array_field("conflicts", &facts.conflicts),
        json::string_field("reason", reason),
        json::opt_string_field("base_sha", facts.base_sha.as_deref()),
        json::string_field("pushed", &report.pushed),
    ];
    if let Some(tree) = &facts.trial_merge {
        fields.push(json::string_field("trial_merge", tree));
    }
    let line = json::object(&fields);
    if let Err(why) = append_journal(&line) {
        eprintln!("{BIN}: land: journal not written: {why}");
    }
}

fn append_journal(line: &str) -> Result<(), String> {
    let dir = git::stdout(&["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .ok_or("git cannot name the common git dir")?;
    let dir = std::path::PathBuf::from(dir).join(crate::names::STATE_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join("land-journal.jsonl");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    // One write, so lands from sibling worktrees never interleave a line.
    file.write_all(format!("{line}\n").as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The refusal of a detached land whose HEAD is no longer the sha it judged.
fn head_moved(report: &Report, judged: &str, now: &str) -> Option<Report> {
    if now == judged {
        return None;
    }
    Some(refuse(
        report.clone(),
        &format!(
            "HEAD moved from {} to {} since the launch; nothing was pushed",
            short(judged),
            short(now)
        ),
        &[&format!("{BIN} land --detach")],
    ))
}

/// An absent remote tip, as git's ref lines spell it.
const ZEROS: &str = "0000000000000000000000000000000000000000";

fn or_zeros(tip: &str) -> &str {
    if tip.is_empty() {
        ZEROS
    } else {
        tip
    }
}

/// What land's pre-stage ended in.
enum Prestage {
    /// Every gate the push owes has its evidence: push.
    Ready,
    /// Do not push; why, for the person, and what to run next.
    Refused(String, Vec<String>),
    /// `test-selected` asked back: the push owes an answer; the command to
    /// run once it is written.
    AnswerNeeded(String),
    /// The pre-stage was stopped by this signal; nothing was pushed.
    Interrupted(i32),
}

/// The pre-stage's result: what the push owed, what was done about it, and
/// whether to go on.
struct Staged {
    owed: Vec<String>,
    state: PrestageState,
    end: Prestage,
    unpassed: Vec<crate::land_outcomes::Unpassed>,
}

impl Staged {
    fn ended(owed: Vec<String>, state: PrestageState, end: Prestage) -> Staged {
        Staged {
            owed,
            state,
            end,
            unpassed: Vec::new(),
        }
    }

    fn with_unpassed(mut self, unpassed: Vec<crate::land_outcomes::Unpassed>) -> Staged {
        self.unpassed = unpassed;
        self
    }

    fn refused(owed: Vec<String>, state: PrestageState, why: String) -> Staged {
        Staged::ended(owed, state, Prestage::Refused(why, Vec::new()))
    }

    /// `report` with this folded in: `Continue` when land may push, `Break`
    /// with the finished report when it must stop.
    fn into_report(self, mut report: Report) -> ControlFlow<Box<Report>, Report> {
        report.gates_owed = self.owed;
        report.prestage = self.state;
        report.gates_unpassed = self.unpassed;
        match self.end {
            Prestage::Ready => ControlFlow::Continue(report),
            Prestage::Refused(why, next) => {
                eprintln!("{BIN}: land: {why}");
                report.status = Status::Refused;
                report.next = next;
                ControlFlow::Break(Box::new(report))
            }
            Prestage::AnswerNeeded(again) => {
                eprintln!("{BIN}: land: nothing was pushed; test-selected needs an answer");
                eprintln!(
                    "{BIN}: land: the request is in {}",
                    crate::test_select::REQUEST
                );
                report.status = Status::AnswerNeeded;
                report.next = vec![again];
                ControlFlow::Break(Box::new(report))
            }
            Prestage::Interrupted(sig) => {
                report.status = Status::Interrupted(sig);
                ControlFlow::Break(Box::new(report))
            }
        }
    }
}

/// A push git refused, as land reports it.
fn status_of_failed_push(stderr: &str) -> Status {
    match classify_push_stderr(stderr) {
        PushFailure::Unreachable => Status::Unreachable,
        PushFailure::Raced | PushFailure::Refused => Status::Refused,
        // `PushFailure` is another crate's `#[non_exhaustive]` enum: a kind
        // it adds later is a refusal until land learns it.
        _ => Status::Refused,
    }
}

/// The rehearsal this worktree recorded last: `(pid, started, running)`.
/// What tells whether gates ran during the pre-stage: one started by it, or
/// one already running that it followed.
fn last_rehearsal() -> Option<(u32, u64, bool)> {
    crate::rehearsal::read().map(|s| (s.pid, s.started, s.alive()))
}

/// Run every heavy gate the push of `sha` onto `dst` (whose remote tip is
/// `remote_tip`, empty when the ref is new) will owe, before git opens a
/// connection (ADR-0018). In a child `amont rehearse --wait`, told the real
/// ref line, whose stdout goes to this process's stderr so a `--json` report
/// stays the only thing on stdout.
/// `remote` is the remote's name, for what land tells the person: its URL
/// may carry credentials, and is only ever handed to git.
fn prestage(
    local_ref: &str,
    sha: &str,
    dst: &str,
    remote_tip: &str,
    (remote, url): (&str, &str),
) -> Staged {
    // What to run again after a refusal: the same land.
    let again = again_for(dst);
    let root = match crate::hooks::common::repo_root_checked() {
        Ok(root) => root,
        Err(e) => return Staged::refused(Vec::new(), PrestageState::Refused, e),
    };
    let (manifest, settings) = crate::manifest::load_resolved(std::path::Path::new(&root));
    // The range starts at the remote's tip: a tip this clone never fetched
    // (a force push elsewhere) would make it unwalkable. Fetch it, or refuse.
    // A fetch moves objects, so it gets the check budget (`greengate.timeout`),
    // not the few seconds a reachability probe gets.
    if !remote_tip.is_empty() && !has_commit(remote_tip) {
        eprintln!(
            "{BIN}: land: fetching {} ({dst}) from the remote",
            short(remote_tip)
        );
        let budget = crate::hooks::common::check_timeout(&settings);
        let (probe, _) = git::probe_remote_stdout(&["fetch", "-q", "--no-tags", url, dst], budget);
        if !has_commit(remote_tip) {
            let how = match probe {
                Probe::Exit(0) => "it fetched, but not that commit".to_string(),
                Probe::Exit(code) => format!("git fetch exited {code}"),
                Probe::TimedOut(secs) => format!("git fetch did not finish within {secs}s"),
                Probe::Failed => "git fetch did not run".to_string(),
            };
            return Staged::ended(
                Vec::new(),
                PrestageState::Refused,
                Prestage::Refused(
                    format!(
                        "the remote's {dst} is at {}, a commit this clone does not have ({how})",
                        short(remote_tip)
                    ),
                    // git's own words, which the bounded fetch could not keep
                    vec![format!("git fetch --no-tags {remote} {dst}"), again],
                ),
            );
        }
    }
    let line = crate::pushrefs::PushRef {
        local_ref: local_ref.to_string(),
        local_oid: sha.to_string(),
        remote_ref: dst.to_string(),
        remote_oid: or_zeros(remote_tip).to_string(),
    };
    let changed = crate::pushrefs::changed_files(std::slice::from_ref(&line));
    let mut owed = crate::dispatch::scoped_push_gates(&settings, &manifest, &changed);
    let audits = crate::hooks::audit::Ledger::default();
    for audit in
        crate::dispatch::owed_audits(&settings, &manifest, &audits, std::slice::from_ref(&line))
    {
        if !owed.contains(&audit) {
            owed.push(audit);
        }
    }
    if owed.is_empty() {
        return Staged::ended(owed, PrestageState::Stamped, Prestage::Ready);
    }
    if !crate::gate_stamp::push_stamps_enabled(&settings) {
        return Staged::ended(
            owed,
            PrestageState::Refused,
            Prestage::Refused(
                "stamp reuse is off (greengate.pushStamps false), so the gates land runs \
                 cannot count at the push"
                    .to_string(),
                vec!["git config greengate.pushStamps true".to_string(), again],
            ),
        );
    }
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            return Staged::refused(
                owed,
                PrestageState::Refused,
                format!("cannot locate the {BIN} binary for the pre-stage: {e}"),
            )
        }
    };
    // Before the pre-stage: stamps this binary makes do not count at a hook
    // that runs another greengate version (f06).
    if let Some(split) = crate::land_hook::split() {
        let next = split.next(&exe, &again);
        return Staged::ended(
            owed,
            PrestageState::Refused,
            Prestage::Refused(split.why(), next),
        );
    }
    let names: Vec<&str> = owed.iter().map(String::as_str).collect();
    eprintln!(
        "{BIN}: land: {} push gate{} to check before git connects:",
        owed.len(),
        if owed.len() == 1 { "" } else { "s" }
    );
    for wrapped in crate::dispatch::wrap_names(&names) {
        eprintln!("{wrapped}");
    }
    // Read before the rehearsal is probed or started: a request the
    // pre-stage writes is a new file (`test_select::request_identity`).
    let request_path = std::path::Path::new(&root).join(crate::test_select::REQUEST);
    let request_before = crate::test_select::request_identity(&request_path);
    let before = last_rehearsal();
    // The records this pre-stage's gates leave are dated at or after this
    // second; a rehearsal already running, which it follows, started
    // earlier, and its records count too (f34). The window starts at a whole
    // wall-clock second: another run of the same tree ending in this second counts as
    // this one (a covered record in this second reads as passed, f37), and a clock
    // stepped back hides a record, which reads as `unknown`.
    let since = match before {
        Some((_, started, true)) => started.min(crate::gate_evidence::now()),
        _ => crate::gate_evidence::now(),
    };
    let status = Command::new(exe)
        .args(["rehearse", "--wait"])
        .env(
            crate::rehearsal::PRESTAGE_ENV,
            format!(
                "{} {} {} {}",
                line.local_ref, line.local_oid, line.remote_ref, line.remote_oid
            ),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::from(std::io::stderr()))
        .status();
    let status = match status {
        Ok(status) => status,
        Err(e) => {
            return Staged::refused(
                owed,
                PrestageState::Refused,
                format!("could not start the pre-stage: {e}"),
            )
        }
    };
    if let Some(sig) = signal_of(&status) {
        return Staged::ended(owed, PrestageState::Interrupted, Prestage::Interrupted(sig));
    }
    // Test seam (f36): lose the evidence between the rehearsal and gather's
    // read. Presence-only; compiled out without `test-hooks`.
    #[cfg(feature = "test-hooks")]
    if std::env::var_os("GREENGATE_TEST_LOSE_EVIDENCE").is_some() {
        eprintln!(
            "greengate: test seam GREENGATE_TEST_LOSE_EVIDENCE set; removing gate evidence notes"
        );
        if let Err(why) = crate::land_outcomes::lose_evidence(sha) {
            return Staged::refused(
                owed,
                PrestageState::Refused,
                format!("test seam GREENGATE_TEST_LOSE_EVIDENCE failed: {why}; nothing was pushed"),
            );
        }
    }
    // An exit 1 is an ask-back when a blocking selector wrote a request for
    // this tree during the pre-stage; any other exit keeps its meaning.
    let asked = status.code() == Some(1)
        && selector_blocks(&settings, &owed)
        && crate::test_select::asked_back(&request_path, request_before, tree_of(sha).as_deref());
    match status.code() {
        Some(0) => {
            // Again after the pre-stage (f40): a hook binary upgraded while
            // the gates ran (f13: a Homebrew upgrade inside a 35-minute
            // pre-stage) would refuse the stamps just made, and say only
            // `evidence-missing`.
            if let Some(split) = crate::land_hook::split() {
                return Staged::ended(
                    owed,
                    PrestageState::Refused,
                    Prestage::Refused(split.why_changed(), split.next_changed(&again)),
                );
            }
            // `ran` when gates ran meanwhile: a rehearsal this pre-stage
            // started, or one already running that it followed. `stamped`
            // when every gate already had its evidence.
            let followed = before.is_some_and(|(_, _, running)| running);
            let state = if followed
                || last_rehearsal().map(|(p, t, _)| (p, t)) != before.map(|(p, t, _)| (p, t))
            {
                PrestageState::Ran
            } else {
                PrestageState::Stamped
            };
            let unpassed = crate::land_outcomes::gather(sha, &owed, since, &settings, &manifest);
            Staged::ended(owed, state, Prestage::Ready).with_unpassed(unpassed)
        }
        // An ask-back's answer line is its remediation: no gate lines (f34).
        Some(1) if asked => {
            Staged::ended(owed, PrestageState::Failed, Prestage::AnswerNeeded(again))
        }
        Some(1) => {
            let unpassed = crate::land_outcomes::gather(sha, &owed, since, &settings, &manifest);
            Staged::ended(
                owed,
                PrestageState::Failed,
                Prestage::Refused(
                    "a push gate failed before the push (named above); nothing was pushed"
                        .to_string(),
                    vec![format!("{BIN} rehearse --status"), again],
                ),
            )
            .with_unpassed(unpassed)
        }
        // `rehearse` reports a gate stopped by signal n as 128+n.
        Some(code) if code > 128 => Staged::ended(
            owed,
            PrestageState::Interrupted,
            Prestage::Interrupted(code - 128),
        ),
        code => Staged::refused(
            owed,
            PrestageState::Refused,
            format!(
                "the pre-stage could not run (exit {}); nothing was pushed",
                code.map_or("by signal".to_string(), |c| c.to_string())
            ),
        ),
    }
}

fn has_commit(oid: &str) -> bool {
    git::succeeds(&["cat-file", "-e", &format!("{oid}^{{commit}}")])
}

/// Whether the push owes a `test-selected` gate that blocks: only then does
/// its request make an answer the thing the push waits on. A `warn`
/// selector's request is advice, and another gate's failure stays a
/// refusal.
fn selector_blocks(settings: &crate::config::Settings, owed: &[String]) -> bool {
    let id = format!("pre-push-{}", crate::policy::SELECTOR);
    if !owed.contains(&id) {
        return false;
    }
    let declared = settings
        .policy()
        .selections
        .iter()
        .any(|s| s.id == id && s.blocks);
    match crate::registry::Overrides::read(settings).applied_to(&id) {
        Some((_, severity)) => severity == crate::check::Severity::Block,
        None => declared,
    }
}

/// The tree `oid` (a commit or a tag) points at, which a request binds.
fn tree_of(oid: &str) -> Option<String> {
    git::stdout(&["rev-parse", "--verify", "-q", &format!("{oid}^{{tree}}")])
}

/// `amont land --tag <name>` (ADR-0018): pre-stage the push of one existing
/// local tag (release-mode audits for a `v*` tag, on a snapshot of the tagged
/// commit), push it, and read it back. A tag already on the remote is refused:
/// a tag is never moved.
/// Steps 1 and 2 of a tag land: the local tag and the one push URL. The
/// report so far, the URL and the tag's oid, or the finished refusal.
pub(crate) fn resolve_tag(name: &str) -> Result<(Report, String, String), Box<Report>> {
    let mut report = Report::new(Status::Refused);
    let dst = format!("refs/tags/{name}");
    report.dst = dst.clone();
    let Some(oid) = git::stdout(&["rev-parse", "--verify", "-q", &dst]) else {
        return Err(Box::new(refuse(
            report,
            &format!("there is no local tag {name:?}"),
            &["git tag --list"],
        )));
    };
    report.pushed = oid.clone();
    let remote = git::stdout(&["symbolic-ref", "--quiet", "--short", "HEAD"])
        .and_then(|b| git::stdout(&["config", &format!("branch.{b}.remote")]))
        .filter(|r| r != ".")
        .unwrap_or_else(|| "origin".to_string());
    report.remote = remote.clone();
    let (url, report) = one_push_url(&remote, report)?;
    let report = refuse_off_line(report, name, &remote)?;
    Ok((report, url, oid))
}

/// A `v*` tag must sit on the release line's first-parent history: a PR
/// branch's commit is not what main's push CI ran on, so a release workflow
/// finds nothing for it and a tag is never moved. The line is
/// `<remote>/<default branch>`, or `greengate.releaseBranch` (`any` turns the
/// check off). Judged from local refs, so a stale one is refused with a fetch
/// hint. No ref for the default line passes; a configured branch with no ref,
/// or a ref lookup or history git cannot read, is refused.
fn refuse_off_line(report: Report, name: &str, remote: &str) -> Result<Report, Box<Report>> {
    if !name.starts_with('v') {
        return Ok(report);
    }
    let branch = git::stdout(&["config", "--get", "greengate.releaseBranch"]).unwrap_or_default();
    if branch == "any" {
        return Ok(report);
    }
    let Some(commit) = git::stdout(&[
        "rev-parse",
        "--verify",
        "-q",
        &format!("refs/tags/{name}^{{commit}}"),
    ]) else {
        return Ok(report);
    };
    let Some((line, verdict)) = crate::land_base::tag_line(remote, &branch, &commit) else {
        if branch.is_empty() {
            return Ok(report);
        }
        let why = format!(
            "greengate.releaseBranch is {branch:?} but {remote}/{branch} is not a known ref"
        );
        return Err(Box::new(refuse(
            report,
            &why,
            &[&format!("git fetch {remote}")],
        )));
    };
    let merge = match verdict {
        crate::land_base::TagLine::On => return Ok(report),
        crate::land_base::TagLine::Unreadable => {
            let why = format!(
                "could not read {line} to place {name} (git failed or did not answer in {}s)",
                crate::land_base::TAG_LINE_WINDOW.as_secs()
            );
            let again = again_for(&report.dst);
            return Err(Box::new(refuse(
                report,
                &why,
                &[&format!("git log --first-parent {line}"), &again],
            )));
        }
        crate::land_base::TagLine::Off(merge) => merge,
    };
    let short = |sha: &str| sha.chars().take(12).collect::<String>();
    let mut next = Vec::new();
    let why = match &merge {
        Some(m) => {
            next.push(format!("git tag -d {name} && git tag {name} {m}"));
            format!(
                "{name} is on {} (a branch commit), not on {line}'s first-parent line; \
                 tag its merge commit {} instead",
                short(&commit),
                short(m)
            )
        }
        None => {
            next.push(format!("git fetch {remote}"));
            format!(
                "{name} is on {}, which is not on {line}'s first-parent line; tag a commit \
                 on {line}, or `git config greengate.releaseBranch <branch>` (or `any`) \
                 when releases are cut elsewhere",
                short(&commit)
            )
        }
    };
    let next: Vec<&str> = next.iter().map(String::as_str).collect();
    Err(Box::new(refuse(report, &why, &next)))
}

/// `amont land --tag <name> --dry-run`: steps 1 and 2 only. Nothing is read
/// from the network and nothing is pushed, so the verdict is `would-land`.
fn dry_run_tag(name: &str) -> (Report, &'static str) {
    match resolve_tag(name) {
        Ok((report, _, _)) => (report, "would-land"),
        Err(refused) => (*refused, "refused"),
    }
}

pub(crate) fn land_tag(name: &str, pin: Option<&str>) -> Report {
    let settings = crate::config::Settings::default();
    let budget = crate::hooks::common::network_probe_budget(&settings);
    let (mut report, url, oid) = match resolve_tag(name) {
        Ok(resolved) => resolved,
        Err(refused) => return *refused,
    };
    let (dst, remote) = (report.dst.clone(), report.remote.clone());
    if let Some(judged) = pin {
        if let Some(refusal) = head_moved(&report, judged, &oid) {
            return refusal;
        }
    }
    match read_ref(&url, &dst, budget) {
        Seen::Tip(t) if t.is_empty() => {}
        Seen::Tip(t) => {
            report.remote_before = t.clone();
            return refuse(
                report,
                &format!("{dst} already exists on {remote}; a tag is never moved"),
                &[&format!("git ls-remote {remote} {dst}")],
            );
        }
        Seen::Unreachable => {
            report.status = Status::Unreachable;
            eprintln!("{BIN}: land: could not read {dst} from {remote}");
            report.next = vec![format!("git ls-remote {remote} {dst}")];
            return report;
        }
    }
    report = match prestage(&dst, &oid, &dst, "", (&remote, &url)).into_report(report) {
        ControlFlow::Continue(report) => report,
        ControlFlow::Break(stopped) => return *stopped,
    };
    let land_env = format!("{oid} {ZEROS}");
    let run = push(&url, &dst, &dst, None, &land_env);
    match run.outcome {
        PushOutcome::Done => {}
        PushOutcome::Signal(sig) => {
            report.status = Status::Interrupted(sig);
            return report;
        }
        PushOutcome::Failed => {
            report.status = status_of_failed_push(&run.stderr);
            if run.seen.contains(LAND_EVIDENCE_MISSING) {
                // A rehearsal tests HEAD, never the tagged commit's release
                // audits: land the tag again, which runs them first.
                report.next = vec![format!("{BIN} land --tag {name}")];
            }
            return report;
        }
    }
    let mut observed = Seen::Unreachable;
    for i in 0..=REREADS {
        if i > 0 {
            std::thread::sleep(crate::clock::scaled(REREAD_PAUSE));
        }
        observed = read_ref(&url, &dst, budget);
        if matches!(&observed, Seen::Tip(t) if *t == oid) {
            break;
        }
    }
    match observed {
        Seen::Tip(t) if t == oid => {
            report.remote_after = t;
            report.status = Status::Landed;
        }
        Seen::Tip(t) => {
            report.remote_after = t;
            report.status = Status::NotObserved;
            report.next = vec![format!("git ls-remote {remote} {dst}")];
        }
        Seen::Unreachable => {
            report.status = Status::Unverified;
            report.next = vec![format!("git ls-remote {remote} {dst}")];
        }
    }
    report
}

/// `--dry-run`: steps 1 and 2 of a land and nothing else. No network, no push,
/// no ref written, no receipt.
fn dry_run_branch() -> (Report, &'static str) {
    match resolve() {
        Ok((Resolved { remote, .. }, mut report)) => {
            report.pushed = git::stdout(&["rev-parse", "HEAD"]).unwrap_or_default();
            match crate::land_base::check(&remote, &report.pushed, crate::land_base::How::DryRun) {
                crate::land_base::Outcome::Go(facts) => {
                    say_accepted(&facts, Launch::DryRun);
                    report.base = Some(facts);
                    (report, "would-land")
                }
                crate::land_base::Outcome::Behind(facts) => {
                    (refuse_behind(report, facts, Launch::DryRun), "refused")
                }
            }
        }
        Err(refused) => (*refused, "refused"),
    }
}

/// A dry run's talk, branch or tag alike: `next`, then the headline.
fn say_dry_run(report: &Report, verdict: &str) {
    for line in &report.next {
        eprintln!("    {line}");
    }
    eprintln!(
        "{}",
        verdict_word(verdict, "", &report.pushed, shown_ref(report))
    );
}

/// A dry run's document: the same fields for a branch and a tag.
fn dry_run_json(report: &Report, verdict: &str, mode: Mode) -> String {
    let dir = receipt_dir()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut fields = vec![
        json::string_field("branch", &report.branch),
        json::string_field("remote", &report.remote),
        json::string_field("push_url", &report.push_url),
        json::string_field("pushed", &report.pushed),
        json::string_field("dst", &report.dst),
        json::string_field("ref", &report.dst),
        json::bool_field("retried", false),
        json::string_field("status", verdict),
        json::string_field("receipt_dir", &dir),
        json::bool_field("lease", mode == Mode::Force),
    ];
    fields.extend(report.base_fields());
    if !report.next.is_empty() {
        fields.push(json::string_array_field("next", &report.next));
    }
    json::object(&fields)
}

pub(crate) fn now_nanos() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_nanos()).ok())
        .unwrap_or(0)
}

/// `<git-dir>/amont/land`, absolute and per worktree.
pub(crate) fn receipt_dir() -> Option<PathBuf> {
    git::stdout(&["rev-parse", "--absolute-git-dir"])
        .map(|d| PathBuf::from(d).join(crate::names::STATE_DIR).join("land"))
}

/// What a detached land adds to its receipt.
#[derive(Debug, Clone)]
pub(crate) struct Meta {
    /// The sha the launcher judged, the only one the worker pushes.
    pub(crate) judged: String,
    pub(crate) log: String,
    pub(crate) worker_pid: Option<u32>,
    /// The flags the land was launched with, for a rerun.
    pub(crate) flags: Vec<String>,
}

/// The receipt's JSON: `word` is its status (`running` while a worker has it).
pub(crate) fn receipt_body(
    report: &Report,
    word: &str,
    exit: Option<i32>,
    (started, ended): (i64, Option<i64>),
    meta: Option<&Meta>,
) -> String {
    let mut fields = vec![json::int_field("started", started)];
    if let Some(ended) = ended {
        fields.push(json::int_field("ended", ended));
    }
    fields.extend([
        json::string_field("branch", &report.branch),
        json::string_field("remote", &report.remote),
        json::string_field("push_url", &report.push_url),
        json::string_field("dst", &report.dst),
        json::string_field("pushed", &report.pushed),
        json::bool_field("retried", report.retried),
        json::string_field("status", word),
        json::string_field("remote_before", &report.remote_before),
        json::string_field("remote_after", &report.remote_after),
        format!(
            "\"gates\":{}",
            json::object(&[
                json::string_array_field("owed", &report.gates_owed),
                json::string_field("prestage", report.prestage.as_str()),
                unpassed_field(&report.gates_unpassed),
            ])
        ),
    ]);
    if let Some(code) = exit {
        fields.push(json::int_field("exit", i64::from(code)));
    }
    if let Some(meta) = meta {
        fields.push(json::string_field("judged", &meta.judged));
        fields.push(json::string_field("log", &meta.log));
        if let Some(pid) = meta.worker_pid {
            fields.push(json::int_field("worker_pid", i64::from(pid)));
        }
        fields.push(json::string_array_field("flags", &meta.flags));
    }
    json::object(&fields)
}

/// Write `body` to `<path>.tmp`, then rename it over `path`: a reader sees the
/// old receipt or the new one, never half of either.
pub(crate) fn write_atomic(path: &std::path::Path, body: &str) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, format!("{body}\n"))?;
    std::fs::rename(&tmp, path)
}

/// The receipt is the evidence of what a land pushed, independent of the
/// tracking ref. One per land that got past resolving the branch, written with
/// the final status. A receipt that cannot be written is a warning, never a
/// change of exit code.
fn write_receipt(report: &Report, started: i64, ended: i64) {
    if report.branch.is_empty() && report.dst.is_empty() {
        return;
    }
    let Some(dir) = receipt_dir() else {
        eprintln!("{BIN}: land: could not find the git directory; no landing receipt written");
        return;
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!(
            "{BIN}: land: could not write a landing receipt in {}: {e}",
            dir.display()
        );
        return;
    }
    prune_receipts(&dir);
    let path = dir.join(format!("{started}-{}.json", std::process::id()));
    let body = receipt_body(
        report,
        report.status.as_str(),
        Some(report.status.code()),
        (started, Some(ended)),
        None,
    );
    if let Err(e) = write_atomic(&path, &body) {
        eprintln!(
            "{BIN}: land: could not write the landing receipt {}: {e}",
            path.display()
        );
    }
}

/// Whether a worker still holds `receipt`'s lock.
pub(crate) fn lock_held(receipt: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        let mut lock = receipt.as_os_str().to_owned();
        lock.push(".lock");
        match std::fs::File::open(&lock) {
            Ok(file) => !crate::fdlock::try_exclusive(&file),
            Err(_) => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = receipt;
        false
    }
}

/// Deletes receipts older than [`RECEIPT_KEEP`], each with its log, lock and
/// leftover temp file. A receipt whose lock is held belongs to a live worker
/// and is never pruned.
pub(crate) fn prune_receipts(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map_or(true, |e| e != "json") {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > RECEIPT_KEEP);
        if !old || lock_held(&path) {
            continue;
        }
        let mut lock = path.as_os_str().to_owned();
        lock.push(".lock");
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        for doomed in [
            path.clone(),
            path.with_extension("log"),
            PathBuf::from(lock),
            PathBuf::from(tmp),
        ] {
            match std::fs::remove_file(&doomed) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => eprintln!(
                    "{BIN}: land: could not delete the old receipt file {}: {e}",
                    doomed.display()
                ),
            }
        }
    }
}

fn is_protected(branch: &str) -> bool {
    matches!(branch, "main" | "master")
}

/// A push to a URL updates no tracking ref, so after a verified landing the
/// local view of the remote is moved to what was just proven. The landing
/// already happened, so a failure here is a warning, not an exit code.
fn move_tracking_ref(remote: &str, rb: &str, sha: &str) {
    let tracking = format!("refs/remotes/{remote}/{rb}");
    if !git::succeeds(&["update-ref", &tracking, sha]) {
        eprintln!(
            "{BIN}: land: landed, but could not move {tracking} to {}",
            short(sha)
        );
    }
}

/// The first landing of a branch with no upstream sets one.
fn set_upstream(remote: &str, rb: &str) {
    let upstream = format!("{remote}/{rb}");
    if !git::succeeds(&["branch", "--set-upstream-to", &upstream]) {
        eprintln!("{BIN}: land: landed, but could not set the upstream to {upstream}");
    }
}

enum PushOutcome {
    Done,
    Failed,
    Signal(i32),
}

struct PushRun {
    outcome: PushOutcome,
    /// stderr alone, for classification.
    stderr: String,
    /// stdout and stderr, for finding the hook's `push again`.
    seen: String,
}

/// `git push <url> <sha>:refs/heads/<rb>` with the pre-push hooks running.
///
/// An explicit sha, so the commit that is verified is the commit that was
/// pushed even if HEAD moves underneath. Both of the child's streams are
/// copied to OUR stderr as they arrive, in chunks rather than lines so git's
/// `\r` progress still moves, and a copy is kept for classification; stdout
/// of the process stays free for `--json`. No overall deadline: the
/// pre-push hook runs the whole gate, which takes minutes. Without a
/// terminal the push gets the no-prompt environment, which bounds the
/// network legs only: a custom ssh command, a credential helper or an
/// established session can still stall, and Ctrl-C is the answer.
fn push(url: &str, src: &str, dst: &str, lease: Option<&str>, land_env: &str) -> PushRun {
    let mut cmd = Command::new("git");
    // What the pre-stage ran against, for the hook of THIS push (ADR-0018).
    cmd.env(crate::rehearsal::LAND_ENV, land_env);
    // Land's own version, for the hook's refusal of a stale stamp (f40).
    cmd.env(
        crate::rehearsal::LAND_VERSION_ENV,
        env!("CARGO_PKG_VERSION"),
    );
    if !std::io::stdin().is_terminal() {
        let (pre, env) = git::remote_env(git::configured_ssh());
        cmd.args(pre).envs(env);
    }
    cmd.arg("push");
    if let Some(old) = lease {
        cmd.arg(format!("--force-with-lease={dst}:{old}"));
    }
    cmd.arg(url)
        .arg(format!("{src}:{dst}"))
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let why = format!("could not run git push: {e}\n");
            eprint!("{BIN}: land: {why}");
            return PushRun {
                outcome: PushOutcome::Failed,
                stderr: why.clone(),
                seen: why,
            };
        }
    };
    let tee = |mut from: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            let mut buf = [0u8; 4096];
            let mut err = std::io::stderr();
            while let Ok(n) = from.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let _ = err.write_all(&buf[..n]);
                let _ = err.flush();
                kept.extend_from_slice(&buf[..n]);
            }
            String::from_utf8_lossy(&kept).into_owned()
        })
    };
    let out_thread = child.stdout.take().map(|s| tee(Box::new(s)));
    let err_thread = child.stderr.take().map(|s| tee(Box::new(s)));
    let status = child.wait();
    let out = out_thread.and_then(|t| t.join().ok()).unwrap_or_default();
    let err = err_thread.and_then(|t| t.join().ok()).unwrap_or_default();
    let outcome = match status {
        Ok(s) if s.success() => PushOutcome::Done,
        Ok(s) => match signal_of(&s) {
            Some(sig) => PushOutcome::Signal(sig),
            None => PushOutcome::Failed,
        },
        Err(_) => PushOutcome::Failed,
    };
    PushRun {
        outcome,
        seen: format!("{out}{err}"),
        stderr: err,
    }
}

#[cfg(test)]
mod tests {

    fn parsed(args: &[&str]) -> Result<super::Options, String> {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        super::parse_options(&args)
    }

    #[test]
    fn wait_takes_its_cap_and_json_and_nothing_else() {
        assert_eq!(
            parsed(&["--wait", "r", "--max-wait", "60", "--json"])
                .unwrap()
                .max_wait,
            Some(60)
        );
        assert_eq!(
            parsed(&["--wait", "r", "--max-wait=0"]).unwrap().max_wait,
            Some(0)
        );
        assert!(parsed(&["--wait", "r", "--max-wait", "570"]).is_ok());
        for bad in ["571", "x", "-1"] {
            assert!(
                parsed(&["--wait", "r", "--max-wait", bad]).is_err(),
                "{bad}"
            );
        }
        assert!(parsed(&["--max-wait", "5"])
            .err()
            .unwrap_or_default()
            .contains("--wait"));
        assert!(parsed(&["--wait", "r", "--force"]).is_err());
    }

    /// The dispatcher's allowlist reads `SWITCHES` and `VALUED`: each must
    /// be a flag `parse_options` takes, and only `--tag`, `--wait` and
    /// `--max-wait` take their value inline.
    #[test]
    fn each_listed_flag_is_parsed_by_land() {
        for flag in super::SWITCHES {
            let args: &[&str] = match *flag {
                "--worker" => &["--worker", "--receipt", "r", "--lock-fd", "3"],
                flag => &[flag],
            };
            assert!(parsed(args).is_ok(), "land refused its own {flag}");
        }
        for flag in super::VALUED {
            let value = match *flag {
                "--lock-fd" => "3",
                "--max-wait" => "5",
                _ => "v",
            };
            let args: &[&str] = if *flag == "--max-wait" {
                &["--wait", "r", flag, value]
            } else {
                &[flag, value]
            };
            assert!(parsed(args).is_ok(), "land refused its own {flag}");
        }
        assert!(parsed(&["--tag=v1"]).is_ok());
        assert!(parsed(&["--wait=w"]).is_ok());
        assert!(parsed(&["--wait=w", "--max-wait=5"]).is_ok());
        for word in ["--receipt=x", "--lock-fd=3", "--force=1", "--bogus", "-f"] {
            let why = parsed(&[word]).err().unwrap_or_default();
            assert!(why.starts_with("unknown argument"), "{word}: {why}");
        }
    }

    /// An ask-back ends on where to answer and the same land to run again,
    /// whole: `tail -n1` reads the command, a tag included.
    #[test]
    fn the_answer_line_names_the_file_and_the_same_land() {
        let line = super::answer_line("greengate land");
        assert_eq!(
            line,
            "answer in .greengate/test-selection.md, then run: greengate land"
        );
        assert!(line.chars().count() <= 80, "{line}");
        let tag = format!("greengate land --tag v{}", "9".repeat(90));
        let line = super::answer_line(&tag);
        assert!(line.ends_with(&tag), "never cut: {line}");
        assert!(!line.contains('\n'), "never wrapped: {line}");
        assert_eq!(super::again_for("refs/heads/feat/x"), "greengate land");
        assert_eq!(
            super::again_for("refs/tags/v1;false"),
            "greengate land --tag 'v1;false'"
        );
        assert_eq!(super::Status::AnswerNeeded.code(), 5);
        assert_eq!(super::Status::AnswerNeeded.as_str(), "answer-needed");
    }

    /// A credential in the push URL never reaches `land --json`.
    #[test]
    fn a_push_url_is_reported_without_its_credentials() {
        let r = super::redact_url;
        assert_eq!(
            r("https://x:tok@github.com/o/r.git"),
            "https://***@github.com/o/r.git"
        );
        assert_eq!(
            r("https://tok@github.com/o/r.git"),
            "https://***@github.com/o/r.git"
        );
        assert_eq!(r("ssh://git:pw@host/o/r"), "ssh://git:***@host/o/r");
        assert_eq!(
            r("ssh://git@github.com/o/r.git"),
            "ssh://git@github.com/o/r.git"
        );
        assert_eq!(r("git@github.com:o/r.git"), "git@github.com:o/r.git");
        assert_eq!(
            r("https://github.com/o/r.git"),
            "https://github.com/o/r.git"
        );
        assert_eq!(r("/tmp/bare.git"), "/tmp/bare.git");
    }
    use super::*;

    #[test]
    fn exit_codes_keep_usage_apart_from_the_lost_ref() {
        assert_eq!(Status::Landed.code(), 0);
        assert_eq!(Status::Refused.code(), 1);
        assert_eq!(Status::Usage.code(), 2);
        assert_eq!(Status::Unreachable.code(), 3);
        assert_eq!(Status::Unverified.code(), 3);
        assert_eq!(Status::NotObserved.code(), 4);
        assert_eq!(Status::Interrupted(2).code(), 130);
    }

    #[test]
    fn every_status_has_its_own_word() {
        let all = [
            Status::Landed,
            Status::Refused,
            Status::Usage,
            Status::Unreachable,
            Status::Unverified,
            Status::NotObserved,
            Status::Interrupted(15),
        ];
        let words: std::collections::HashSet<_> = all.iter().map(|s| s.as_str()).collect();
        assert_eq!(words.len(), all.len());
    }

    #[test]
    fn the_verdict_fits_eighty_columns_for_any_branch() {
        let long = "feature/".to_string() + &"x".repeat(120);
        for status in [Status::Landed, Status::NotObserved, Status::Unverified] {
            let line = verdict(status, "0123456789abcdef", "fedcba9876543210", &long);
            assert!(line.chars().count() <= 80, "{line}");
            assert!(line.contains('…'), "{line}");
            assert!(line.starts_with(status.as_str()));
        }
    }

    #[test]
    fn a_short_branch_is_shown_whole_and_a_new_ref_has_a_placeholder() {
        let line = verdict(Status::Landed, "", "fedcba9876543210", "feat/x");
        assert_eq!(line, "landed -------..fedcba9 feat/x");
    }

    #[test]
    fn the_verdict_is_plain_text() {
        let line = verdict(Status::Refused, "a", "b", "feat/ünï");
        assert!(!line.contains('\u{1b}'));
    }

    #[test]
    fn truncation_keeps_both_ends() {
        assert_eq!(truncate_middle("abcdefghij", 5), "ab…ij");
        assert_eq!(truncate_middle("abc", 5), "abc");
        assert_eq!(truncate_middle("abcdefghij", 1), "…");
    }

    #[test]
    fn the_tip_is_the_first_field_and_absence_is_empty() {
        assert_eq!(parse_tip("abc123\trefs/heads/x\n"), "abc123");
        assert_eq!(parse_tip(""), "");
    }

    #[test]
    fn json_carries_every_field_the_contract_names() {
        let mut r = Report::new(Status::NotObserved);
        r.branch = "feat/x".into();
        r.retried = true;
        let j = r.json();
        for key in [
            "branch",
            "remote",
            "push_url",
            "pushed",
            "remote_before",
            "remote_after",
            "retried",
            "status",
        ] {
            assert!(j.contains(&format!("\"{key}\"")), "{key} missing in {j}");
        }
        assert!(j.contains("\"status\":\"not-observed\""), "{j}");
        assert!(j.contains("\"retried\":true"), "{j}");
        assert!(usage_json().contains("\"status\":\"usage\""));
        // f34: always emitted, empty when nothing went unpassed.
        assert!(j.contains("\"unpassed\":[]"), "{j}");
    }

    /// f34: each owed gate that did not pass is named, in JSON (escaped)
    /// and in the receipt, inside `gates`.
    #[test]
    fn unpassed_gates_are_in_the_json_and_the_receipt() {
        use crate::land_outcomes::UnpassedOutcome;
        let mut r = Report::new(Status::Landed);
        r.gates_owed = vec!["pre-push-a".into(), "pre-push-\"b".into()];
        r.gates_unpassed = vec![
            crate::land_outcomes::Unpassed::new("pre-push-a", UnpassedOutcome::Deferred),
            crate::land_outcomes::Unpassed::new("pre-push-\"b", UnpassedOutcome::Failed),
        ];
        let want = "\"unpassed\":[{\"gate\":\"pre-push-a\",\"outcome\":\"deferred\"},\
                    {\"gate\":\"pre-push-\\\"b\",\"outcome\":\"failed\"}]";
        let j = r.json();
        assert!(j.contains(want), "{j}");
        let parsed = crate::json_read::parse(&j).expect("valid JSON");
        assert!(parsed.get("gates").is_some(), "{j}");
        let receipt = receipt_body(&r, "landed", Some(0), (1, Some(2)), None);
        assert!(receipt.contains(want), "{receipt}");
        crate::json_read::parse(&receipt).expect("valid receipt JSON");
    }

    /// f34: one plain line per gate that did not pass; several `unknown`
    /// fold into one summary line, capped at five names.
    #[test]
    fn unpassed_lines_name_each_gate_or_summarise_unknowns() {
        use crate::land_outcomes::Unpassed;
        use crate::land_outcomes::UnpassedOutcome::{Deferred, Failed, Unknown};
        assert!(unpassed_lines(&[]).is_empty());
        assert_eq!(
            unpassed_lines(&[Unpassed::new("a", Deferred), Unpassed::new("b", Failed)]),
            vec![
                "gate a did not pass (deferred)".to_string(),
                "gate b did not pass (failed)".to_string()
            ]
        );
        // One unknown among others is named on its own line.
        assert_eq!(
            unpassed_lines(&[Unpassed::new("a", Unknown), Unpassed::new("b", Failed)]).len(),
            2
        );
        assert_eq!(
            unpassed_lines(&[Unpassed::new("a", Unknown)]),
            vec!["gate a did not pass (unknown)".to_string()]
        );
        let many: Vec<_> = ["a", "b", "c", "d", "e", "f", "g"]
            .iter()
            .map(|g| Unpassed::new(*g, Unknown))
            .collect();
        assert_eq!(
            unpassed_lines(&many),
            vec!["gates a, b, c, d, e (+2 more) did not pass (unknown)".to_string()]
        );
        assert_eq!(
            unpassed_lines(&many[..2]),
            vec!["gates a, b did not pass (unknown)".to_string()]
        );
        // A control character in a name cannot start a line of its own.
        let line = &unpassed_lines(&[Unpassed::new("x\ny", Failed)])[0];
        assert!(!line.contains('\n'), "{line}");
        assert!(line.contains("x\\ny"), "{line}");
        // Nor can a bidi override reorder what the line shows.
        let line = &unpassed_lines(&[Unpassed::new("x\u{202E}y", Failed)])[0];
        assert!(!line.contains('\u{202E}'), "{line}");
        assert!(line.contains("x\\u{202e}y"), "{line}");
        // And the line and paragraph separators and the tag block.
        let line = &unpassed_lines(&[Unpassed::new("x\u{2028}y\u{E0041}", Failed)])[0];
        assert!(
            !line.contains('\u{2028}') && !line.contains('\u{E0041}'),
            "{line}"
        );
        assert!(line.contains("x\\u{2028}y\\u{e0041}"), "{line}");
    }
}
