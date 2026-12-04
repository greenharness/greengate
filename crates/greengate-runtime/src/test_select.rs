//! `greengate test-selected`: Maintenance's test gate (ADR-0094).
//!
//! It runs only the tests that cover a change. A code-based selector picks
//! them ([`rust`], [`vitest`]). When the selector cannot map a change, the
//! gate refuses with a markdown request, and the pushing agent answers in
//! `.greengate/test-selection.md` ([`answer`]). The gate then runs the
//! union of the selection and the answer: the agent can only add tests.
//! The exit code decides, never the agent's word.
//!
//! A repository declares it like any other check, so its pass is stamped
//! under its own name, `test-selected`, never a full-suite gate's
//! (`ci.subset-signs-its-own-name`), and CI's full suite still runs.
//!
//! Exit codes: 0 passed, 1 the selected tests failed, 2 usage, 3 an answer
//! is needed, 4 a tool is missing or could not judge, 128+N the runner was
//! killed by signal N.

pub mod answer;
pub mod rust;
pub mod vitest;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where the answer is read, relative to the worktree.
pub const ANSWER: &str = ".greengate/test-selection.md";
/// Where the request is written, beside it.
pub const REQUEST: &str = ".greengate/test-selection-request.md";
/// The escape, as an environment variable: `GREENGATE_SELECTION=full`.
pub const SELECTION_ENV: &str = "GREENGATE_SELECTION";
/// The escape, as a sticky git config key.
pub const SELECTION_KEY: &str = "greengate.selection";
// Set by `External::execute`, which owns them (the executor is the inner
// mechanism; this gate is one reader of it).
pub use crate::manifest::{PUSHED_COMMIT_ENV, WORKTREE_ENV};
/// The stack a selector serves; the policy owns it, the gate reads it.
pub use crate::policy::Stack;

/// The exit codes are the subcommand's contract (docs/custom-checks.md):
/// `1` only ever means the selected tests failed; a tool or fact the
/// selector needs and cannot get is `4`, so a hook never reads a missing
/// tool as a red test.
pub const EXIT_PASS: i32 = 0;
pub const EXIT_FAILED: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_ANSWER: i32 = 3;
pub const EXIT_TOOL: i32 = 4;

/// How many changed files the request prints on stderr; the file has all.
const LIST_CAP: usize = 20;
/// The request's width, as every refusal of greengate's (t01).
const WIDTH: usize = 80;

const USAGE: &str =
    "usage: greengate test-selected <rust|vitest> [--full] [-- <full-suite command>]\n";

/// One group of tests the selector picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    /// What a person reads: `greengate-runtime: unit tests under dispatch::`.
    pub label: String,
    /// What the runner reads: a nextest filter, or a file for vitest.
    pub expr: String,
}

/// A changed path the selector could not map, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmapped {
    pub path: String,
    pub why: String,
}

/// What a selector made of a change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Selection {
    pub picks: Vec<Pick>,
    /// Why the full suite runs instead, when a root build file forces it.
    pub full: Option<String>,
    pub unmapped: Vec<Unmapped>,
}

impl Selection {
    fn pick(&mut self, pick: Pick) {
        if !self.picks.iter().any(|p| p.expr == pick.expr) {
            self.picks.push(pick);
        }
    }

    fn force_full(&mut self, why: String) {
        self.full.get_or_insert(why);
    }
}

/// Which hook the gate runs under, read from what greengate handed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Commit,
    Push(String),
    Manual,
}

impl Stage {
    fn escape(&self) -> &'static str {
        match self {
            Stage::Commit => "GREENGATE_SELECTION=full git commit ...",
            Stage::Push(_) => "`GREENGATE_SELECTION=full greengate land` (or `rehearse`)",
            Stage::Manual => "greengate test-selected <stack> --full -- <cmd>",
        }
    }
}

/// The parsed command line.
#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    pub stack: Stack,
    pub full_flag: bool,
    pub full_command: Vec<String>,
}

/// The flags `test-selected` takes, before its `--`. greengate's dispatcher
/// allowlist reads this list, and [`parse_args`] refuses any other.
pub const SWITCHES: &[&str] = &["--full"];

