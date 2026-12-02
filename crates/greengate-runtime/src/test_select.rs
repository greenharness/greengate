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
//! Exit codes: 0 passed, 1 the selected tests failed (or a tool could not
//! judge), 2 usage, 3 an answer is needed, 4 a tool is missing.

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
/// Set by `External::execute` at pre-push: the pushed tip.
pub const PUSHED_COMMIT_ENV: &str = "GREENGATE_PUSHED_COMMIT";
/// Set by `External::execute`: the worktree the person works in, where the
/// answer is written (a rehearsal snapshot's source, else the root).
pub const WORKTREE_ENV: &str = "GREENGATE_WORKTREE";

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stack {
    Rust,
    Vitest,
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
            Stage::Push(_) => "GREENGATE_SELECTION=full git push ...",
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

pub fn parse_args(args: &[OsString]) -> Result<Args, String> {
    let (own, rest) = match args.iter().position(|a| a == "--") {
        Some(i) => (&args[..i], &args[i + 1..]),
        None => (args, &[][..]),
    };
    let mut stack = None;
    let mut full_flag = false;
    for a in own {
        let a = a.to_str().ok_or("arguments must be UTF-8")?;
        match a {
            "--full" => full_flag = true,
            "rust" if stack.is_none() => stack = Some(Stack::Rust),
            "vitest" if stack.is_none() => stack = Some(Stack::Vitest),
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
    flag: bool,
    env: Option<&str>,
    config: Option<&str>,
) -> Result<Option<&'static str>, String> {
    if flag {
        return Ok(Some("--full"));
    }
    for (value, source) in [(env, SELECTION_ENV), (config, SELECTION_KEY)] {
        match value.map(str::trim) {
            None | Some("") => continue,
            Some("full") => return Ok(Some(source)),
            Some(other) => return Err(format!("{source} is {other:?}; the one value is `full`")),
        }
    }
    Ok(None)
}

/// Wrap `line` to [`WIDTH`] columns, continuation lines indented by two. A
/// word longer than a line is shortened in its middle.
fn fit(line: &str, out: &mut Vec<String>) {
    let shorten = |w: &str, room: usize| -> String {
        let chars: Vec<char> = w.chars().collect();
        if chars.len() <= room {
            return w.to_string();
        }
        let keep = room.saturating_sub(3);
        let head = keep / 2;
        let tail = keep - head;
        let mut s: String = chars[..head].iter().collect();
        s.push_str("...");
        s.extend(&chars[chars.len() - tail..]);
        s
    };
    let mut cur = String::new();
    for word in line.split(' ') {
        let room = if cur.is_empty() {
            WIDTH
        } else {
            WIDTH - cur.chars().count() - 1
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
pub fn render_request(r: &Request, cap: Option<usize>) -> Vec<String> {
    let mut out = Vec::new();
    let short = &r.tree[..r.tree.len().min(12)];
    let n = r.selection.unmapped.len();
    let head = match r.no_list {
        Some(why) => format!("greengate: test-selected: no change list on {short} ({why})."),
        None => format!(
            "greengate: test-selected: the selector could not map {n} file{} on {short}.",
            if n == 1 { "" } else { "s" }
        ),
    };
    fit(&head, &mut out);
    out.push("# Test selection needed".into());
    out.push(format!("tree {}", r.tree));
    if let Some(cause) = &r.cause {
        fit(cause, &mut out);
    }
    out.push(format!("## Changed ({} files)", r.changed.len()));
    let shown = cap.unwrap_or(usize::MAX).min(r.changed.len());
    for (path, stat) in &r.changed[..shown] {
        fit(format!("{path}  {stat}").trim_end(), &mut out);
    }
    if shown < r.changed.len() {
        fit(
            &format!("... and {} more, see {REQUEST}", r.changed.len() - shown),
            &mut out,
        );
    }
    out.push("## Selected by the tool".into());
    if r.selection.picks.is_empty() {
        out.push("nothing".into());
    }
    for p in &r.selection.picks {
        fit(&p.label, &mut out);
    }
    if !r.selection.unmapped.is_empty() {
        out.push("## Could not map".into());
        for u in &r.selection.unmapped {
            fit(&format!("{}: {}", u.path, u.why), &mut out);
        }
    }
    out.push("## Answer".into());
    fit(
        &format!("Write {ANSWER}: first line `tree {}`, then", r.tree),
        &mut out,
    );
    match r.stack {
        Stack::Rust => {
            fit(
                "one test id per line as `cargo nextest list` prints it",
                &mut out,
            );
            fit(
                "(`<binary-id>`, `<binary-id> <test>`, or `<binary-id> <module>::`),",
                &mut out,
            );
            fit("or `none`.", &mut out);
        }
        Stack::Vitest => fit("one test file per line, or `none`.", &mut out),
    }
    fit(
        "greengate runs the tool's tests plus yours; an answer never removes one.",
        &mut out,
    );
    fit(
        &format!("Or run the whole suite: {}", r.stage.escape()),
        &mut out,
    );
    fit(
        "or git config greengate.selection full (undo: git config --unset greengate.selection).",
        &mut out,
    );
    out
}

/// Write `text` to `rel` under `worktree` through a temporary file and a
/// rename, and keep `.greengate/` out of git with its own `.gitignore`.
fn write_atomic(worktree: &Path, rel: &str, text: &str) -> std::io::Result<()> {
    let path = worktree.join(rel);
    let dir = path.parent().unwrap_or(worktree);
    std::fs::create_dir_all(dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        let tmp = dir.join(format!(".tmp-{}-gitignore", std::process::id()));
        std::fs::write(&tmp, "*\n")?;
        std::fs::rename(&tmp, &ignore)?;
    }
    let tmp = dir.join(format!(".tmp-{}-request", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &path)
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
    Context {
        stage,
        files,
        tree,
        worktree,
        index,
    }
}

/// `+a -d` per path at commit, from the committed index against `HEAD`.
fn numstat(ctx: &Context, files: &[String]) -> Vec<(String, String)> {
    let stats: Vec<(String, String)> = if ctx.stage == Stage::Commit {
        git_out(
            &["diff", "--cached", "--numstat", "HEAD"],
            ctx.index.as_ref(),
        )
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            let (a, d, p) = (f.next()?, f.next()?, f.next()?);
            Some((p.to_string(), format!("+{a} -{d}")))
        })
        .collect()
    } else {
        Vec::new()
    };
    files
        .iter()
        .map(|f| {
            let s = stats
                .iter()
                .find(|(p, _)| p == f)
                .map(|(_, s)| s.clone())
                .unwrap_or_default();
            (f.clone(), s)
        })
        .collect()
}

/// Run a child with no stdin, its output on ours; its exit code, or `None`
/// when it could not be started.
fn run(program: &str, args: &[String]) -> Option<i32> {
    let mut cmd = Command::new(crate::hooks::common::program(program));
    cmd.args(args).stdin(Stdio::null());
    let status = cmd.status().ok()?;
    Some(status.code().unwrap_or(EXIT_FAILED))
}

/// Run what `--` names, as the full suite.
fn run_full(args: &Args) -> i32 {
    let Some((program, rest)) = args.full_command.split_first() else {
        say("test-selected: the full suite needs its command after `--`");
        return EXIT_USAGE;
    };
    match run(program, rest) {
        Some(0) => EXIT_PASS,
        Some(_) => EXIT_FAILED,
        None => {
            say(&format!("test-selected: could not start {program}"));
            EXIT_TOOL
        }
    }
}

/// Every line greengate says goes to stderr; a closed pipe is not a panic.
fn say(line: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "{}", crate::ui::sanitize(line));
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

fn locked(args: &Args) -> bool {
    args.full_command.iter().any(|a| a == "--locked")
}

/// The command: parse, decide full or select, ask back when needed, run.
pub fn command(raw: &[OsString]) -> i32 {
    let started = std::time::Instant::now();
    let args = match parse_args(raw) {
        Ok(a) => a,
        Err(why) => {
            say(&format!("greengate test-selected: {why}"));
            let _ = std::io::Write::write_all(&mut std::io::stderr(), USAGE.as_bytes());
            return EXIT_USAGE;
        }
    };
    let env = std::env::var(SELECTION_ENV).ok();
    let config = crate::git::stdout(&["config", "--get", SELECTION_KEY]);
    match full_requested(args.full_flag, env.as_deref(), config.as_deref()) {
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
    let ctx = context();
    let Some(tree) = ctx.tree.clone() else {
        say("greengate test-selected: git could not name the gated tree");
        return EXIT_FAILED;
    };
    let (files, no_list) = match &ctx.files {
        Ok(f) => (f.clone(), None),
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
                return EXIT_FAILED;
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
                    &nextest_args("run", locked(&args), Some("all()")),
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
    // A path with a newline cannot travel in GREENGATE_FILES; it shows as
    // pieces no selector knows, and those are cannot-map below.
    let answer_path = ctx.worktree.join(ANSWER);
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
                _ => None,
            };
            let changed = numstat(&ctx, &files);
            let req = Request {
                tree: &tree,
                stage: &ctx.stage,
                changed: &changed,
                selection: &selection,
                cause,
                no_list,
                stack: args.stack,
            };
            let full_text = render_request(&req, None).join("\n") + "\n";
            if let Err(e) = write_atomic(&ctx.worktree, REQUEST, &full_text) {
                say(&format!("test-selected: could not write {REQUEST}: {e}"));
            }
            for line in render_request(&req, Some(LIST_CAP)) {
                say(&line);
            }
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
    let code = match args.stack {
        Stack::Rust => run_rust(&args, &mut selection, &ids),
        Stack::Vitest => run_vitest_selection(&selection, &ids, &tree, &ctx, &args),
    };
    summary(
        if answered > 0 {
            "select+answer"
        } else {
            "select"
        },
        selection.picks.len(),
        answered,
        selection.unmapped.len(),
        started,
    );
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

fn nextest_args(verb: &str, locked: bool, filter: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = vec!["nextest".into(), verb.into(), "--workspace".into()];
    if locked {
        a.push("--locked".into());
    }
    if verb == "run" {
        a.push("--no-tests=pass".into());
    } else {
        a.extend(["--message-format".into(), "oneline".into()]);
    }
    if let Some(f) = filter {
        a.extend(["-E".into(), f.into()]);
    }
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
    match run(program, args) {
        Some(0) => EXIT_PASS,
        Some(_) => EXIT_FAILED,
        None => EXIT_TOOL,
    }
}

fn run_rust(args: &Args, selection: &mut Selection, ids: &[String]) -> i32 {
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
            .args(nextest_args("list", locked(args), None))
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output();
        let listed = match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
            _ => {
                say("test-selected: `cargo nextest list` failed; the answered ids cannot be checked");
                return EXIT_FAILED;
            }
        };
        let unknown = rust::unknown_ids(ids, &listed);
        if !unknown.is_empty() {
            say(&format!(
                "test-selected: {} answered id{} match no test (see `cargo nextest list`):",
                unknown.len(),
                if unknown.len() == 1 { "" } else { "s" }
            ));
            for id in unknown {
                say(&format!("  {id}"));
            }
            return EXIT_ANSWER;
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
    match run("cargo", &nextest_args("run", locked(args), Some(&expr))) {
        Some(0) => EXIT_PASS,
        Some(_) => EXIT_FAILED,
        None => EXIT_TOOL,
    }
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
    args.extend(extra.iter().cloned());
    match run(&program, &args) {
        Some(0) => EXIT_PASS,
        Some(_) => EXIT_FAILED,
        None => {
            say("test-selected: vitest is missing: npm i -D vitest, or run the full suite with GREENGATE_SELECTION=full");
            EXIT_TOOL
        }
    }
}

fn run_vitest_selection(
    selection: &Selection,
    ids: &[String],
    tree: &str,
    ctx: &Context,
    args: &Args,
) -> i32 {
    let missing: Vec<&String> = ids.iter().filter(|f| !Path::new(f).is_file()).collect();
    if !missing.is_empty() {
        say("test-selected: answered test files that do not exist here:");
        for f in missing {
            say(&format!("  {f}"));
        }
        return EXIT_ANSWER;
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
        let _ = std::fs::remove_file(&report);
        if code != EXIT_PASS {
            return code;
        }
        if vitest::ran_nothing(selection.picks.len(), ran.unwrap_or(0)) && ids.is_empty() {
            // The silent empty selection (t02): ask, unless already answered.
            let answered = matches!(
                answer::read(&ctx.worktree.join(ANSWER), tree),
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
                    stage: &ctx.stage,
                    changed: &changed,
                    selection: &sel,
                    cause: None,
                    no_list: None,
                    stack: args.stack,
                };
                let text = render_request(&req, None).join("\n") + "\n";
                let _ = write_atomic(&ctx.worktree, REQUEST, &text);
                for line in render_request(&req, Some(LIST_CAP)) {
                    say(&line);
                }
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

    #[test]
    fn the_flag_beats_the_environment_which_beats_git_config() {
        assert_eq!(full_requested(true, Some("nope"), None), Ok(Some("--full")));
        assert_eq!(
            full_requested(false, Some("full"), Some("full")),
            Ok(Some(SELECTION_ENV))
        );
        assert_eq!(
            full_requested(false, None, Some("full")),
            Ok(Some(SELECTION_KEY))
        );
        assert_eq!(full_requested(false, Some(""), None), Ok(None));
        assert!(full_requested(false, Some("narrow"), None).is_err());
        assert!(full_requested(false, None, Some("ful")).is_err());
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
