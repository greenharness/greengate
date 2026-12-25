//! The base check of `land` (ADR-0031, replacing ADR-0029): a branch whose
//! base is not an ancestor of HEAD is refused before any gate runs, unless its
//! trial merge is clean and the base changed no path the branch changed.
//!
//! The base is the first of `<remote>/HEAD`, `<remote>/main` and
//! `<remote>/master` that exists. The real land fetches it first and skips the
//! check, with one stderr line, when it cannot (no base, a failed or slow
//! fetch). The dry run never fetches and writes no ref.
//!
//! [`base_verdict`] is the pure part: it reads the answers git gave and says
//! up to date, skipped or behind, with the conflicted paths and the advisory
//! `carry` fact. Everything that runs git, under a deadline, is around it.

use crate::names::BIN;
use std::process::Command;
use std::time::{Duration, Instant};

/// The files whose change on the base voids a review's carry across a rebase:
/// the rule files of ADR-0059, as greenbelay's `reviewed-by-patch` key reads them.
const RULE_PATHS: &[&str] = &["AGENTS.md", "CLAUDE.md", ".adr.yaml", ".adr", ".claude"];

/// Plans are left out of the branch patch, as the hook leaves them out.
const PLAN_PATHSPEC: &str = ":!docs/plans";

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
    /// The base commit judged, resolved once after the fetch.
    pub(crate) base_sha: Option<String>,
    /// The head commit judged.
    pub(crate) head: String,
    /// The tree of a clean trial merge of a behind head with no overlap: set
    /// only when the land goes on behind its base.
    pub(crate) trial_merge: Option<String>,
    /// The paths both sides changed since the merge-base, plans included;
    /// `None` when they were not read.
    pub(crate) overlap: Option<Vec<String>>,
    /// Which answer a behind verdict could not read.
    pub(crate) unread: Option<String>,
}

impl BaseFacts {
    fn skipped(base: &str, head: &str, why: String) -> Self {
        BaseFacts {
            base: base.to_string(),
            behind: None,
            conflicts: Vec::new(),
            carry: Carry::Unknown,
            skipped: Some(why),
            base_sha: None,
            head: head.to_string(),
            trial_merge: None,
            overlap: None,
            unread: None,
        }
    }

    fn up_to_date(base: &str, base_sha: &str, head: &str) -> Self {
        BaseFacts {
            base: base.to_string(),
            behind: Some(0),
            conflicts: Vec::new(),
            carry: Carry::Yes,
            skipped: None,
            base_sha: Some(base_sha.to_string()),
            head: head.to_string(),
            trial_merge: None,
            overlap: None,
            unread: None,
        }
    }

