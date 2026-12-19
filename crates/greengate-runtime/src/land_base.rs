//! The base check of `land` (ADR-0029): a branch whose base is not an
//! ancestor of HEAD is refused before any gate runs.
//!
//! The base is the first of `<remote>/HEAD`, `<remote>/main` and
//! `<remote>/master` that exists. The real land fetches it first and skips the
//! check, with one stderr line, when it cannot (no base, a failed or slow
//! fetch). The dry run never fetches and writes no ref.
//!
//! [`base_verdict`] is the pure part: it reads the answers git gave and says
//! up to date, skipped or behind, with the conflicted paths and the advisory
//! `carry` fact. Everything that runs git, under a deadline, is around it.

use crate::land::{shell_word, Report, Status};
use crate::names::{BIN, STATE_DIR};
use std::io::Write;
use std::process::Command;
use std::time::{Duration, Instant};

/// The files whose change on the base voids a review's carry across a rebase:
/// the rule files of ADR-0059, as greenbelay's `reviewed-by-patch` key reads them.
const RULE_PATHS: &[&str] = &["AGENTS.md", "CLAUDE.md", ".adr.yaml", ".adr", ".claude"];

/// Plans are left out of the branch patch, as the hook leaves them out.
const PLAN_PATHSPEC: &str = ":!docs/plans";

/// The most conflicted paths stderr names before `and N more`.
const CONFLICTS_SHOWN: usize = 5;

/// The real land gives the facts after the ancestry check this long, and the
/// ancestry check itself the same.
const CARRY_WINDOW: Duration = Duration::from_secs(10);

/// The whole dry-run check shares this deadline: the guard gives the process
/// three seconds in all, and JSON still has to be emitted.
const DRY_RUN_WINDOW: Duration = Duration::from_secs(2);

/// How long a fetch runs before `fetching <base>` is printed.
const FETCH_NOTICE_AFTER: Duration = Duration::from_secs(1);

/// The most one git answer may hold: a diff past it is not read.
const MAX_ANSWER_BYTES: usize = 64 * 1024 * 1024;

/// Whether the review is expected to carry across the rebase. Advisory:
/// greenbelay's hook is the judge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Carry {
    Yes,
    /// The files whose change voids it; empty when only the patch differs.
    No(Vec<String>),
    Unknown,
}

impl Carry {
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Carry::Yes => "yes",
            Carry::No(_) => "no",
            Carry::Unknown => "unknown",
        }
    }

    pub(crate) fn files(&self) -> &[String] {
        match self {
            Carry::No(files) => files,
            Carry::Yes | Carry::Unknown => &[],
        }
    }
}

/// What the base check learned, as the report carries it.
#[derive(Debug, Clone)]
pub(crate) struct BaseFacts {
    /// `origin/main`, never a `refs/remotes/...` name; empty when there is none.
    pub(crate) base: String,
    /// Commits of the base HEAD lacks; `None` when the check was skipped, or
    /// git could not count them.
    pub(crate) behind: Option<u64>,
    pub(crate) conflicts: Vec<String>,
    pub(crate) carry: Carry,
    /// Why the check did not run.
    pub(crate) skipped: Option<String>,
}

impl BaseFacts {
    fn skipped(base: &str, why: String) -> Self {
        BaseFacts {
            base: base.to_string(),
            behind: None,
            conflicts: Vec::new(),
            carry: Carry::Unknown,
            skipped: Some(why),
        }
    }

    fn up_to_date(base: &str) -> Self {
        BaseFacts {
            base: base.to_string(),
            behind: Some(0),
            conflicts: Vec::new(),
            carry: Carry::Yes,
            skipped: None,
        }
    }

