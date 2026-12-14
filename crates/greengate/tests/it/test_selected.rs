//! `greengate test-selected`, Maintenance's test gate (ADR-0094), through
//! the commit and push hooks of a declared `test-selected` line.
//!
//! `cargo` is a fake on `PATH`: it answers `metadata` from the fixture's
//! shape, `nextest list` with a fixed list, and records every `nextest run`
//! it is asked for. What is under test is the selection, the ask-back and
//! the union, not nextest.

#![cfg(unix)]

use crate::common::{self, Repo};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The fixture: crate `a` (lib, plus integration test binary `it`) and crate
/// `solo` (lib, no integration test reaches it).
fn repo() -> (Repo, PathBuf) {
    repo_with("", "")
}

/// `repo()` with `head` lines before the declarations and `class` (`heavy `
/// or empty) before each command.
fn repo_with(head: &str, class: &str) -> (Repo, PathBuf) {
    let r = Repo::new();
    r.stage(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/a\", \"crates/solo\"]\n",
    );
    r.stage("crates/a/Cargo.toml", "[package]\nname = \"a\"\n");
    r.stage("crates/a/src/lib.rs", "pub mod x;\n");
    r.stage("crates/a/src/x.rs", "pub fn f() {}\n");
    r.stage("crates/a/tests/it/main.rs", "mod t;\n");
    r.stage("crates/a/tests/it/t.rs", "#[test] fn t1() {}\n");
    r.stage("crates/solo/Cargo.toml", "[package]\nname = \"solo\"\n");
    r.stage("crates/solo/src/lib.rs", "pub mod y;\n");
    r.stage("crates/solo/src/y.rs", "pub fn g() {}\n");
    let conf = format!(
        "{head}pre-commit  test-selected  *.rs,Cargo.toml,Cargo.lock  block  {class}{bin} test-selected rust -- {full}\n\
         pre-push    test-selected  *.rs,Cargo.toml,Cargo.lock  block  {class}{bin} test-selected rust -- {full}\n",
        bin = env!("CARGO_BIN_EXE_greengate"),
        full = r.path("full.sh").display(),
    );
    r.stage("greengate.conf", &crate::common::maintenance(&conf));
    r.commit("chore: seed");
    let out = common::amont_cmd()
        .arg("trust")
        .current_dir(&r.dir)
        .output()
        .expect("trust");
    assert!(out.status.success(), "trust");
    // The full suite: a script that leaves a mark.
    common::fixture_exec(
        &r.path("full.sh"),
        &format!(
            "#!/bin/sh\necho full >> {}\n",
            r.path("calls.log").display()
        ),
    );
    let bin = r.dir.join("fakebin");
    std::fs::create_dir_all(&bin).expect("fakebin");
    // `@ROOT@` is where cargo runs: the pushed-tree checkout at pre-push.
    let meta = format!(
        r#"{{"workspace_root":"{r}","packages":[{{"name":"a","manifest_path":"{r}/crates/a/Cargo.toml","targets":[{{"kind":["lib"],"name":"a"}},{{"kind":["test"],"name":"it"}}],"dependencies":[]}},{{"name":"solo","manifest_path":"{r}/crates/solo/Cargo.toml","targets":[{{"kind":["lib"],"name":"solo"}}],"dependencies":[]}}]}}"#,
        r = "@ROOT@"
    );
    std::fs::write(r.dir.join("meta.json"), meta).expect("meta");
    common::fixture_exec(
        &bin.join("cargo"),
        &format!(
            "#!/bin/sh\n\
             log={log}\n\
             case \"$1 $2\" in\n\
             'metadata '*) sed \"s|@ROOT@|$(pwd -P)|g\" {meta} ;;\n\
             'nextest --version') echo 'cargo-nextest 0.9.0' ;;\n\
             'nextest list') printf 'a::it t::t1\\na x::tests::u\\nsolo y::tests::v\\n' ;;\n\
             'nextest run') echo \"run $*\" >> \"$log\"; if [ -e {fail} ]; then exit 1; fi ;;\n\
             *) echo \"unexpected cargo $*\" >&2; exit 9 ;;\n\
             esac\n",
            log = r.path("calls.log").display(),
            meta = r.path("meta.json").display(),
            fail = r.path(".git/fail-run").display(),
        ),
    );
    (r, bin)
}