    /// A behind head the land accepted: its trial merge was clean and no path
    /// overlaps.
    pub(crate) fn accepted(&self) -> bool {
        self.trial_merge.is_some()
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
            json::opt_string_field("base_sha", self.base_sha.as_deref()),
            json::opt_string_field("trial_merge", self.trial_merge.as_deref()),
            match &self.overlap {
                Some(paths) => json::string_array_field("overlap", paths),
                None => "\"overlap\":null".to_string(),
            },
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
    /// The paths both the base and the branch changed since the merge-base,
    /// plans included.
    pub(crate) overlap: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    UpToDate,
    Skipped(String),
    /// Behind, with a clean trial merge and no overlap: the land goes on.
    Clean {
        behind: Option<u64>,
        tree: String,
        carry: Carry,
    },
    Behind {
        behind: Option<u64>,
        conflicts: Vec<String>,
        carry: Carry,
        /// `merge-tree --write-tree` does not exist (git before 2.38).
        git_too_old: bool,
        overlap: Option<Vec<String>>,
        /// Which answer could not be read, when that is why it refuses.
        unread: Option<String>,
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
    let refuse = |conflicts, carry, git_too_old, unread: Option<&str>| Verdict::Behind {
        behind,
        conflicts,
        carry,
        git_too_old,
        overlap: answers.overlap.clone(),
        unread: unread.map(str::to_string),
    };
    match &answers.merge_tree {
        None => refuse(
            Vec::new(),
            Carry::Unknown,
            false,
            Some("git merge-tree gave no answer"),
        ),
        Some((0, out)) => {
            let carry = carry_of(answers);
            match (parse_merge_tree(out).0, &answers.overlap) {
                (Some(tree), Some(overlap)) if overlap.is_empty() => Verdict::Clean {
                    behind,
                    tree,
                    carry,
                },
                (Some(_), Some(_)) => refuse(Vec::new(), carry, false, None),
                (None, _) => refuse(
                    Vec::new(),
                    carry,
                    false,
                    Some("git merge-tree printed no tree"),
                ),
                (Some(_), None) => refuse(
                    Vec::new(),
                    carry,
                    false,
                    Some("git did not list the paths changed on both sides"),
                ),
            }
        }
        Some((1, out)) => refuse(parse_merge_tree(out).1, Carry::Unknown, false, None),
        Some((129, _)) => refuse(
            Vec::new(),
            Carry::Unknown,
            true,
            Some("this git has no merge-tree --write-tree (older than 2.38)"),
        ),
        Some((code, _)) => {
            let why = format!("git merge-tree exited {code}");
            refuse(Vec::new(), Carry::Unknown, false, Some(&why))
        }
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
        let Some(overlap) = &answers.overlap else {
            return Carry::Unknown;
        };
        // Plans are left out of the branch patch, as the hook leaves them out.
        for path in overlap.iter().filter(|p| !p.starts_with("docs/plans/")) {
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

/// Whether the `fetching <base>` progress line may be printed (`--quiet`
/// hides it; the skip lines are never hidden).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Progress {
    Shown,
    Hidden,
}

/// Which land asks.
#[derive(Debug, Clone, Copy)]
pub(crate) enum How {
    /// The real land: fetches, with `budget` seconds (0 = none) for the fetch.
    Real { budget: u64, progress: Progress },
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
    use std::io::Write;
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
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let _ = tx.send(read_complete(out, MAX_ANSWER_BYTES)); // reason: the receiver gave up at the deadline
        });
    }
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // An answer counts only when it was read whole: a read error,
                // a reader that never reports, or an answer past the cap is
                // no answer, never an empty one (an empty overlap lands).
                let Ok(Some(out)) = rx.recv_timeout(Duration::from_secs(2)) else {
                    return Ran::Failed;
                };
                return status.code().map_or(Ran::Failed, |c| Ran::Exited(c, out));
            }
            Ok(None) => {}
            Err(_) => return Ran::Failed,
        }
        if Instant::now() >= deadline {
            let _ = child.kill(); // reason: it may have exited since try_wait
            let _ = child.wait(); // reason: reaping only; the answer is the timeout
            return Ran::TimedOut;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// All of `reader`, or `None` when the read failed or ran past `cap` bytes.
#[cfg(any(not(unix), test))]
fn read_complete(reader: impl std::io::Read, cap: usize) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let limit = u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(1);
    reader.take(limit).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= cap).then_some(bytes)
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

/// The NUL-separated paths `git diff --name-only -z <args>` printed, from the
/// top of the tree. The flags pin what user config could narrow: a rename
/// lists both its paths (`diff.renames`), a land from a subdirectory still
/// sees the whole tree (`diff.relative`), and a gitlink change shows
/// (`diff.ignoreSubmodules`). An empty overlap lets a behind head land.
fn changed_paths(args: &[&str], deadline: Instant) -> Option<Vec<String>> {
    let mut argv = vec![
        "diff",
        "--name-only",
        "-z",
        "--no-renames",
        "--no-relative",
        "--ignore-submodules=none",
    ];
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

/// What `rev-parse --verify -q <ref>` said about a ref.
#[derive(Debug, PartialEq, Eq)]
enum Lookup {
    Found,
    /// git answered that there is no such ref (exit 1).
    Missing,
    /// No answer: another exit code, a timeout, or git did not run.
    Unanswered,
}

fn lookup_of(ran: &Ran) -> Lookup {
    match ran {
        Ran::Exited(0, _) => Lookup::Found,
        Ran::Exited(1, _) => Lookup::Missing,
        Ran::Exited(..) | Ran::TimedOut | Ran::Failed => Lookup::Unanswered,
    }
}

fn lookup(refname: &str, deadline: Instant) -> Lookup {
    lookup_of(&run_git(
        &["rev-parse", "--verify", "-q", refname],
        None,
        deadline,
    ))
}

/// The first of `<remote>/HEAD`, `<remote>/main` and `<remote>/master` that exists.
fn find_base(remote: &str, deadline: Instant) -> Option<Base> {
    search_base(remote, deadline).0
}

/// [`find_base`], plus the first candidate name whose lookup went unanswered.
/// The search goes on past it, so a branch land still finds a later base.
fn search_base(remote: &str, deadline: Instant) -> (Option<Base>, Option<&'static str>) {
    let prefix = format!("refs/remotes/{remote}/");
    let mut unanswered = None;
    for name in ["HEAD", "main", "master"] {
        let refname = format!("{prefix}{name}");
        match lookup(&refname, deadline) {
            Lookup::Found => {}
            Lookup::Missing => continue,
            Lookup::Unanswered => {
                unanswered.get_or_insert(name);
                continue;
            }
        }
        let branch = if name == "HEAD" {
            let target = match run_git(&["symbolic-ref", "-q", &refname], None, deadline) {
                Ran::Exited(0, out) => String::from_utf8_lossy(&out).trim().to_string(),
                Ran::Exited(1, _) => continue,
                Ran::Exited(..) | Ran::TimedOut | Ran::Failed => {
                    unanswered.get_or_insert(name);
                    continue;
                }
            };
            let Some(branch) = target.strip_prefix(&prefix) else {
                continue;
            };
            branch.to_string()
        } else {
            name.to_string()
        };
        let base = Base {
            display: format!("{remote}/{branch}"),
            refname: format!("{prefix}{branch}"),
            branch,
        };
        return (Some(base), unanswered);
    }
    (None, unanswered)
}

/// Where a release tag's commit sits against the release line's first-parent
/// history (`land --tag`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TagLine {
    /// On the line: a commit pushed straight to it, or a merge commit.
    On,
    /// Off the line, and the line's merge whose second parent is the commit.
    Off(Option<String>),
    /// The line's ref or history could not be read: no verdict.
    Unreadable,
}

