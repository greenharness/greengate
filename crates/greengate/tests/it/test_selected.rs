//! `greengate test-selected`, Maintenance's test gate (ADR-0094), through
//! the commit and push hooks of a declared `test-selected` line.
//!
//! `cargo` is a fake on `PATH`: it answers `metadata` from the fixture's
//! shape, `nextest list` with a fixed list, and records every `nextest run`
//! it is asked for. What is under test is the selection, the ask-back and
//! the union, not nextest.

#![cfg(unix)]

use crate::common::{self, Repo};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// The fixture: crate `a` (lib, plus integration test binary `it`) and crate
/// `solo` (lib, no integration test reaches it).
fn repo() -> (Repo, PathBuf) {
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
        "pre-commit  test-selected  *.rs,Cargo.toml,Cargo.lock  block  {bin} test-selected rust -- {full}\n\
         pre-push    test-selected  *.rs,Cargo.toml,Cargo.lock  block  {bin} test-selected rust -- {full}\n",
        bin = env!("CARGO_BIN_EXE_greengate"),
        full = r.path("full.sh").display(),
    );
    r.stage("greengate.conf", &conf);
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
             'nextest run') echo \"run $*\" >> \"$log\" ;;\n\
             *) echo \"unexpected cargo $*\" >&2; exit 9 ;;\n\
             esac\n",
            log = r.path("calls.log").display(),
            meta = r.path("meta.json").display(),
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
    let push = |answer_here: bool| -> (i32, String) {
        let mut cmd = common::amont_cmd();
        cmd.env_remove("GREENGATE_SELECTION");
        cmd.args(["test-selected", "rust", "--", "cargo", "test"])
            .current_dir(&checkout)
            .env("PATH", path_with(&bin))
            .env("GREENGATE_PUSHED_COMMIT", &tip)
            .env("GREENGATE_WORKTREE", &r.dir)
            .stdin(Stdio::null());
        let _ = answer_here;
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
    let (code, out) = push(false);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains(&format!("tree {tip_tree}")), "{out}");
    assert!(out.contains("GREENGATE_SELECTION=full git push"), "{out}");
    // Written where the person works, never in the pushed-tree checkout.
    assert!(r.path(".greengate/test-selection-request.md").is_file());
    assert!(!checkout.join(".greengate").exists());
    answer(&r, &tip_tree, &["a::it"]);
    let (code, out) = push(true);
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