    /// The JSON fields every land document carries once the check ran.
    pub(crate) fn json_fields(&self) -> Vec<String> {
        use crate::json;
        let behind = self.behind.map(|n| i64::try_from(n).unwrap_or(i64::MAX));
        let mut fields = vec![
            json::string_field("base", &self.base),
            json::opt_int_field("behind", behind),
            json::string_array_field("conflicts", &self.conflicts),
            json::string_field("carry", self.carry.word()),
            json::string_array_field("carry_files", self.carry.files()),
        ];
        match &self.skipped {
            Some(why) => {
                fields.push(json::string_field("base_check", "skipped"));
                fields.push(json::string_field("base_check_reason", why));
            }
            None => fields.push(json::string_field("base_check", "done")),
        }
        fields
    }
}

/// What git answered, one field per question. `None` is a question that was
/// not asked or got no answer in time.
#[derive(Debug, Default, Clone)]
pub(crate) struct Answers {
    /// Exit code of `merge-base --is-ancestor <base> HEAD`.
    pub(crate) ancestor: Option<i32>,
    /// `rev-list --count HEAD..<base>`.
    pub(crate) behind: Option<u64>,
    /// Exit code and stdout of `merge-tree --write-tree --name-only -z`.
    pub(crate) merge_tree: Option<(i32, Vec<u8>)>,
    /// `git patch-id --verbatim` of the branch patch as it would be after the
    /// rebase (base to merged tree) and as it is (merge-base to HEAD).
    pub(crate) patch_ids: Option<(String, String)>,
    /// The rule paths changed between the merge-base and the base.
    pub(crate) rule_paths_moved: Option<Vec<String>>,
    /// The paths both the base and the branch changed since the merge-base.
    pub(crate) shared_paths: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    UpToDate,
    Skipped(String),
    Behind {
        behind: Option<u64>,
        conflicts: Vec<String>,
        carry: Carry,
        /// `merge-tree --write-tree` does not exist (git before 2.38).
        git_too_old: bool,
    },
}

/// The tree and the conflicted paths `merge-tree --write-tree --name-only -z`
/// printed: the first NUL-terminated field is the tree, the rest are paths.
pub(crate) fn parse_merge_tree(out: &[u8]) -> (Option<String>, Vec<String>) {
    let mut fields = out
        .split(|&b| b == 0)
        .filter(|f| !f.is_empty())
        .map(|f| String::from_utf8_lossy(f).into_owned());
    let tree = fields.next();
    let mut paths: Vec<String> = Vec::new();
    for path in fields {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    (tree, paths)
}

/// What the answers say. Pure: no git, no clock.
pub(crate) fn base_verdict(answers: &Answers) -> Verdict {
    match answers.ancestor {
        Some(0) => return Verdict::UpToDate,
        Some(1) => {}
        Some(code) => return Verdict::Skipped(format!("git merge-base exited {code}")),
        None => return Verdict::Skipped("git did not answer in time".to_string()),
    }
    let behind = answers.behind;
    let (conflicts, carry, git_too_old) = match &answers.merge_tree {
        None => (Vec::new(), Carry::Unknown, false),
        Some((0, _)) => (Vec::new(), carry_of(answers), false),
        Some((1, out)) => (parse_merge_tree(out).1, Carry::Unknown, false),
        Some((129, _)) => (Vec::new(), Carry::Unknown, true),
        Some(_) => (Vec::new(), Carry::Unknown, false),
    };
    Verdict::Behind {
        behind,
        conflicts,
        carry,
        git_too_old,
    }
}

/// `yes` when the patch is the same after the rebase and no rule file moved.
fn carry_of(answers: &Answers) -> Carry {
    let (Some((after, before)), Some(rules)) = (&answers.patch_ids, &answers.rule_paths_moved)
    else {
        return Carry::Unknown;
    };
    let mut files = rules.clone();
    if after != before {
        let Some(shared) = &answers.shared_paths else {
            return Carry::Unknown;
        };
        for path in shared {
            if !files.contains(path) {
                files.push(path.clone());
            }
        }
        return Carry::No(files);
    }
    if files.is_empty() {
        Carry::Yes
    } else {
        Carry::No(files)
    }
}

/// Which land asks.
#[derive(Debug, Clone, Copy)]
pub(crate) enum How {
    /// The real land: fetches, with `budget` seconds (0 = none) for the fetch.
    Real { budget: u64, quiet: bool },
    /// The dry run: reads what is there, within one short deadline.
    DryRun,
}

pub(crate) enum Outcome {
    /// The land goes on; the facts say whether the check ran.
    Go(BaseFacts),
    Behind(BaseFacts),
}

/// The base: where it is locally, and how it reads.
struct Base {
    display: String,
    refname: String,
    branch: String,
}

enum Ran {
    Exited(i32, Vec<u8>),
    TimedOut,
    Failed,
}

fn run_git(args: &[&str], stdin: Option<&[u8]>, deadline: Instant) -> Ran {
    run_git_with(args, &[], stdin, deadline)
}

#[cfg(unix)]
fn run_git_with(
    args: &[&str],
    env: &[(&str, &str)],
    stdin: Option<&[u8]>,
    deadline: Instant,
) -> Ran {
    use crate::bounded_child::{run, ChildRead, Limits, Stdin};
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Ran::TimedOut;
    }
    let mut cmd = Command::new("git");
    cmd.args(args).envs(env.iter().copied());
    let limits = Limits {
        deadline: remaining,
        max_stream_bytes: MAX_ANSWER_BYTES,
    };
    match run(&mut cmd, stdin.map_or(Stdin::Null, Stdin::Bytes), limits) {
        Ok(ChildRead::Exited { status, captured }) => status
            .code()
            .map_or(Ran::Failed, |code| Ran::Exited(code, captured.stdout)),
        Ok(ChildRead::TimedOut(_)) => Ran::TimedOut,
        Ok(ChildRead::Overflowed(_)) | Err(_) => Ran::Failed,
    }
}