/// Reads `git log --first-parent --format='%H %P'` of the release line.
pub(crate) fn tag_line_verdict(log: &str, commit: &str) -> TagLine {
    let mut merge = None;
    for line in log.lines() {
        let mut ids = line.split_whitespace();
        let Some(id) = ids.next() else { continue };
        if id == commit {
            return TagLine::On;
        }
        if merge.is_none() && ids.nth(1) == Some(commit) {
            merge = Some(id.to_string());
        }
    }
    TagLine::Off(merge)
}

/// The time shared by the lookup of the release line's ref and the read of its
/// history.
pub(crate) const TAG_LINE_WINDOW: Duration = Duration::from_secs(10);

/// The release line `refs/remotes/<remote>/<branch>` of a `v*` tag, judged
/// from local refs only: `None` when there is no such ref. `branch` is the base
/// (`remote/HEAD`, `main`, `master`) when empty. A ref lookup git does not
/// answer is `Unreadable`, never `None`. Returns the display name too.
pub(crate) fn tag_line(remote: &str, branch: &str, commit: &str) -> Option<(String, TagLine)> {
    let deadline = Instant::now() + TAG_LINE_WINDOW;
    tag_line_until(remote, branch, commit, deadline)
}

fn tag_line_until(
    remote: &str,
    branch: &str,
    commit: &str,
    deadline: Instant,
) -> Option<(String, TagLine)> {
    let (display, refname) = if branch.is_empty() {
        let (base, unanswered) = search_base(remote, deadline);
        // A later base may not be the default line: the unanswered one might be.
        if let Some(name) = unanswered {
            return Some((format!("{remote}/{name}"), TagLine::Unreadable));
        }
        let base = base?;
        (base.display, base.refname)
    } else {
        let refname = format!("refs/remotes/{remote}/{branch}");
        let display = format!("{remote}/{branch}");
        match lookup(&refname, deadline) {
            Lookup::Found => (display, refname),
            Lookup::Missing => return None,
            Lookup::Unanswered => return Some((display, TagLine::Unreadable)),
        }
    };
    let verdict = match text(
        &["log", "--first-parent", "--format=%H %P", &refname],
        deadline,
    ) {
        Some(log) => tag_line_verdict(&log, commit),
        None => TagLine::Unreadable,
    };
    Some((display, verdict))
}