fn path_with(bin: &Path) -> String {
    format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

fn pre_commit(r: &Repo, bin: &Path, env: &[(&str, &str)]) -> (i32, String) {
    let mut cmd = common::amont_cmd();
    cmd.arg("--hooks-dir")
        .arg(r.path(".git/hooks"))
        .arg("pre-commit")
        .current_dir(&r.dir)
        .env("PATH", path_with(bin))
        .stdin(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("pre-commit");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn calls(r: &Repo) -> String {
    std::fs::read_to_string(r.path("calls.log")).unwrap_or_default()
}

fn staged_tree(r: &Repo) -> String {
    String::from_utf8_lossy(&r.git(&["write-tree"]).stdout)
        .trim()
        .to_string()
}

fn answer(r: &Repo, tree: &str, ids: &[&str]) {
    let mut body = format!("tree {tree}\n");
    for id in ids {
        body.push_str(&format!("- {id}\n"));
    }
    r.write(".greengate/test-selection.md", &body);
}

#[test]
fn a_change_no_integration_test_reaches_runs_its_module_only() {
    let (r, bin) = repo();
    r.stage("crates/solo/src/y.rs", "pub fn g() { let _ = 1; }\n");
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_eq!(code, 0, "{out}");
    let log = calls(&r);
    assert!(log.contains("package(=solo)"), "{log}");
    assert!(log.contains("test(/^y::/)"), "{log}");
    assert!(!log.contains("full"), "{log}");
    assert!(out.contains("test-selected: select selected=1"), "{out}");
}

#[test]
fn a_change_integration_tests_may_reach_asks_back_then_runs_the_union() {
    let (r, bin) = repo();
    r.stage("crates/a/src/x.rs", "pub fn f() { let _ = 2; }\n");
    let tree = staged_tree(&r);
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("# Test selection needed"), "{out}");
    assert!(out.contains(&format!("tree {tree}")), "{out}");
    assert!(
        out.contains("integration tests in crates/a/tests may reach it"),
        "{out}"
    );
    let request = std::fs::read_to_string(r.path(".greengate/test-selection-request.md"))
        .expect("the request is written");
    assert!(request.contains("## Answer"));
    assert_eq!(
        std::fs::read_to_string(r.path(".greengate/.gitignore")).expect("ignored"),
        "*\n"
    );
    assert!(!calls(&r).contains("run"), "nothing ran before the answer");

    // A stale answer is named as stale, and refused again.
    answer(&r, "ffffffffffffffffffffffffffffffffffffffff", &["a::it"]);
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_ne!(code, 0);
    assert!(out.contains("is for tree"), "{out}");
    assert!(
        out.contains("ffffffffffffffffffffffffffffffffffffffff"),
        "{out}"
    );

    // An id that matches no test refuses, naming it.
    answer(&r, &tree, &["a::nope"]);
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_ne!(code, 0);
    assert!(out.contains("a::nope"), "{out}");
    assert!(!calls(&r).contains("run"), "{}", calls(&r));

    // The answer for this tree: the union runs.
    answer(&r, &tree, &["a::it t::"]);
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_eq!(code, 0, "{out}");
    let log = calls(&r);
    assert!(log.contains("test(/^x::/)"), "the tool's pick: {log}");
    assert!(log.contains("binary_id(=a::it)"), "the answer's: {log}");
    assert!(out.contains("answered=1"), "{out}");
}

#[test]
fn none_answers_that_the_selection_is_enough() {
    let (r, bin) = repo();
    r.stage("crates/a/src/x.rs", "pub fn f() { let _ = 3; }\n");
    let tree = staged_tree(&r);
    r.write(
        ".greengate/test-selection.md",
        &format!("tree {tree}\nnone\n"),
    );
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(calls(&r).contains("test(/^x::/)"));
}

#[test]
fn the_escapes_run_the_full_suite_and_a_root_build_file_forces_it() {
    let (r, bin) = repo();
    r.stage("crates/a/src/x.rs", "pub fn f() { let _ = 4; }\n");
    let (code, out) = pre_commit(&r, &bin, &[("GREENGATE_SELECTION", "full")]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(calls(&r), "full\n");

    std::fs::remove_file(r.path("calls.log")).expect("reset");
    // Another tree: a pass on the same one would be vouched for, not rerun.
    r.stage("crates/a/src/x.rs", "pub fn f() { let _ = 44; }\n");
    r.git(&["config", "greengate.selection", "full"]);
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("git config --unset greengate.selection"),
        "{out}"
    );
    assert_eq!(calls(&r), "full\n");
    r.git(&["config", "--unset", "greengate.selection"]);

    std::fs::remove_file(r.path("calls.log")).expect("reset");
    r.git(&["reset", "-q"]);
    r.stage("Cargo.lock", "# lock\n");
    let (code, out) = pre_commit(&r, &bin, &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(calls(&r), "full\n");
}

#[test]
fn a_push_reads_the_answer_from_the_source_worktree_and_binds_the_tip_tree() {
    // The pre-push hook would first ask greengate's "gates have not run"
    // guard for stamps; this test drives the subcommand in the mode the hook
    // hands it: the pushed tip, a checkout of that tip as the cwd, and the
    // person's worktree as GREENGATE_WORKTREE.
    let (r, bin) = repo();
    r.git(&["checkout", "-q", "-b", "feat/x"]);
    r.stage("crates/a/src/x.rs", "pub fn f() { let _ = 5; }\n");
    r.commit("feat: unstamped");
    let tip = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    let tip_tree = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();
    r.git(&["checkout", "-q", "main"]);
    let checkout = r.dir.join("pushed-tree");
    let co = r.git(&[
        "worktree",
        "add",
        "-q",
        "--detach",
        checkout.to_str().unwrap(),
        &tip,
    ]);
    assert!(co.status.success(), "worktree for the tip");
    let push = || -> (i32, String) {
        let mut cmd = common::amont_cmd();
        cmd.env_remove("GREENGATE_SELECTION");
        cmd.args(["test-selected", "rust", "--", "cargo", "test"])
            .current_dir(&checkout)
            .env("PATH", path_with(&bin))
            .env("GREENGATE_PUSHED_COMMIT", &tip)
            .env("GREENGATE_WORKTREE", &r.dir)
            .stdin(Stdio::null());
        let out = cmd.output().expect("test-selected");
        (
            out.status.code().unwrap_or(-1),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let (code, out) = push();
    assert_eq!(code, 3, "{out}");
    assert!(out.contains(&format!("tree {tip_tree}")), "{out}");
    assert!(out.contains(PUSH_ESCAPE), "{out}");
    assert!(!out.contains("GREENGATE_SELECTION=full git push"), "{out}");
    // Written where the person works, never in the pushed-tree checkout.
    assert!(r.path(".greengate/test-selection-request.md").is_file());
    assert!(!checkout.join(".greengate").exists());
    answer(&r, &tip_tree, &["a::it"]);
    let (code, out) = push();
    assert_eq!(code, 0, "{out}");
    assert!(calls(&r).contains("binary_id(=a::it)"), "{}", calls(&r));
    r.git(&["worktree", "remove", "--force", checkout.to_str().unwrap()]);
}

/// Phase 2: in `maintenance`, the trusted blocking selector replaces the
/// built-in Rust suite, and `greengate list` says which source decided it.
#[test]
fn a_trusted_selector_replaces_cargo_test_in_maintenance() {
    let (r, _bin) = repo();
    let json = r.run(&["list", "--json"]);
    let out = json.output();
    assert!(out.contains("\"mode\":\"maintenance\""), "{out}");
    assert!(out.contains("replaced by test-selected"), "{out}");
}

/// The wiring itself: the real pre-push hook (gates inline) hands a declared
/// command the pushed tip and the person's worktree, so the request lands
/// where the person works and the answer binds the tip's tree.
#[test]
fn the_real_pre_push_hook_hands_the_tip_and_the_worktree() {
    let (r, bin) = repo();
    r.git(&["config", "greengate.pushGates", "inline"]);
    r.git(&["checkout", "-q", "-b", "feat/x"]);
    r.stage("crates/a/src/x.rs", "pub fn f() { let _ = 7; }\n");
    r.commit("feat: unstamped");
    let tip = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    let tip_tree = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();
    r.git(&["checkout", "-q", "main"]);
    let hook = || -> (i32, String) {
        let mut cmd = common::amont_cmd();
        cmd.env_remove("GREENGATE_SELECTION");
        let mut child = cmd
            .arg("--hooks-dir")
            .arg(r.path(".git/hooks"))
            .arg("pre-push")
            .current_dir(&r.dir)
            .env("PATH", path_with(&bin))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn");
        let line = format!(
            "refs/heads/feat/x {tip} refs/heads/feat/x {}\n",
            "0".repeat(40)
        );
        child
            .stdin
            .as_mut()
            .expect("stdin")
            .write_all(line.as_bytes())
            .expect("write");
        let out = child.wait_with_output().expect("wait");
        (
            out.status.code().unwrap_or(-1),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let (code, out) = hook();
    assert_ne!(code, 0, "the unmapped push must be refused: {out}");
    assert!(out.contains(&format!("tree {tip_tree}")), "{out}");
    assert!(r.path(".greengate/test-selection-request.md").is_file());
    answer(&r, &tip_tree, &["a::it"]);
    let (code, out) = hook();
    assert_eq!(code, 0, "{out}");
    assert!(calls(&r).contains("binary_id(=a::it)"), "{}", calls(&r));
}

/// Phase 2: a declared `cargo-test` that always fails does not run once the
/// trusted blocking selector replaces it (a skip, never a pairing), and the
/// stage says which source decided. Without the selector it blocks.
#[test]
fn the_replaced_suite_is_skipped_not_paired() {
    let failing = "pre-commit  cargo-test  *.probe  block  false\n";
    // The selector's own work is not under test: a script that passes, whose
    // arguments name the stack the way the real declaration does.
    let selector = "pre-commit  test-selected  *.probe  block  ./sel.sh test-selected rust\n";
    let seed = |r: &Repo, conf: &str| {
        r.stage("greengate.conf", &crate::common::maintenance(conf));
        r.stage("a.probe", "x\n");
        r.stage("sel.sh", "#!/bin/sh\nexit 0\n");
        common::fixture_exec(&r.path("sel.sh"), "#!/bin/sh\nexit 0\n");
        let t = r.run(&["trust"]);
        assert!(t.passed(), "{}", t.output());
    };

    let control = Repo::new();
    seed(&control, failing);
    let blocked = control.hook("pre-commit", &[]);
    assert!(!blocked.passed(), "{}", blocked.output());

    let r = Repo::new();
    seed(&r, &format!("{failing}{selector}"));
    let run = r.hook("pre-commit", &[]);
    assert!(run.passed(), "{}", run.output());
    assert!(
        run.says("replaced by test-selected") && run.says("pre-commit-cargo-test"),
        "{}",
        run.output()
    );

    // Rnd drops the selector too, and says the mode did.
    let rnd = Repo::new();
    seed(&rnd, &format!("set mode rnd\n{failing}{selector}"));
    let run = rnd.hook("pre-commit", &[]);
    assert!(run.passed(), "{}", run.output());
    assert!(run.says("skipped by mode rnd"), "{}", run.output());
    assert!(run.says("pre-commit-test-selected"), "{}", run.output());
}

/// Phase 2: the replacement is a skip, so the tree's stamps carry
/// `test-selected` and never `cargo-test`: a pairing would stamp it (and the
/// signed attestation would name it, which lets CI skip its full suite).
#[test]
fn a_maintenance_pass_stamps_the_selector_and_never_the_full_suite() {
    let r = Repo::new();
    r.stage(
        "greengate.conf",
        &crate::common::maintenance(
            "pre-commit  cargo-test  *.probe  block  false\n\
         pre-commit  test-selected  *.probe  block  ./sel.sh test-selected rust\n",
        ),
    );
    common::fixture_exec(&r.path("sel.sh"), "#!/bin/sh\nexit 0\n");
    r.stage("sel.sh", "#!/bin/sh\nexit 0\n");
    r.stage("a.probe", "x\n");
    r.commit("chore: seed");
    for verb in ["trust", "init"] {
        let out = common::amont_cmd()
            .arg(verb)
            .current_dir(&r.dir)
            .stdin(Stdio::null())
            .output()
            .expect("greengate");
        assert!(out.status.success(), "greengate {verb} failed");
    }
    let run = common::amont_cmd()
        .args(["run", "--stamp"])
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .output()
        .expect("run --stamp");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{said}");
    let stamps = common::amont_cmd()
        .args(["stamps", "--json"])
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .output()
        .expect("stamps");
    let stamps = String::from_utf8_lossy(&stamps.stdout).into_owned();
    assert!(
        stamps.contains("\"pre-commit-test-selected\":\"stamped\""),
        "{stamps}"
    );
    assert!(
        !stamps.contains("\"pre-commit-cargo-test\":\"stamped\""),
        "the replaced suite must not be stamped: {stamps}"
    );
}

// ---- t16: the push twin through `greengate land`, and the full escape ----

/// The command of a push-stage request's escape line, which wraps after it.
const PUSH_ESCAPE: &str = "Or run the whole suite: `GREENGATE_SELECTION=full greengate land`";

/// A bare `origin` inside `.git` holding `main`, the hooks installed, and
/// the repository switched to `feat/x`.
fn with_origin(r: &Repo) -> PathBuf {
    let bare = r.path(".git/bare");
    std::fs::create_dir_all(&bare).expect("mkdir bare");
    crate::land::plain_git(
        &bare,
        &["init", "--bare", "-q", "--initial-branch=main", "."],
    );
    r.git(&["remote", "add", "origin", bare.to_str().expect("utf8")]);
    crate::land::plain_git(&r.dir, &["push", "-q", "origin", "main"]);
    r.git(&["config", "branch.autoSetupMerge", "false"]);
    crate::tree_gates::trust_and_install(r);
    r.git(&["switch", "-q", "-c", "feat/x"]);
    bare
}

/// The host knobs of a run on a host with one slot in `slots`, as
/// `busy_defers` sets them.
fn on_host(cmd: &mut std::process::Command, slots: &Path) {
    cmd.env_remove("GREENHARNESS_HOST_SLOT")
        .env_remove("GREENGATE_ON_BUSY")
        .env("GREENGATE_IDLE_LOAD_SCALE", "1")
        .env("GREENHARNESS_SLOT_DIR", slots)
        .env("GREENGATE_HOST_SLOTS", "1");
}

/// `greengate land` in `r`, with the fake `cargo` first on `PATH`, on a host
/// of one slot in `slots` when given.
fn land(r: &Repo, bin: &Path, slots: Option<&Path>, env: &[(&str, &str)]) -> (i32, String) {
    let out = land_output(r, bin, slots, env, &[]);
    (out.status.code().unwrap_or(-1), combined(&out))
}

/// `greengate land <extra>` as [`land`] runs it, its streams kept apart.
fn land_output(
    repo: &Repo,
    bin: &Path,
    slots: Option<&Path>,
    env: &[(&str, &str)],
    extra: &[&str],
) -> std::process::Output {
    let mut cmd = common::amont_cmd();
    cmd.env_remove("GREENGATE_SELECTION");
    cmd.arg("land")
        .args(extra)
        .current_dir(&repo.dir)
        .env("PATH", path_with(bin))
        .stdin(Stdio::null());
    if let Some(slots) = slots {
        on_host(&mut cmd, slots);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output().expect("land")
}

/// The last line `out` printed on stderr.
fn last_stderr_line(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .last()
        .unwrap_or("")
        .to_string()
}

/// What an ask-back at land ends on (t22).
const ANSWER_LINE: &str = "answer in .greengate/test-selection.md, then run: greengate land";

/// A child's stdout then stderr, as one text.
fn combined(out: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `feat/x` on the bare remote, `None` when the ref is absent. Any other
/// failure of git panics, so "nothing was pushed" never rests on a broken
/// read.
fn remote_tip(bare: &Path) -> Option<String> {
    let mut cmd = std::process::Command::new("git");
    cmd.args(["rev-parse", "--verify", "-q", "refs/heads/feat/x"])
        .current_dir(bare)
        .stdin(Stdio::null());
    Repo::strip_git_env_impl(&mut cmd);
    let out = cmd.output().expect("git");
    match out.status.code() {
        Some(0) => Some(String::from_utf8_lossy(&out.stdout).trim().to_string()),
        Some(1) => None,
        _ => panic!("git rev-parse on the bare remote: {}", combined(&out)),
    }
}

/// A host-slot directory removed when the test ends, on a panic too.
struct SlotDir(PathBuf);

impl Drop for SlotDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0); // best-effort: a scratch dir
    }
}

fn rev(r: &Repo, what: &str) -> String {
    String::from_utf8_lossy(&r.git(&["rev-parse", what]).stdout)
        .trim()
        .to_string()
}

/// The stamp tokens on `tree`'s gate note.
fn tree_stamps(r: &Repo, tree: &str) -> String {
    let note = r.git(&["notes", "--ref", "greengate-gate", "show", tree]);
    String::from_utf8_lossy(&note.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_string()
}

/// t16: `GREENGATE_SELECTION=full greengate land` on a tip no hook saw (a
/// rebase or an amend reaches the push the same way) runs the declared full
/// suite instead of asking back, lands the branch, and stamps the pass under
/// `test-selected`: the escape is a pass of the same gate, never a full-suite
/// id CI could skip on.
#[test]
fn the_full_escape_lands_and_stamps_test_selected() {
    let (repo, bin) = repo();
    let bare = with_origin(&repo);
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 17; }\n");
    repo.commit("feat: unstamped");
    let tip = rev(&repo, "HEAD");
    let tree = rev(&repo, "HEAD^{tree}");

    let (code, out) = land(&repo, &bin, None, &[("GREENGATE_SELECTION", "full")]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(remote_tip(&bare), Some(tip), "{out}");
    assert_eq!(calls(&repo), "full\n", "the full suite, once: {out}");
    assert!(!repo.path(".greengate/test-selection-request.md").exists());
    let stamps = tree_stamps(&repo, &tree);
    assert!(stamps.contains("pre-push-test-selected"), "{stamps}\n{out}");
    assert!(!stamps.contains("cargo-test"), "{stamps}");
}

/// t16: the push twin asks back through `greengate land`. A busy host
/// defers the commit gate (`onBusy defer`): the pre-commit hook runs here by
/// hand on a held slot, says so and stamps nothing, and the commit only
/// records the tree, as `git commit` would after that hook.
///
/// Land's pre-stage waits for a slot rather than defer (ADR-0013): the slot
/// stays held into the first land, past `slotWait`, and is released once land
/// queues. The twin then runs, and the unmapped tip is refused before
/// `git push`: exit 1, the request bound to the tip's tree and written in the
/// person's worktree, nothing run, nothing on the remote. A stale answer is
/// refused the same way. The answer for the tip's tree lands the branch, runs
/// the union, and stamps `pre-push-test-selected`, never the full suite.
#[test]
fn a_deferred_commit_asks_back_at_land_and_lands_on_the_answer() {
    use crate::busy_defers::{release_after, slot_dir, Holder};
    let (repo, bin) = repo_with("set onBusy defer\nset slotWait 1\n", "heavy ");
    let bare = with_origin(&repo);
    let slot_dir = SlotDir(slot_dir("t16"));
    let slots = slot_dir.0.as_path();
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 18; }\n");
    let holder = Holder::hold(&slots.join("slot-0"));
    let mut cmd = common::amont_cmd();
    cmd.arg("--hooks-dir")
        .arg(repo.path(".git/hooks"))
        .arg("pre-commit")
        .current_dir(&repo.dir)
        .env("PATH", path_with(&bin))
        .stdin(Stdio::null());
    on_host(&mut cmd, slots);
    let out = cmd.output().expect("pre-commit");
    let said = combined(&out);
    assert!(out.status.success(), "a deferral never blocks: {said}");
    assert!(said.contains("deferred to CI"), "{said}");
    repo.commit("feat: deferred at commit");
    assert_eq!(calls(&repo), "", "deferred, not run: {said}");
    let tip = rev(&repo, "HEAD");
    let tree = rev(&repo, "HEAD^{tree}");

    let releaser = release_after(holder, slots, 1);
    let (code, out) = land(&repo, &bin, Some(slots), &[]);
    releaser.join().expect("releaser");
    assert_eq!(code, 5, "the unmapped push asks for an answer: {out}");
    assert_eq!(out.lines().last(), Some(ANSWER_LINE), "{out}");
    assert!(
        !out.contains("deferring it here too"),
        "never deferred: {out}"
    );
    assert!(out.contains("for a host slot"), "land waited: {out}");
    assert!(out.contains("# Test selection needed"), "{out}");
    assert!(out.contains(&format!("tree {tree}")), "{out}");
    assert!(out.contains(PUSH_ESCAPE), "{out}");
    assert!(!out.contains("GREENGATE_SELECTION=full git push"), "{out}");
    assert!(out.contains("nothing was pushed"), "{out}");
    assert!(repo.path(".greengate/test-selection-request.md").is_file());
    assert_eq!(remote_tip(&bare), None, "nothing was pushed: {out}");
    assert_eq!(calls(&repo), "", "nothing ran before the answer: {out}");

    // An answer bound to another tree is named stale and refused again.
    let stale = "f".repeat(tree.len());
    answer(&repo, &stale, &["a::it"]);
    let (code, out) = land(&repo, &bin, Some(slots), &[]);
    assert_eq!(code, 5, "a stale answer asks again: {out}");
    assert!(out.contains("is for tree"), "{out}");
    assert!(out.contains(&stale), "{out}");
    assert_eq!(remote_tip(&bare), None, "nothing was pushed: {out}");
    assert_eq!(calls(&repo), "", "nothing ran on a stale answer: {out}");

    answer(&repo, &tree, &["a::it"]);
    let (code, out) = land(&repo, &bin, Some(slots), &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(remote_tip(&bare), Some(tip), "{out}");
    let log = calls(&repo);
    assert!(log.contains("test(/^x::/)"), "the tool's pick: {log}");
    assert!(log.contains("binary_id(=a::it)"), "the answer's: {log}");
    assert!(!log.contains("full"), "{log}");
    let stamps = tree_stamps(&repo, &tree);
    assert!(stamps.contains("pre-push-test-selected"), "{stamps}\n{out}");
    assert!(!stamps.contains("cargo-test"), "{stamps}");
}

// ---- t22: what land says on an ask-back ----

/// t22: an unstamped tip that asks back exits 5 with `answer-needed`. stderr
/// ends on where to answer and the same land; with `--json` stdout is one
/// document. With the answer written, tests that fail are a refusal (1),
/// though the request for that tree is still on disk; then they pass and it
/// lands.
#[test]
fn an_ask_back_at_land_exits_5_and_ends_on_the_answer_file() {
    let (repo, bin) = repo();
    let bare = with_origin(&repo);
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 22; }\n");
    repo.commit("feat: unstamped");
    let tip = rev(&repo, "HEAD");
    let tree = rev(&repo, "HEAD^{tree}");

    let out = land_output(&repo, &bin, None, &[], &["--json"]);
    let said = combined(&out);
    assert_eq!(out.status.code(), Some(5), "{said}");
    assert_eq!(last_stderr_line(&out), ANSWER_LINE, "{said}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("the request is in .greengate/test-selection-request.md"),
        "{stderr}"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.lines().count(), 1, "one JSON document: {stdout}");
    assert!(stdout.contains("\"status\":\"answer-needed\""), "{stdout}");
    assert!(
        !stdout.contains("answer in"),
        "the line is stderr's: {stdout}"
    );
    assert_eq!(remote_tip(&bare), None, "nothing was pushed: {said}");

    // Asked again with no answer: the same identical request is a new file.
    let (code, out) = land(&repo, &bin, None, &[]);
    assert_eq!(code, 5, "{out}");

    answer(&repo, &tree, &["a::it"]);
    std::fs::write(repo.path(".git/fail-run"), "").expect("fail mark");
    let out = land_output(&repo, &bin, None, &[], &[]);
    let said = combined(&out);
    assert_eq!(out.status.code(), Some(1), "failing tests refuse: {said}");
    assert!(last_stderr_line(&out).starts_with("refused "), "{said}");
    assert!(!said.contains(ANSWER_LINE), "{said}");
    assert!(repo.path(".greengate/test-selection-request.md").is_file());

    std::fs::remove_file(repo.path(".git/fail-run")).expect("unfail");
    let (code, out) = land(&repo, &bin, None, &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(remote_tip(&bare), Some(tip), "{out}");
}

/// t22: a detached land that asks back records `answer-needed` in its
/// receipt, and `land --wait` exits 5 and ends on the answer line.
#[test]
fn a_detached_ask_back_waits_to_exit_5_and_says_what_to_answer() {
    let (repo, bin) = repo();
    let bare = with_origin(&repo);
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 28; }\n");
    repo.commit("feat: unstamped");
    let launched = land_output(&repo, &bin, None, &[], &["--detach", "--json"]);
    let said = combined(&launched);
    assert_eq!(launched.status.code(), Some(0), "{said}");
    let stdout = String::from_utf8_lossy(&launched.stdout);
    let receipt = stdout
        .split("\"receipt\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a receipt path")
        .to_string();
    let mut cmd = common::amont_cmd();
    cmd.args(["land", "--wait", &receipt])
        .current_dir(&repo.dir)
        .env("PATH", path_with(&bin))
        .stdin(Stdio::null());
    let waited = cmd.output().expect("wait");
    let said = combined(&waited);
    assert_eq!(waited.status.code(), Some(5), "{said}");
    assert_eq!(last_stderr_line(&waited), ANSWER_LINE, "{said}");
    let stdout = String::from_utf8_lossy(&waited.stdout);
    assert!(
        !stdout.contains("answer in"),
        "the line is stderr's: {stdout}"
    );
    let body = std::fs::read_to_string(&receipt).expect("receipt");
    assert!(body.contains("\"status\":\"answer-needed\""), "{body}");
    assert_eq!(remote_tip(&bare), None, "nothing was pushed: {said}");
}

/// t22: an answer naming a test id nextest does not list asks back again,
/// and the request file itself names the id to fix.
#[test]
fn an_unknown_answered_id_rewrites_the_request_with_it() {
    let (repo, bin) = repo();
    let _bare = with_origin(&repo);
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 23; }\n");
    repo.commit("feat: unstamped");
    let tree = rev(&repo, "HEAD^{tree}");
    answer(&repo, &tree, &["a::nope"]);
    let (code, out) = land(&repo, &bin, None, &[]);
    assert_eq!(code, 5, "{out}");
    assert_eq!(out.lines().last(), Some(ANSWER_LINE), "{out}");
    let request = std::fs::read_to_string(repo.path(".greengate/test-selection-request.md"))
        .expect("request");
    assert!(
        request.contains("1 answered id in .greengate/test-selection.md match no test: a::nope."),
        "{request}"
    );
    assert!(request.contains(&format!("tree {tree}")), "{request}");
}

/// t22: a new branch whose two commits both touch `x.rs` lists it once in
/// the request.
#[test]
fn a_file_two_pushed_commits_touch_is_listed_once() {
    let (repo, bin) = repo();
    let _bare = with_origin(&repo);
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 24; }\n");
    repo.commit("feat: one");
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 25; }\n");
    repo.commit("feat: two");
    let (code, out) = land(&repo, &bin, None, &[]);
    assert_eq!(code, 5, "{out}");
    let request = std::fs::read_to_string(repo.path(".greengate/test-selection-request.md"))
        .expect("request");
    assert!(request.contains("## Changed (1 files)"), "{request}");
    assert_eq!(
        request.matches("crates/a/src/x.rs").count(),
        2,
        "listed, then unmapped: {request}"
    );
}

/// t22: a `warn` selector's request is advice. When it asks back and a
/// blocking gate after it fails, land refuses (1), never `answer-needed`.
#[test]
fn a_warn_selector_asking_back_leaves_another_failure_a_refusal() {
    let (repo, bin) = repo_with("severity pre-push-test-selected warn\n", "");
    // A blocking gate declared after the selector, so it runs second.
    let conf = std::fs::read_to_string(repo.path("greengate.conf")).expect("conf");
    repo.stage(
        "greengate.conf",
        &format!("{conf}pre-push    zz-red  *.rs  block  false\n"),
    );
    repo.commit("chore: a red gate after the selector");
    let out = common::amont_cmd()
        .arg("trust")
        .current_dir(&repo.dir)
        .output()
        .expect("trust");
    assert!(out.status.success(), "trust");
    let _bare = with_origin(&repo);
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 26; }\n");
    repo.commit("feat: unstamped");
    let (code, out) = land(&repo, &bin, None, &[]);
    assert!(
        repo.path(".greengate/test-selection-request.md").is_file(),
        "the selector asked: {out}"
    );
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains(ANSWER_LINE), "{out}");
}

/// t22: `GREENGATE_SELECTION=full greengate rehearse --wait` on a tip no hook
/// saw runs the declared full suite once, writes no request, and stamps the
/// pass under `test-selected`. A guard: it already worked.
#[test]
fn the_full_escape_rehearses_and_stamps_test_selected() {
    let (repo, bin) = repo();
    let _bare = with_origin(&repo);
    repo.stage("crates/a/src/x.rs", "pub fn f() { let _ = 27; }\n");
    repo.commit("feat: unstamped");
    let tree = rev(&repo, "HEAD^{tree}");
    let mut cmd = common::amont_cmd();
    cmd.args(["rehearse", "--wait"])
        .current_dir(&repo.dir)
        .env("PATH", path_with(&bin))
        .env("GREENGATE_SELECTION", "full")
        .stdin(Stdio::null());
    let out = cmd.output().expect("rehearse");
    let said = combined(&out);
    assert_eq!(out.status.code(), Some(0), "{said}");
    assert_eq!(calls(&repo), "full\n", "the full suite, once: {said}");
    assert!(!repo.path(".greengate/test-selection-request.md").exists());
    let stamps = tree_stamps(&repo, &tree);
    assert!(
        stamps.contains("pre-push-test-selected"),
        "{stamps}\n{said}"
    );
    assert!(!stamps.contains("cargo-test"), "{stamps}");
}