pub fn parse_args(args: &[OsString]) -> Result<Args, String> {
    let (own, rest) = match args.iter().position(|a| a == "--") {
        Some(i) => (&args[..i], &args[i + 1..]),
        None => (args, &[][..]),
    };
    let mut stack = None;
    let mut full_flag = false;
    for a in own {
        let a = a.to_str().ok_or("arguments must be UTF-8")?;
        // The list first: an arm below is unreachable until its flag is on
        // `SWITCHES`, which the dispatcher's allowlist reads too.
        if a.starts_with('-') && !SWITCHES.contains(&a) {
            return Err(format!("unknown flag {a:?}"));
        }
        match a {
            "--full" => full_flag = true,
            word if stack.is_none() && Stack::parse(word).is_some() => {
                stack = Stack::parse(word);
            }
            other if other.starts_with('-') => return Err(format!("unknown flag {other:?}")),
            other => {
                return Err(format!(
                    "no selector for {other:?}: rust and vitest have one; \
                     Python and Go keep their full test gate"
                ))
            }
        }
    }
    let stack = stack.ok_or("name the stack: rust or vitest")?;
    let full_command = rest
        .iter()
        .map(|a| {
            a.to_str()
                .map(str::to_string)
                .ok_or("arguments must be UTF-8")
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Args {
        stack,
        full_flag,
        full_command,
    })
}

/// Whether the full suite runs instead of a selection, and who asked:
/// `--full` beats `GREENGATE_SELECTION`, which beats `git config
/// greengate.selection`. Only `full` is a value; anything else is a usage
/// error, so a typo never silently selects.
pub fn full_requested(
    sources: [(Option<&str>, &'static str); 3],
) -> Result<Option<&'static str>, String> {
    for (setting, source) in sources {
        match setting.map(str::trim) {
            None | Some("") => continue,
            Some("full") => return Ok(Some(source)),
            Some(other) => return Err(format!("{source} is {other:?}; the one value is `full`")),
        }
    }
    Ok(None)
}

/// Wrap `line` to [`WIDTH`] columns, continuation lines indented by two. A
/// word longer than a line is shortened in its middle.
fn fit(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let shorten = |word: &str, room: usize| -> String {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() <= room {
            return word.to_string();
        }
        let keep = room.saturating_sub(3);
        let head = keep / 2;
        let tail = keep - head;
        let mut shortened: String = chars[..head].iter().collect();
        shortened.push_str("...");
        shortened.extend(&chars[chars.len() - tail..]);
        shortened
    };
    let mut cur = String::new();
    for word in line.split(' ') {
        let room = if cur.is_empty() {
            WIDTH
        } else {
            WIDTH.saturating_sub(cur.chars().count() + 1)
        };
        let word = shorten(word, WIDTH - 2);
        if word.chars().count() <= room {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(&word);
        } else {
            out.push(std::mem::take(&mut cur));
            cur = format!("  {word}");
        }
    }
    out.push(cur);
    out
}

/// Everything the request names.
pub struct Request<'a> {
    pub tree: &'a str,
    pub stage: &'a Stage,
    /// `(path, "+a -d")`, the second empty when unknown.
    pub changed: &'a [(String, String)],
    pub selection: &'a Selection,
    /// Why no usable answer was found (stale, empty), or `None` for none.
    pub cause: Option<String>,
    /// When the change list itself could not be read.
    pub no_list: Option<&'a str>,
    pub stack: Stack,
}

/// The request, as lines of at most 80 columns. `cap` limits the changed
/// list (stderr); `None` lists every file (the request file).
pub fn render_request(request: &Request, cap: Option<usize>) -> Vec<String> {
    let mut out = Vec::new();
    let short = &request.tree[..request.tree.len().min(12)];
    let unmapped_count = request.selection.unmapped.len();
    let head = match request.no_list {
        Some(why) => format!("greengate: test-selected: no change list on {short} ({why})."),
        None => format!(
            "greengate: test-selected: the selector could not map {unmapped_count} file{} on {short}.",
            if unmapped_count == 1 { "" } else { "s" }
        ),
    };
    out.extend(fit(&head));
    out.push("# Test selection needed".into());
    out.push(tree_line(request.tree));
    if let Some(cause) = &request.cause {
        out.extend(fit(cause));
    }
    out.push(format!("## Changed ({} files)", request.changed.len()));
    let shown = cap.unwrap_or(usize::MAX).min(request.changed.len());
    for (path, stat) in &request.changed[..shown] {
        out.extend(fit(format!("{path}  {stat}").trim_end()));
    }
    if shown < request.changed.len() {
        out.extend(fit(&format!(
            "... and {} more, see {REQUEST}",
            request.changed.len() - shown
        )));
    }
    out.push("## Selected by the tool".into());
    if request.selection.picks.is_empty() {
        out.push("nothing".into());
    }
    for p in &request.selection.picks {
        out.extend(fit(&p.label));
    }
    if !request.selection.unmapped.is_empty() {
        out.push("## Could not map".into());
        for u in &request.selection.unmapped {
            out.extend(fit(&format!("{}: {}", u.path, u.why)));
        }
    }
    out.push("## Answer".into());
    out.extend(fit(&format!(
        "Write {ANSWER}: first line `tree {}`, then",
        request.tree
    )));
    match request.stack {
        Stack::Rust => {
            out.extend(fit(
                "one test id per line as `cargo nextest list` prints it",
            ));
            out.extend(fit(
                "(`<binary-id>`, `<binary-id> <test>`, or `<binary-id> <module>::`),",
            ));
            out.extend(fit("or `none`."));
        }
        Stack::Vitest => out.extend(fit("one test file per line, or `none`.")),
    }
    out.extend(fit(
        "greengate runs the tool's tests plus yours; an answer never removes one.",
    ));
    out.extend(fit(&format!(
        "Or run the whole suite: {}",
        request.stage.escape()
    )));
    out.extend(fit(
        "or git config greengate.selection full (undo: git config --unset greengate.selection).",
    ));
    out
}

/// The line that binds a request, or an answer, to the gated tree.
fn tree_line(tree: &str) -> String {
    format!("tree {tree}")
}

/// Which file a request is: compared before and after a run to see whether
/// the run wrote one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Identity {
    file: u64,
    modified: Option<std::time::SystemTime>,
}