#[cfg(not(unix))]
fn run_git_with(
    args: &[&str],
    env: &[(&str, &str)],
    stdin: Option<&[u8]>,
    deadline: Instant,
) -> Ran {
    use std::io::Read;
    use std::process::Stdio;
    if deadline <= Instant::now() {
        return Ran::TimedOut;
    }
    let mut cmd = Command::new("git");
    cmd.args(args)
        .envs(env.iter().copied())
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else {
        return Ran::Failed;
    };
    if let (Some(bytes), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let bytes = bytes.to_vec();
        std::thread::spawn(move || {
            let written = pipe.write_all(&bytes);
            drop(written);
        });
    }
    let (tx, rx) = std::sync::mpsc::channel();
    if let Some(mut out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = out.read_to_end(&mut bytes);
            drop(read);
            let sent = tx.send(bytes);
            drop(sent);
        });
    }
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = rx
                    .recv_timeout(Duration::from_secs(2))
                    .ok()
                    .unwrap_or_default();
                return status.code().map_or(Ran::Failed, |c| Ran::Exited(c, out));
            }
            Ok(None) => {}
            Err(_) => return Ran::Failed,
        }
        if Instant::now() >= deadline {
            let killed = child.kill();
            drop(killed);
            let reaped = child.wait();
            drop(reaped);
            return Ran::TimedOut;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn exit_of(ran: Ran) -> Option<(i32, Vec<u8>)> {
    match ran {
        Ran::Exited(code, out) => Some((code, out)),
        Ran::TimedOut | Ran::Failed => None,
    }
}

/// stdout of a git command that exited 0, trimmed.
fn text(args: &[&str], deadline: Instant) -> Option<String> {
    match exit_of(run_git(args, None, deadline))? {
        (0, out) => Some(String::from_utf8_lossy(&out).trim().to_string()),
        _ => None,
    }
}

/// The NUL-separated paths `git diff --name-only -z <args>` printed.
fn changed_paths(args: &[&str], deadline: Instant) -> Option<Vec<String>> {
    let mut argv = vec!["diff", "--name-only", "-z"];
    argv.extend_from_slice(args);
    match exit_of(run_git(&argv, None, deadline))? {
        (0, out) => Some(crate::git::split_nul_paths(&out)),
        _ => None,
    }
}

/// `git patch-id --verbatim` of `git diff --binary <from> <to> -- . :!docs/plans`:
/// the patch id, empty for an empty patch.
fn patch_id(from: &str, to: &str, deadline: Instant) -> Option<String> {
    let diff = ["diff", "--binary", from, to, "--", ".", PLAN_PATHSPEC];
    let (0, patch) = exit_of(run_git(&diff, None, deadline))? else {
        return None;
    };
    let (0, id) = exit_of(run_git(&["patch-id", "--verbatim"], Some(&patch), deadline))? else {
        return None;
    };
    let id = String::from_utf8_lossy(&id);
    Some(id.split_whitespace().next().unwrap_or("").to_string())
}

/// The first of `<remote>/HEAD`, `<remote>/main` and `<remote>/master` that exists.
fn find_base(remote: &str, deadline: Instant) -> Option<Base> {
    let prefix = format!("refs/remotes/{remote}/");
    for name in ["HEAD", "main", "master"] {
        let refname = format!("{prefix}{name}");
        let exists = matches!(
            exit_of(run_git(
                &["rev-parse", "--verify", "-q", &refname],
                None,
                deadline
            )),
            Some((0, _))
        );
        if !exists {
            continue;
        }
        let branch = if name == "HEAD" {
            let Some(target) = text(&["symbolic-ref", "-q", &refname], deadline) else {
                continue;
            };
            let Some(branch) = target.strip_prefix(&prefix) else {
                continue;
            };
            branch.to_string()
        } else {
            name.to_string()
        };
        return Some(Base {
            display: format!("{remote}/{branch}"),
            refname: format!("{prefix}{branch}"),
            branch,
        });
    }
    None
}

/// Fetches the base into its remote-tracking ref. `Err` is why it did not.
fn fetch_base(remote: &str, base: &Base, budget: u64, quiet: bool) -> Result<(), String> {
    let (pre, env) = crate::git::remote_env(crate::git::configured_ssh());
    let refspec = format!(
        "+refs/heads/{}:refs/remotes/{remote}/{}",
        base.branch, base.branch
    );
    let mut args: Vec<&str> = pre;
    args.extend_from_slice(&[
        "fetch",
        "--no-tags",
        "--no-write-fetch-head",
        "--quiet",
        remote,
        &refspec,
    ]);
    let seconds = if budget == 0 { 3600 } else { budget };
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let notice = (!quiet).then(|| {
        let (done, waiting) = std::sync::mpsc::channel::<()>();
        let line = format!("{BIN}: land: fetching {}", base.display);
        let thread = std::thread::spawn(move || {
            if waiting.recv_timeout(FETCH_NOTICE_AFTER)
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                eprintln!("{line}");
            }
        });
        (done, thread)
    });
    let ran = run_git_with(&args, &env, None, deadline);
    if let Some((done, thread)) = notice {
        // The notice thread already ended if it printed: nobody left to tell.
        let _ = done.send(());
        let joined = thread.join();
        drop(joined);
    }
    match ran {
        Ran::Exited(0, _) => Ok(()),
        Ran::Exited(code, _) => Err(format!("fetch of {remote} failed (exit {code})")),
        Ran::TimedOut => Err(format!("fetch of {remote} timed out after {seconds}s")),
        Ran::Failed => Err("git could not run the fetch".to_string()),
    }
}