/// Fetches the base into its remote-tracking ref. `Err` is why it did not.
fn fetch_base(remote: &str, base: &Base, budget: u64, progress: Progress) -> Result<(), String> {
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
    let notice = (progress == Progress::Shown).then(|| {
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
        let _ = done.send(()); // reason: the thread already ended if it printed
        let _ = thread.join(); // reason: it only prints; a panic there loses one line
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
/// refusal's own lines are `land::refuse_behind`'s.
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
            head,
            format!("no base among {remote}/HEAD, {remote}/main, {remote}/master"),
        ));
    };
    if let How::Real { budget, progress } = how {
        if let Err(why) = fetch_base(remote, &base, budget, progress) {
            skip_line(&format!("base not refreshed: {why}"));
            return Outcome::Go(BaseFacts::skipped(
                &base.display,
                head,
                format!("base not refreshed: {why}"),
            ));
        }
    }
    // The base commit, read once: every later question names this sha, so a
    // fetch from another worktree cannot move the base under the check.
    let commit = format!("{}^{{commit}}", base.refname);
    let Some(base_sha) = text(&["rev-parse", "--verify", "-q", &commit], first) else {
        let why = format!("git could not read {}", base.display);
        skip_line(&format!("base check unfinished: {why}"));
        return Outcome::Go(BaseFacts::skipped(&base.display, head, why));
    };

    let ancestor = exit_of(run_git(
        &["merge-base", "--is-ancestor", &base_sha, head],
        None,
        first,
    ))
    .map(|(code, _)| code);
    let answers = if ancestor == Some(1) {
        gather_behind(&base_sha, head, window(shared))
    } else {
        Answers {
            ancestor,
            ..Answers::default()
        }
    };
    let facts = |behind, conflicts, carry| BaseFacts {
        base: base.display.clone(),
        behind,
        conflicts,
        carry,
        skipped: None,
        base_sha: Some(base_sha.clone()),
        head: head.to_string(),
        trial_merge: None,
        overlap: answers.overlap.clone(),
        unread: None,
    };
    match base_verdict(&answers) {
        Verdict::UpToDate => Outcome::Go(BaseFacts::up_to_date(&base.display, &base_sha, head)),
        Verdict::Skipped(why) => {
            skip_line(&format!("base check unfinished: {why}"));
            Outcome::Go(BaseFacts::skipped(&base.display, head, why))
        }
        Verdict::Clean {
            behind,
            tree,
            carry,
        } => Outcome::Go(BaseFacts {
            trial_merge: Some(tree),
            ..facts(behind, Vec::new(), carry)
        }),
        Verdict::Behind {
            behind,
            conflicts,
            carry,
            git_too_old,
            overlap,
            unread,
        } => {
            if git_too_old {
                let version =
                    text(&["--version"], window(shared)).unwrap_or_else(|| "this git".to_string());
                eprintln!("{BIN}: land: {version} is older than 2.38; conflicts and carry skipped");
            }
            Outcome::Behind(BaseFacts {
                overlap,
                unread,
                ..facts(behind, conflicts, carry)
            })
        }
    }
}