/// Which file sits at `path`: `None` when absent. Every request is written
/// through a temporary file renamed over the old one while it still exists
/// ([`write_atomic`]), so each write is a new file, and two identical
/// requests in a row still differ here: the inode on unix, the mtime and
/// length elsewhere.
// holds-until: a file id on Windows. Until then, two identical requests
// written there within one mtime tick read as one, and land exits 1 (a
// refusal) for the second instead of 5. One land per worktree at a time is
// assumed everywhere: a concurrent land's request could be read as this one's.
pub(crate) fn request_identity(path: &Path) -> Option<Identity> {
    let meta = std::fs::metadata(path).ok()?;
    #[cfg(unix)]
    let file = std::os::unix::fs::MetadataExt::ino(&meta);
    #[cfg(not(unix))]
    let file = meta.len();
    Some(Identity {
        file,
        modified: meta.modified().ok(),
    })
}

/// Whether the request at `path` was written since `before` was read, and
/// binds `tree`: how `greengate land` tells an ask-back from a failed gate,
/// since the pre-push hook between them keeps only pass or fail.
pub(crate) fn asked_back(path: &Path, before: Option<Identity>, tree: Option<&str>) -> bool {
    let Some(tree) = tree else {
        return false;
    };
    let now = request_identity(path);
    if now.is_none() || now == before {
        return false;
    }
    let want = tree_line(tree);
    std::fs::read_to_string(path).is_ok_and(|text| text.lines().any(|l| l == want))
}

/// What a request needs that a runner does not otherwise have.
struct Ask<'a> {
    tree: &'a str,
    context: &'a Context,
    /// The changed paths; their `+a -d` is read only when a request is written.
    files: &'a [String],
    stack: Stack,
}

impl Ask<'_> {
    /// Ask again because the answer itself is wrong: `cause` says how, so
    /// the request file, not only stderr, names the ids to fix.
    fn bad_answer(&self, selection: &Selection, cause: String) -> i32 {
        let changed = numstat(self.context, self.files);
        let req = Request {
            tree: self.tree,
            stage: &self.context.stage,
            changed: &changed,
            selection,
            cause: Some(cause),
            no_list: None,
            stack: self.stack,
        };
        publish_request(&self.context.worktree, &req);
        EXIT_ANSWER
    }
}

/// Write the full request under `worktree` and say its capped form on stderr.
/// A failed write is said, never swallowed: the person is told to read a file.
fn publish_request(worktree: &Path, req: &Request) {
    let full_text = render_request(req, None).join("\n") + "\n";
    if let Err(e) = write_atomic(worktree, REQUEST, &full_text) {
        say(&format!("test-selected: could not write {REQUEST}: {e}"));
    }
    for line in render_request(req, Some(LIST_CAP)) {
        say(&line);
    }
}

/// Write `text` to `rel` under `worktree` through a temporary file and a
/// rename, and keep `.greengate/` out of git with its own `.gitignore`.
fn write_atomic(worktree: &Path, rel: &str, text: &str) -> std::io::Result<()> {
    let path = worktree.join(rel);
    let dir = path.parent().unwrap_or(worktree);
    std::fs::create_dir_all(dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        let staged_ignore = dir.join(format!(".tmp-{}-gitignore", std::process::id()));
        std::fs::write(&staged_ignore, "*\n")?;
        std::fs::rename(&staged_ignore, &ignore)?;
    }
    let staged_request = dir.join(format!(".tmp-{}-request", std::process::id()));
    std::fs::write(&staged_request, text)?;
    std::fs::rename(&staged_request, &path)
}

/// What greengate handed the gate, or what a person running it by hand has.
struct Context {
    stage: Stage,
    /// The changed paths, or why they are unknown.
    files: Result<Vec<String>, &'static str>,
    tree: Option<String>,
    worktree: PathBuf,
    /// `GIT_INDEX_FILE` for this repository's commit, when it is ours.
    index: Option<OsString>,
    /// Staged paths holding a newline, which `GREENGATE_FILES` (one path a
    /// line) cannot carry whole. Read from the index with `-z`, at commit
    /// only: at pre-push the list arrives already split, and the limit stands.
    /// `None`: git could not list the index, so the check could not be made.
    newline_paths: Option<Vec<String>>,
}

fn git_out(args: &[&str], index: Option<&OsString>) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    if let Some(i) = index {
        cmd.env("GIT_INDEX_FILE", i);
    }
    let out = cmd.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