fn skip_line(why: &str) {
    eprintln!("{BIN}: land: {why}; base check skipped");
}

/// The base check of a land of `head` to `remote`. Prints the skip lines; the
/// refusal's own lines are [`refuse_behind`]'s.
pub(crate) fn check(remote: &str, head: &str, how: How) -> Outcome {
    let window = |from: Instant| match how {
        How::Real { .. } => Instant::now() + crate::clock::scaled(CARRY_WINDOW),
        How::DryRun => from,
    };
    let shared = Instant::now() + DRY_RUN_WINDOW;
    let first = window(shared);

    let Some(base) = find_base(remote, first) else {
        eprintln!(
            "{BIN}: land: no base ({remote}/HEAD, {remote}/main, {remote}/master) to check \
             against; base check skipped"
        );
        return Outcome::Go(BaseFacts::skipped(
            "",
            format!("no base among {remote}/HEAD, {remote}/main, {remote}/master"),
        ));
    };
    if let How::Real { budget, quiet } = how {
        if let Err(why) = fetch_base(remote, &base, budget, quiet) {
            skip_line(&format!("base not refreshed: {why}"));
            return Outcome::Go(BaseFacts::skipped(
                &base.display,
                format!("base not refreshed: {why}"),
            ));
        }
    }

    let mut answers = Answers {
        ancestor: exit_of(run_git(
            &["merge-base", "--is-ancestor", &base.refname, head],
            None,
            first,
        ))
        .map(|(code, _)| code),
        ..Answers::default()
    };
    if answers.ancestor == Some(1) {
        gather_behind(&mut answers, &base.refname, head, window(shared));
    }
    match base_verdict(&answers) {
        Verdict::UpToDate => Outcome::Go(BaseFacts::up_to_date(&base.display)),
        Verdict::Skipped(why) => {
            skip_line(&format!("base check unfinished: {why}"));
            Outcome::Go(BaseFacts::skipped(&base.display, why))
        }
        Verdict::Behind {
            behind,
            conflicts,
            carry,
            git_too_old,
        } => {
            if git_too_old {
                let version =
                    text(&["--version"], window(shared)).unwrap_or_else(|| "this git".to_string());
                eprintln!("{BIN}: land: {version} is older than 2.38; conflicts and carry skipped");
            }
            Outcome::Behind(BaseFacts {
                base: base.display,
                behind,
                conflicts,
                carry,
                skipped: None,
            })
        }
    }
}