/// The answers a behind branch's verdict is made of (HEAD lacks `base`).
/// The overlap is read right after the merge-base, before the patch ids: a
/// slow carry read may cost `carry`, never the overlap a clean land needs.
fn gather_behind(base: &str, head: &str, deadline: Instant) -> Answers {
    let mut answers = Answers {
        ancestor: Some(1),
        ..Answers::default()
    };
    answers.behind = text(
        &["rev-list", "--count", &format!("{head}..{base}")],
        deadline,
    )
    .and_then(|n| n.parse().ok());
    // A directory the base renamed is a conflict whatever the user's config
    // says, never a silent move of the branch's new file.
    answers.merge_tree = exit_of(run_git(
        &[
            "-c",
            "merge.directoryRenames=conflict",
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
        return answers;
    };
    let (Some(merged), Some(merge_base)) = (
        parse_merge_tree(out).0,
        text(&["merge-base", base, head], deadline),
    ) else {
        return answers;
    };
    answers.overlap = overlap(&merge_base, base, head, deadline);
    answers.patch_ids =
        patch_id(base, &merged, deadline).zip(patch_id(&merge_base, head, deadline));
    let top: Vec<String> = RULE_PATHS.iter().map(|p| format!(":(top){p}")).collect();
    let mut rules = vec![&merge_base[..], base, "--"];
    rules.extend(top.iter().map(String::as_str));
    answers.rule_paths_moved = changed_paths(&rules, deadline);
    answers
}

/// The paths changed on both sides since the merge-base, plans included.
/// holds-until: CI on the default branch runs on every merged tree. A path
/// overlap stands in for "safe to merge without a rebase"; a break between
/// two different files is CI's to catch (f96), and without that CI this
/// check is not enough.
fn overlap(merge_base: &str, base: &str, head: &str, deadline: Instant) -> Option<Vec<String>> {
    let theirs = changed_paths(&[merge_base, base], deadline)?;
    let ours = changed_paths(&[merge_base, head], deadline)?;
    Some(
        theirs
            .into_iter()
            .filter(|path| ours.contains(path))
            .collect(),
    )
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
            overlap: Some(strings(shared)),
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
            Verdict::Clean { carry, .. } => (Vec::new(), carry, false),
            other => panic!("not behind: {other:?}"),
        }
    }

    #[test]
    fn tag_line_lookup_exit_0_is_found() {
        assert_eq!(lookup_of(&Ran::Exited(0, Vec::new())), Lookup::Found);
    }

    #[test]
    fn tag_line_lookup_exit_1_is_missing() {
        assert_eq!(lookup_of(&Ran::Exited(1, Vec::new())), Lookup::Missing);
    }

    #[test]
    fn tag_line_lookup_without_an_answer_is_unanswered() {
        for ran in [Ran::Exited(128, Vec::new()), Ran::TimedOut, Ran::Failed] {
            assert_eq!(lookup_of(&ran), Lookup::Unanswered);
        }
    }

    #[test]
    fn tag_line_past_its_deadline_is_unreadable() {
        let expired = Instant::now();
        assert_eq!(
            tag_line_until("origin", "", "abc", expired),
            Some(("origin/HEAD".to_string(), TagLine::Unreadable))
        );
        assert_eq!(
            tag_line_until("origin", "release", "abc", expired),
            Some(("origin/release".to_string(), TagLine::Unreadable))
        );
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
        answers.overlap = None;
        assert_eq!(facts(&answers).1, Carry::Unknown);
    }

    #[test]
    fn a_clean_merge_with_no_overlap_is_clean_with_its_tree() {
        let verdict = base_verdict(&clean(("p1", "p1"), &[], &[]));
        assert_eq!(
            verdict,
            Verdict::Clean {
                behind: Some(3),
                tree: "abc123".to_string(),
                carry: Carry::Yes,
            }
        );
    }

    fn refusal(answers: &Answers) -> (Option<Vec<String>>, Option<String>) {
        match base_verdict(answers) {
            Verdict::Behind {
                overlap, unread, ..
            } => (overlap, unread),
            other => panic!("not refused: {other:?}"),
        }
    }

    #[test]
    fn a_clean_merge_that_overlaps_is_refused_and_names_the_paths() {
        let (overlap, unread) = refusal(&clean(("p1", "p2"), &[], &["map.md"]));
        assert_eq!(overlap, Some(vec!["map.md".to_string()]));
        assert_eq!(unread, None);
    }

    #[test]
    fn an_overlap_on_a_plan_refuses_but_is_not_a_carry_file() {
        let answers = clean(("p1", "p2"), &[], &["docs/plans/x.md"]);
        let (overlap, _) = refusal(&answers);
        assert_eq!(overlap, Some(vec!["docs/plans/x.md".to_string()]));
        assert_eq!(facts(&answers).1, Carry::No(Vec::new()));
    }

    #[test]
    fn an_unread_overlap_is_refused_and_says_so() {
        let mut answers = clean(("p1", "p1"), &[], &[]);
        answers.overlap = None;
        let (overlap, unread) = refusal(&answers);
        assert_eq!(overlap, None);
        assert_eq!(
            unread.as_deref(),
            Some("git did not list the paths changed on both sides")
        );
    }

    #[test]
    fn a_clean_merge_with_no_tree_is_refused() {
        let mut answers = clean(("p1", "p1"), &[], &[]);
        answers.merge_tree = Some((0, Vec::new()));
        let (_, unread) = refusal(&answers);
        assert_eq!(unread.as_deref(), Some("git merge-tree printed no tree"));
    }

    #[test]
    fn a_conflict_or_an_unanswered_merge_tree_is_refused() {
        let (_, unread) = refusal(&behind(Some((1, b"tree\0map.md\0"))));
        assert_eq!(unread, None);
        for answers in [
            behind(None),
            behind(Some((128, b""))),
            behind(Some((129, b""))),
        ] {
            let (_, unread) = refusal(&answers);
            assert!(unread.is_some(), "{answers:?}");
        }
    }

    #[test]
    fn a_read_counts_only_when_whole() {
        struct Broken;
        impl std::io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("pipe broke"))
            }
        }
        assert_eq!(read_complete(&b""[..], 4), Some(Vec::new()));
        assert_eq!(read_complete(&b"abcd"[..], 4), Some(b"abcd".to_vec()));
        assert_eq!(read_complete(&b"abcde"[..], 4), None);
        assert_eq!(read_complete(Broken, 4), None);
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
        let facts = BaseFacts::skipped("origin/main", "abc", "why".to_string());
        let json = facts.json_fields().join(",");
        assert!(json.contains("\"behind\":null"), "{json}");
        assert!(json.contains("\"carry\":\"unknown\""), "{json}");
        assert!(json.contains("\"base_check\":\"skipped\""), "{json}");
        assert!(json.contains("\"base_check_reason\":\"why\""), "{json}");
    }
}