fn context() -> Context {
    let pushed = std::env::var(PUSHED_COMMIT_ENV)
        .ok()
        .filter(|s| !s.is_empty());
    let index_file = std::env::var_os(crate::hooks::common::INDEX_ENV).filter(|s| !s.is_empty());
    let stage = match (&pushed, &index_file) {
        (Some(oid), _) => Stage::Push(oid.clone()),
        (None, Some(_)) => Stage::Commit,
        (None, None) => Stage::Manual,
    };
    // The index is honoured only for the repository it belongs to, as every
    // other consumer of GREENGATE_INDEX_FILE does.
    let index = index_file.filter(|_| {
        let ours = git_out(&["rev-parse", "--absolute-git-dir"], None);
        let theirs = std::env::var(crate::hooks::common::INDEX_GIT_DIR_ENV).ok();
        match (ours, theirs) {
            (Some(o), Some(t)) => {
                Path::new(&o).canonicalize().ok() == Path::new(&t).canonicalize().ok()
            }
            _ => false,
        }
    });
    let files = match stage {
        Stage::Manual => git_out(&["diff", "--cached", "--name-only", "-z", "HEAD"], None)
            .map(|s| {
                s.split('\0')
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .ok_or("git could not list the staged files"),
        _ => match std::env::var("GREENGATE_FILES") {
            Ok(s) if !s.is_empty() => Ok(s
                .lines()
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect()),
            Ok(_) => Err("the change list is over 100 KB or empty"),
            Err(_) => Err("GREENGATE_FILES is unset"),
        },
    };
    let tree = match &stage {
        Stage::Push(oid) => git_out(&["rev-parse", &format!("{oid}^{{tree}}")], None),
        _ => git_out(&["write-tree"], index.as_ref()),
    };
    let worktree = std::env::var_os(WORKTREE_ENV)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| git_out(&["rev-parse", "--show-toplevel"], None).map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let newline_paths = match (&stage, &index) {
        (Stage::Commit, Some(_)) => git_out(
            &["diff", "--cached", "--name-only", "-z", "HEAD"],
            index.as_ref(),
        )
        .map(|s| {
            s.split('\0')
                .filter(|p| p.contains('\n'))
                .map(str::to_string)
                .collect()
        }),
        _ => Some(Vec::new()),
    };
    Context {
        stage,
        files,
        tree,
        worktree,
        index,
        newline_paths,
    }
}

/// `+a -d` per path at commit, from the committed index against `HEAD`.
fn numstat(context: &Context, files: &[String]) -> Vec<(String, String)> {
    let stats: Vec<(String, String)> = if context.stage == Stage::Commit {
        git_out(
            &["diff", "--cached", "--numstat", "HEAD"],
            context.index.as_ref(),
        )
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut fields = l.splitn(3, '\t');
            let (added, deleted, path) = (fields.next()?, fields.next()?, fields.next()?);
            Some((path.to_string(), format!("+{added} -{deleted}")))
        })
        .collect()
    } else {
        Vec::new()
    };
    files
        .iter()
        .map(|file| {
            let stat = stats
                .iter()
                .find(|(listed, _)| listed == file)
                .map(|(_, s)| s.clone())
                .unwrap_or_default();
            (file.clone(), stat)
        })
        .collect()
}

/// How a child run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ran {
    Passed,
    Failed,
    /// Killed by this signal: the gate exits 128 + it, the shell's reading,
    /// told apart from a runner that chose to exit 130 itself.
    #[cfg(unix)]
    Signalled(i32),
    NotStarted,
}

impl Ran {
    /// The gate's exit code for a run that started.
    fn exit(self) -> Option<i32> {
        match self {
            Ran::Passed => Some(EXIT_PASS),
            Ran::Failed => Some(EXIT_FAILED),
            #[cfg(unix)]
            Ran::Signalled(sig) => Some(128 + sig),
            Ran::NotStarted => None,
        }
    }
}

/// Run a child with no stdin, its output on ours.
fn run(program: &str, args: &[String]) -> Ran {
    let mut cmd = Command::new(crate::hooks::common::program(program));
    cmd.args(args).stdin(Stdio::null());
    let Ok(status) = cmd.status() else {
        return Ran::NotStarted;
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return Ran::Signalled(sig);
        }
    }
    if status.success() {
        Ran::Passed
    } else {
        Ran::Failed
    }
}

/// Run what `--` names, as the full suite.
fn run_full(args: &Args) -> i32 {
    let Some((program, rest)) = args.full_command.split_first() else {
        say("test-selected: the full suite needs its command after `--`");
        return EXIT_USAGE;
    };
    run(program, rest).exit().unwrap_or_else(|| {
        say(&format!("test-selected: could not start {program}"));
        EXIT_TOOL
    })
}

/// Every line greengate says goes to stderr; a closed pipe is not a panic.
fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{}", crate::ui::sanitize(line)); // EPIPE must not turn a verdict into a panic
}

fn summary(
    mode: &str,
    selected: usize,
    answered: usize,
    unmapped: usize,
    started: std::time::Instant,
) {
    say(&format!(
        "test-selected: {mode} selected={selected} answered={answered} unmapped={unmapped} {}s",
        started.elapsed().as_secs()
    ));
}

/// `--locked`, when the full command the repository declared uses it, so the
/// selected run resolves dependencies the way the full one does.
fn locked(args: &Args) -> Option<&'static str> {
    args.full_command
        .iter()
        .any(|a| a == "--locked")
        .then_some("--locked")
}