/// The answers a behind branch's refusal is made of.
fn gather_behind(answers: &mut Answers, base: &str, head: &str, deadline: Instant) {
    answers.behind = text(
        &["rev-list", "--count", &format!("{head}..{base}")],
        deadline,
    )
    .and_then(|n| n.parse().ok());
    answers.merge_tree = exit_of(run_git(
        &[
            "merge-tree",
            "--write-tree",
            "--name-only",
            "-z",
            "--no-messages",
            head,
            base,
        ],
        None,
        deadline,
    ));
    let Some((0, out)) = &answers.merge_tree else {
        return;
    };
    let (Some(merged), Some(merge_base)) = (
        parse_merge_tree(out).0,
        text(&["merge-base", base, head], deadline),
    ) else {
        return;
    };
    answers.patch_ids =
        patch_id(base, &merged, deadline).zip(patch_id(&merge_base, head, deadline));
    let mut rules = vec![&merge_base[..], base, "--"];
    rules.extend_from_slice(RULE_PATHS);
    answers.rule_paths_moved = changed_paths(&rules, deadline);
    if answers
        .patch_ids
        .as_ref()
        .is_some_and(|(after, before)| after != before)
    {
        answers.shared_paths = shared_paths(&merge_base, base, head, deadline);
    }
}

/// The paths changed on both sides since the merge-base, plans left out.
fn shared_paths(
    merge_base: &str,
    base: &str,
    head: &str,
    deadline: Instant,
) -> Option<Vec<String>> {
    let theirs = changed_paths(&[merge_base, base], deadline)?;
    let ours = changed_paths(&[merge_base, head], deadline)?;
    Some(
        theirs
            .into_iter()
            .filter(|path| ours.contains(path) && !path.starts_with("docs/plans/"))
            .collect(),
    )
}