/// The command: parse, decide full or select, ask back when needed, run.
pub fn command(raw: &[OsString]) -> i32 {
    let started = std::time::Instant::now();
    let args = match parse_args(raw) {
        Ok(a) => a,
        Err(why) => {
            say(&format!("greengate test-selected: {why}"));
            let _ = std::io::Write::write_all(&mut std::io::stderr(), USAGE.as_bytes()); // best effort, as `say`: the exit code is the verdict
            return EXIT_USAGE;
        }
    };
    let env = std::env::var(SELECTION_ENV).ok();
    let config = crate::git::stdout(&["config", "--get", SELECTION_KEY]);
    match full_requested([
        (args.full_flag.then_some("full"), "--full"),
        (env.as_deref(), SELECTION_ENV),
        (config.as_deref(), SELECTION_KEY),
    ]) {
        Err(why) => {
            say(&format!("greengate test-selected: {why}"));
            return EXIT_USAGE;
        }
        Ok(Some(source)) => {
            if source == SELECTION_KEY {
                say("test-selected: full suite, git config greengate.selection is full (undo: git config --unset greengate.selection)");
            }
            let code = run_full(&args);
            if source != SELECTION_KEY {
                summary("full", 0, 0, 0, started);
            }
            return code;
        }
        Ok(None) => {}
    }
    let context = context();
    let Some(tree) = context.tree.clone() else {
        say("greengate test-selected: git could not name the gated tree");
        return EXIT_TOOL;
    };
    let (files, no_list) = match &context.files {
        Ok(listed) => (listed.clone(), None),
        Err(why) => (Vec::new(), Some(*why)),
    };
    let mut selection = match args.stack {
        Stack::Rust => {
            let Some(meta) = cargo_metadata() else {
                say("greengate test-selected: `cargo metadata` failed; is cargo installed?");
                return EXIT_TOOL;
            };
            let root = git_out(&["rev-parse", "--show-toplevel"], None)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            let Some(ws) = rust::workspace_from_metadata(&meta, &root) else {
                say("greengate test-selected: could not read `cargo metadata`");
                return EXIT_TOOL;
            };
            rust::select(&ws, &files)
        }
        Stack::Vitest => vitest::select(&files),
    };
    if let Some(why) = &selection.full {
        say(&format!("test-selected: full suite, {why}"));
        let code = if args.full_command.is_empty() {
            match args.stack {
                Stack::Rust => run_or_tool(
                    "cargo",
                    &nextest_run_args(locked(&args), "all()"),
                    "cargo install cargo-nextest --locked",
                ),
                Stack::Vitest => run_vitest(&["run".into()]),
            }
        } else {
            run_full(&args)
        };
        summary("full", 0, 0, 0, started);
        return code;
    }
    // A path with a newline cannot travel whole in GREENGATE_FILES: at commit
    // it is read from the index and is cannot-map; at pre-push it shows as
    // pieces no selector knows, which are cannot-map as well.
    let Some(newline_paths) = &context.newline_paths else {
        say("greengate test-selected: git could not list the staged paths");
        return EXIT_TOOL;
    };
    for path in newline_paths {
        selection.unmapped.push(Unmapped {
            path: path.replace('\n', "\\n"),
            why: "its name contains a newline".into(),
        });
    }
    let answer_path = context.worktree.join(ANSWER);
    let answer = answer::read(&answer_path, &tree);
    let needs_answer = !selection.unmapped.is_empty() || no_list.is_some();
    let ids = match (&answer, needs_answer) {
        (answer::Answer::Given { ids }, _) => ids.clone(),
        (_, false) => Vec::new(),
        (other, true) => {
            let cause = match other {
                answer::Answer::Stale { answered: Some(t) } => Some(format!(
                    "The answer in {ANSWER} is for tree {t}; the gated tree is {tree}. Update its first line."
                )),
                answer::Answer::Stale { answered: None } => Some(format!(
                    "{ANSWER} does not start with `tree <sha>`."
                )),
                answer::Answer::Empty => Some(format!(
                    "{ANSWER} names no test id and not `none`."
                )),
                answer::Answer::Unreadable(why) => {
                    Some(format!("{ANSWER} could not be read: {why}."))
                }
                answer::Answer::Missing | answer::Answer::Given { .. } => None,
            };
            let changed = numstat(&context, &files);
            let req = Request {
                tree: &tree,
                stage: &context.stage,
                changed: &changed,
                selection: &selection,
                cause,
                no_list,
                stack: args.stack,
            };
            publish_request(&context.worktree, &req);
            summary(
                "ask",
                selection.picks.len(),
                0,
                selection.unmapped.len(),
                started,
            );
            return EXIT_ANSWER;
        }
    };
    let answered = ids.len();
    let ask = Ask {
        tree: &tree,
        context: &context,
        files: &files,
        stack: args.stack,
    };
    let code = match args.stack {
        Stack::Rust => run_rust(&args, &selection, &ids, &ask),
        Stack::Vitest => run_vitest_selection(&selection, &ids, &ask, &args),
    };
    // vitest's silent empty selection asks back after the run: the summary
    // says so, every changed file it found no test for counted unmapped.
    let (mode, unmapped) = if code == EXIT_ANSWER && args.stack == Stack::Vitest {
        ("ask", selection.picks.len())
    } else if code == EXIT_ANSWER {
        ("ask", selection.unmapped.len())
    } else if answered > 0 {
        ("select+answer", selection.unmapped.len())
    } else {
        ("select", selection.unmapped.len())
    };
    summary(mode, selection.picks.len(), answered, unmapped, started);
    code
}

fn cargo_metadata() -> Option<String> {
    let out = Command::new(crate::hooks::common::program("cargo"))
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `cargo nextest list`, one `<binary-id> <test>` a line.
fn nextest_list_args(lock: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = vec!["nextest".into(), "list".into(), "--workspace".into()];
    a.extend(lock.map(str::to_string));
    a.extend(["--message-format".into(), "oneline".into()]);
    a
}

/// `cargo nextest run` of the tests `filter` (a filterset) selects.
fn nextest_run_args(lock: Option<&str>, filter: &str) -> Vec<String> {
    let mut a: Vec<String> = vec!["nextest".into(), "run".into(), "--workspace".into()];
    a.extend(lock.map(str::to_string));
    a.push("--no-tests=pass".into());
    a.extend(["-E".into(), filter.into()]);
    a
}

fn nextest_present() -> bool {
    Command::new(crate::hooks::common::program("cargo"))
        .args(["nextest", "--version"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn run_or_tool(program: &str, args: &[String], install: &str) -> i32 {
    if program == "cargo" && !nextest_present() {
        say(&format!(
            "test-selected: cargo-nextest is missing: {install}, or run the full suite with GREENGATE_SELECTION=full"
        ));
        return EXIT_TOOL;
    }
    run(program, args).exit().unwrap_or_else(|| {
        say(&format!("test-selected: could not start {program}"));
        EXIT_TOOL
    })
}

fn run_rust(args: &Args, selection: &Selection, ids: &[String], ask: &Ask) -> i32 {
    if !nextest_present() {
        say("test-selected: cargo-nextest is missing: cargo install cargo-nextest --locked, or run the full suite with GREENGATE_SELECTION=full");
        return EXIT_TOOL;
    }
    let mut filters: Vec<String> = selection
        .picks
        .iter()
        .map(|p| format!("({})", p.expr))
        .collect();
    if !ids.is_empty() {
        let out = Command::new(crate::hooks::common::program("cargo"))
            .args(nextest_list_args(locked(args)))
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output();
        let listed = match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
            _ => {
                say("test-selected: `cargo nextest list` failed; the answered ids cannot be checked");
                return EXIT_TOOL;
            }
        };
        let unknown = rust::unknown_ids(ids, &listed);
        if !unknown.is_empty() {
            say(&format!(
                "test-selected: {} answered id{} match no test (see `cargo nextest list`):",
                unknown.len(),
                if unknown.len() == 1 { "" } else { "s" }
            ));
            for id in &unknown {
                say(&format!("  {id}"));
            }
            return ask.bad_answer(
                selection,
                format!(
                    "{} answered id{} in {ANSWER} match no test: {}.",
                    unknown.len(),
                    if unknown.len() == 1 { "" } else { "s" },
                    unknown.join(", ")
                ),
            );
        }
        filters.extend(ids.iter().map(|id| rust::id_filter(id)));
    }
    if filters.is_empty() {
        say("test-selected: no test covers this change");
        return EXIT_PASS;
    }
    say(&format!(
        "test-selected: {} from the tool, {} from the answer",
        selection.picks.len(),
        ids.len()
    ));
    let expr = filters.join(" or ");
    run("cargo", &nextest_run_args(locked(args), &expr))
        .exit()
        .unwrap_or_else(|| {
            say("test-selected: could not start cargo");
            EXIT_TOOL
        })
}

/// `vitest` from the project, else through npx.
fn vitest_command() -> (String, Vec<String>) {
    let local = Path::new("node_modules/.bin/vitest");
    if local.exists() {
        (local.to_string_lossy().into_owned(), Vec::new())
    } else {
        ("npx".into(), vec!["--no-install".into(), "vitest".into()])
    }
}

fn run_vitest(extra: &[String]) -> i32 {
    let (program, mut args) = vitest_command();
    // `npx --no-install` exits 1 for an absent vitest, which would read as a
    // red test: ask it first, quietly.
    if program == "npx" {
        let probe = Command::new(crate::hooks::common::program("npx"))
            .args(["--no-install", "vitest", "--version"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !probe.is_ok_and(|s| s.success()) {
            say("test-selected: vitest is missing: npm i -D vitest, or run the full suite with GREENGATE_SELECTION=full");
            return EXIT_TOOL;
        }
    }
    args.extend(extra.iter().cloned());
    run(&program, &args).exit().unwrap_or_else(|| {
        say("test-selected: vitest is missing: npm i -D vitest, or run the full suite with GREENGATE_SELECTION=full");
        EXIT_TOOL
    })
}

fn run_vitest_selection(selection: &Selection, ids: &[String], ask: &Ask, args: &Args) -> i32 {
    let (tree, context) = (ask.tree, ask.context);
    // An answered id is a path inside the tree under test (the cwd): an
    // absolute or `..` path is never one, whatever the answer file says.
    let inside = |f: &str| {
        let p = Path::new(f);
        p.is_relative()
            && p.components()
                .all(|c| !matches!(c, std::path::Component::ParentDir))
            && p.is_file()
    };
    let missing: Vec<&String> = ids.iter().filter(|f| !inside(f)).collect();
    if !missing.is_empty() {
        say("test-selected: answered test files that do not exist here:");
        for f in &missing {
            say(&format!("  {f}"));
        }
        let listed: Vec<&str> = missing.iter().map(|f| f.as_str()).collect();
        return ask.bad_answer(
            selection,
            format!(
                "answered test files that do not exist here: {}.",
                listed.join(", ")
            ),
        );
    }
    if !selection.picks.is_empty() {
        let report =
            std::env::temp_dir().join(format!("greengate-vitest-{}.json", std::process::id()));
        let mut extra: Vec<String> = vec![
            "related".into(),
            "--run".into(),
            "--passWithNoTests".into(),
            "--reporter=default".into(),
            "--reporter=json".into(),
            format!("--outputFile.json={}", report.display()),
        ];
        extra.extend(selection.picks.iter().map(|p| p.expr.clone()));
        let code = run_vitest(&extra);
        let ran = std::fs::read_to_string(&report)
            .ok()
            .and_then(|r| vitest::files_run(&r));
        let _ = std::fs::remove_file(&report); // a leftover temporary report is harmless
        if code != EXIT_PASS {
            return code;
        }
        if vitest::ran_nothing(selection.picks.len(), ran.unwrap_or(0)) && ids.is_empty() {
            // The silent empty selection (t02): ask, unless already answered.
            let answered = matches!(
                answer::read(&context.worktree.join(ANSWER), tree),
                answer::Answer::Given { .. }
            );
            if !answered {
                let mut sel = selection.clone();
                sel.unmapped = selection
                    .picks
                    .iter()
                    .map(|p| Unmapped {
                        path: p.expr.clone(),
                        why: "vitest found no test that imports it".into(),
                    })
                    .collect();
                sel.picks.clear();
                let changed: Vec<(String, String)> = sel
                    .unmapped
                    .iter()
                    .map(|u| (u.path.clone(), String::new()))
                    .collect();
                let req = Request {
                    tree,
                    stage: &context.stage,
                    changed: &changed,
                    selection: &sel,
                    cause: None,
                    no_list: None,
                    stack: args.stack,
                };
                publish_request(&context.worktree, &req);
                return EXIT_ANSWER;
            }
        }
    }
    if !ids.is_empty() {
        let mut extra: Vec<String> = vec!["run".into()];
        extra.extend(ids.iter().cloned());
        return run_vitest(&extra);
    }
    EXIT_PASS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch worktree removed when the test ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0); // best effort: a scratch dir
        }
    }

    fn scratch(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("greengate-ask-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); // a leftover from a killed run
        std::fs::create_dir_all(&dir).expect("scratch");
        Scratch(dir)
    }

    /// Land's check: a request written since `before` that binds the tree is
    /// an ask-back; none, the same file, or another tree's is not.
    #[test]
    fn an_ask_back_is_a_new_request_for_the_pushed_tree() {
        let dir = scratch("identity");
        let path = dir.0.join(REQUEST);
        // A request as the gate renders it, so the two cannot drift apart.
        let (stage, selection) = (Stage::Manual, Selection::default());
        let request = Request {
            tree: "abc",
            stage: &stage,
            changed: &[],
            selection: &selection,
            cause: None,
            no_list: None,
            stack: Stack::Rust,
        };
        let text = render_request(&request, None).join("\n") + "\n";
        let before = request_identity(&path);
        assert_eq!(before, None);
        assert!(
            !asked_back(&path, before, Some("abc")),
            "absent stays absent"
        );
        write_atomic(&dir.0, REQUEST, &text).expect("write");
        assert!(asked_back(&path, before, Some("abc")), "absent → present");
        let first = request_identity(&path);
        assert!(
            !asked_back(&path, first, Some("abc")),
            "the same file is old"
        );
        assert!(
            !asked_back(&path, before, Some("abd")),
            "another tree's request"
        );
        assert!(!asked_back(&path, before, None), "no tree to bind");
        // The same text again is a new file: two asks in a row both count.
        write_atomic(&dir.0, REQUEST, &text).expect("rewrite");
        #[cfg(unix)]
        assert!(
            asked_back(&path, first, Some("abc")),
            "an identical rewrite"
        );
    }

    /// A runner killed by a signal is 128 + it, never folded into 1.
    #[cfg(unix)]
    #[test]
    fn a_signalled_runner_exits_128_plus_the_signal() {
        let args = Args {
            stack: Stack::Rust,
            full_flag: true,
            full_command: vec!["sh".into(), "-c".into(), "kill -TERM $$".into()],
        };
        assert_eq!(run_full(&args), 143);
        let failed = Args {
            full_command: vec!["sh".into(), "-c".into(), "exit 7".into()],
            ..args
        };
        assert_eq!(run_full(&failed), EXIT_FAILED);
    }

    #[test]
    fn the_stack_is_the_word_after_test_selected() {
        let words = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            Stack::of_command(&words("greengate test-selected rust -- cargo test")),
            Some(Stack::Rust)
        );
        assert_eq!(
            Stack::of_command(&words("./sel.sh test-selected vitest")),
            Some(Stack::Vitest)
        );
        assert_eq!(
            Stack::of_command(&words("greengate test-selected go")),
            None
        );
        assert_eq!(Stack::of_command(&words("cargo test")), None);
        assert_eq!(
            Stack::of_command(&words("greengate test-selected --full rust -- x")),
            Some(Stack::Rust)
        );
        assert_eq!(
            Stack::of_command(&words("greengate test-selected -- cargo rust")),
            None
        );
    }

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_command_line_names_a_stack_and_takes_the_full_suite_after_dashes() {
        let a = parse_args(&os(&["rust", "--", "cargo", "test", "--locked"])).unwrap();
        assert_eq!(a.stack, Stack::Rust);
        assert!(!a.full_flag);
        assert_eq!(a.full_command, ["cargo", "test", "--locked"]);
        assert!(parse_args(&os(&["vitest", "--full"])).unwrap().full_flag);
        assert!(parse_args(&os(&["pytest"]))
            .unwrap_err()
            .contains("Python and Go"));
        assert!(parse_args(&os(&[])).is_err());
        assert!(parse_args(&os(&["rust", "--fast"])).is_err());
    }

    /// The dispatcher's allowlist reads `SWITCHES`: each must be a flag
    /// `parse_args` takes, and any other is refused with today's text.
    #[test]
    fn each_listed_flag_is_parsed_by_test_selected() {
        for flag in SWITCHES {
            let got = parse_args(&os(&["rust", flag]));
            assert!(got.is_ok(), "test-selected refused its own {flag}");
        }
        assert_eq!(
            parse_args(&os(&["rust", "--fast"])).err().as_deref(),
            Some("unknown flag \"--fast\"")
        );
    }

    #[test]
    fn the_flag_beats_the_environment_which_beats_git_config() {
        let ask = |flag: bool, env, config| {
            full_requested([
                (flag.then_some("full"), "--full"),
                (env, SELECTION_ENV),
                (config, SELECTION_KEY),
            ])
        };
        assert_eq!(ask(true, Some("nope"), None), Ok(Some("--full")));
        assert_eq!(
            ask(false, Some("full"), Some("full")),
            Ok(Some(SELECTION_ENV))
        );
        assert_eq!(ask(false, None, Some("full")), Ok(Some(SELECTION_KEY)));
        assert_eq!(ask(false, Some(""), None), Ok(None));
        assert!(ask(false, Some("narrow"), None).is_err());
        assert!(ask(false, None, Some("ful")).is_err());
    }

    /// A line that exactly fills the width, followed by another word, must
    /// wrap, never underflow the room (a word is at most `WIDTH - 2` wide, so
    /// `a` plus one such word is exactly `WIDTH`).
    #[test]
    fn a_line_exactly_as_wide_as_the_width_wraps_cleanly() {
        let long = "x".repeat(WIDTH - 2);
        let lines = fit(&format!("a {long} q"));
        assert_eq!(lines[0].chars().count(), WIDTH, "{lines:?}");
        assert_eq!(lines[1], "  q", "{lines:?}");
        assert!(
            lines.iter().all(|l| l.chars().count() <= WIDTH),
            "{lines:?}"
        );
    }

    fn request_lines(n_changed: usize, cap: Option<usize>) -> Vec<String> {
        let changed: Vec<(String, String)> = (0..n_changed)
            .map(|i| {
                (
                    format!("crates/greengate-runtime/src/some/deeply/nested/module_{i}.rs"),
                    "+12 -3".to_string(),
                )
            })
            .collect();
        let selection = Selection {
            picks: vec![Pick {
                label: "greengate-runtime: unit tests under some::deeply::nested::module_0::".into(),
                expr: String::new(),
            }],
            full: None,
            unmapped: vec![Unmapped {
                path: changed[0].0.clone(),
                why: "integration tests in crates/greengate/tests, crates/greengate-fleet/tests may reach it".into(),
            }],
        };
        let stage = Stage::Commit;
        let tree = "0123456789abcdef0123456789abcdef01234567";
        render_request(
            &Request {
                tree,
                stage: &stage,
                changed: &changed,
                selection: &selection,
                cause: Some(format!("The answer in {ANSWER} is for tree ffffffffffffffffffffffffffffffffffffffff; the gated tree is {tree}. Update its first line.")),
                no_list: None,
                stack: Stack::Rust,
            },
            cap,
        )
    }

    #[test]
    fn the_request_fits_80_columns_and_ends_with_the_answer() {
        let lines = request_lines(300, Some(LIST_CAP));
        for l in &lines {
            assert!(
                l.chars().count() <= WIDTH,
                "{} columns: {l}",
                l.chars().count()
            );
        }
        assert!(lines.iter().any(|l| l.contains("... and 280 more")));
        let answer = lines.iter().position(|l| l == "## Answer").unwrap();
        assert!(lines.len() - answer <= 14, "the answer is the tail");
        // The undo hint wraps: check the words of the tail, not one line.
        let tail = lines[answer..]
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            tail.contains("git config --unset greengate.selection"),
            "{tail}"
        );
        assert!(lines
            .iter()
            .any(|l| l.contains("GREENGATE_SELECTION=full git commit")));
        // The file lists every changed path.
        assert_eq!(
            request_lines(300, None)
                .iter()
                .filter(|l| l.contains("module_"))
                .count(),
            300 + 2
        );
    }
}