/// The refusal of a branch behind its base: the lines on stderr, `next`, the
/// journal line, and the report that says so.
pub(crate) fn refuse_behind(mut report: Report, facts: BaseFacts, detach: bool) -> Report {
    let behind = facts.behind.map_or_else(
        || "behind".to_string(),
        |n| format!("{n} commit{} behind", if n == 1 { "" } else { "s" }),
    );
    eprintln!(
        "{BIN}: land: the branch is {behind} {}; a merge would refuse it",
        facts.base
    );
    if !facts.conflicts.is_empty() {
        let shown: Vec<String> = facts
            .conflicts
            .iter()
            .take(CONFLICTS_SHOWN)
            .map(|path| shell_word(path))
            .collect();
        let more = match facts.conflicts.len().saturating_sub(CONFLICTS_SHOWN) {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        eprintln!(
            "{BIN}: land: conflicts ({}): {}{more}",
            facts.conflicts.len(),
            shown.join(", ")
        );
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
    let mut land = format!("{BIN} land");
    if detach {
        land.push_str(" --detach");
    }
    land.push_str(" --force");
    report.status = Status::Refused;
    report.reason = "behind-base";
    report.next = vec![format!("git rebase {}", shell_word(&facts.base)), land];
    report.base = Some(facts);
    report
}

/// `<git-common-dir>/greengate/land-journal.jsonl`, one line per real refusal. A
/// write that fails is ignored: the journal never fails the land.
pub(crate) fn journal(report: &Report) {
    let Some(facts) = &report.base else {
        return;
    };
    let line = crate::json::object(&[
        crate::json::int_field("ts", now_seconds()),
        crate::json::string_field("branch", &report.branch),
        crate::json::string_field("base", &facts.base),
        crate::json::opt_int_field(
            "behind",
            facts.behind.map(|n| i64::try_from(n).unwrap_or(i64::MAX)),
        ),
        crate::json::string_field("carry", facts.carry.word()),
        crate::json::string_array_field("conflicts", &facts.conflicts),
        crate::json::string_field("reason", report.reason),
    ]);
    let Some(dir) =
        crate::git::stdout(&["rev-parse", "--path-format=absolute", "--git-common-dir"])
    else {
        return;
    };
    let dir = std::path::PathBuf::from(dir).join(STATE_DIR);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let opened = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("land-journal.jsonl"));
    if let Ok(mut file) = opened {
        let written = writeln!(file, "{line}");
        drop(written);
    }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn behind(merge_tree: Option<(i32, &[u8])>) -> Answers {
        Answers {
            ancestor: Some(1),
            behind: Some(3),
            merge_tree: merge_tree.map(|(code, out)| (code, out.to_vec())),
            ..Answers::default()
        }
    }

    fn clean(patches: (&str, &str), rules: &[&str], shared: &[&str]) -> Answers {
        let strings = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Answers {
            patch_ids: Some((patches.0.to_string(), patches.1.to_string())),
            rule_paths_moved: Some(strings(rules)),
            shared_paths: Some(strings(shared)),
            ..behind(Some((0, b"abc123\0")))
        }
    }

    fn facts(answers: &Answers) -> (Vec<String>, Carry, bool) {
        match base_verdict(answers) {
            Verdict::Behind {
                conflicts,
                carry,
                git_too_old,
                ..
            } => (conflicts, carry, git_too_old),
            other => panic!("not behind: {other:?}"),
        }
    }

    #[test]
    fn an_ancestor_base_is_up_to_date() {
        let answers = Answers {
            ancestor: Some(0),
            ..Answers::default()
        };
        assert_eq!(base_verdict(&answers), Verdict::UpToDate);
    }

    #[test]
    fn a_base_that_is_not_an_ancestor_is_behind() {
        assert!(matches!(
            base_verdict(&behind(None)),
            Verdict::Behind {
                behind: Some(3),
                ..
            }
        ));
    }

    #[test]
    fn an_ancestry_check_that_failed_skips_the_check() {
        for ancestor in [Some(128), None] {
            let answers = Answers {
                ancestor,
                ..Answers::default()
            };
            assert!(
                matches!(base_verdict(&answers), Verdict::Skipped(_)),
                "{ancestor:?}"
            );
        }
    }

    #[test]
    fn a_conflict_names_its_paths_and_leaves_carry_unknown() {
        let (conflicts, carry, old) = facts(&behind(Some((1, b"tree\0map.md\0docs/a.md\0"))));
        assert_eq!(conflicts, ["map.md", "docs/a.md"]);
        assert_eq!(carry, Carry::Unknown);
        assert!(!old);
    }

    #[test]
    fn a_path_with_a_space_is_one_path() {
        let (conflicts, _, _) = facts(&behind(Some((1, b"tree\0my notes.md\0"))));
        assert_eq!(conflicts, ["my notes.md"]);
    }

    #[test]
    fn a_path_named_twice_is_listed_once() {
        let (conflicts, _, _) = facts(&behind(Some((1, b"tree\0a.md\0a.md\0"))));
        assert_eq!(conflicts, ["a.md"]);
    }

    #[test]
    fn merge_tree_exit_129_is_a_git_that_is_too_old() {
        let (conflicts, carry, old) = facts(&behind(Some((129, b""))));
        assert!(conflicts.is_empty());
        assert_eq!(carry, Carry::Unknown);
        assert!(old);
    }

    #[test]
    fn a_merge_tree_that_failed_or_never_answered_leaves_carry_unknown() {
        for answers in [behind(None), behind(Some((128, b"")))] {
            let (conflicts, carry, old) = facts(&answers);
            assert!(conflicts.is_empty());
            assert_eq!(carry, Carry::Unknown);
            assert!(!old);
        }
    }

    #[test]
    fn equal_patches_and_no_rule_path_moved_carry() {
        let (conflicts, carry, _) = facts(&clean(("p1", "p1"), &[], &[]));
        assert!(conflicts.is_empty());
        assert_eq!(carry, Carry::Yes);
    }

    #[test]
    fn two_empty_patches_are_equal() {
        let (_, carry, _) = facts(&clean(("", ""), &[], &[]));
        assert_eq!(carry, Carry::Yes);
    }

    #[test]
    fn different_patches_do_not_carry_and_name_the_shared_files() {
        let (_, carry, _) = facts(&clean(("p1", "p2"), &[], &["map.md"]));
        assert_eq!(carry, Carry::No(vec!["map.md".to_string()]));
    }

    #[test]
    fn a_moved_rule_path_does_not_carry_and_is_named() {
        let (_, carry, _) = facts(&clean(("p1", "p1"), &["AGENTS.md", ".adr/packs/x"], &[]));
        assert_eq!(
            carry,
            Carry::No(vec!["AGENTS.md".to_string(), ".adr/packs/x".to_string()])
        );
    }

    #[test]
    fn a_missing_patch_id_or_rule_answer_leaves_carry_unknown() {
        let mut answers = clean(("p1", "p1"), &[], &[]);
        answers.patch_ids = None;
        assert_eq!(facts(&answers).1, Carry::Unknown);
        let mut answers = clean(("p1", "p1"), &[], &[]);
        answers.rule_paths_moved = None;
        assert_eq!(facts(&answers).1, Carry::Unknown);
        let mut answers = clean(("p1", "p2"), &[], &[]);
        answers.shared_paths = None;
        assert_eq!(facts(&answers).1, Carry::Unknown);
    }

    #[test]
    fn merge_tree_output_is_the_tree_then_the_paths() {
        let (tree, paths) = parse_merge_tree(b"deadbeef\0a b.md\0c.md\0");
        assert_eq!(tree.as_deref(), Some("deadbeef"));
        assert_eq!(paths, ["a b.md", "c.md"]);
        assert_eq!(parse_merge_tree(b""), (None, Vec::new()));
        assert_eq!(parse_merge_tree(b"deadbeef\0").1, Vec::<String>::new());
    }

    #[test]
    fn the_skipped_facts_say_unknown_and_null() {
        let facts = BaseFacts::skipped("origin/main", "why".to_string());
        let json = facts.json_fields().join(",");
        assert!(json.contains("\"behind\":null"), "{json}");
        assert!(json.contains("\"carry\":\"unknown\""), "{json}");
        assert!(json.contains("\"base_check\":\"skipped\""), "{json}");
        assert!(json.contains("\"base_check_reason\":\"why\""), "{json}");
    }
}
