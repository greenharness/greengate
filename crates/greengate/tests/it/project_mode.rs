//! `set mode rnd` (decisions ADR-0094): the test gates are dropped at both
//! stages, the hooks and `run --stamp` stop owing them, and only a trusted
//! manifest applies the mode. The parser and the fold are unit-tested beside
//! themselves (`manifest.rs`, `project_mode.rs`).

use crate::common;
use common::Repo;

/// A commit-time move of the Rust suite (amont declares one) whose command
/// always fails: if it runs, the stage blocks.
const FAILING_SUITE: &str = "pre-commit  cargo-test  *  block  false\n";

fn write_manifest(r: &Repo, body: &str) {
    r.stage("greengate.conf", body);
}

fn trust(r: &Repo) {
    let run = r.run(&["trust"]);
    assert!(
        run.passed(),
        "could not trust the manifest: {}",
        run.output()
    );
}

fn list_json(r: &Repo) -> String {
    let run = r.run(&["list", "--json"]);
    assert!(run.passed(), "{}", run.output());
    run.stdout
}

/// In `rnd` a declared commit-time test gate does not run, and the stage
/// says which mode dropped it.
#[test]
fn rnd_drops_a_declared_commit_time_suite() {
    let r = Repo::new();
    write_manifest(&r, &format!("set mode rnd\n{FAILING_SUITE}"));
    trust(&r);
    let run = r.hook("pre-commit", &[]);
    assert!(
        run.passed(),
        "the suite must not run in rnd: {}",
        run.output()
    );
    assert!(
        run.says("skipped by mode rnd") && run.says("pre-commit-cargo-test"),
        "{}",
        run.output()
    );
}

/// Without the key the same declaration runs, and blocks: the mode, not
/// something else, is what dropped it above.
#[test]
fn without_the_key_the_suite_runs() {
    let r = Repo::new();
    write_manifest(&r, FAILING_SUITE);
    trust(&r);
    let run = r.hook("pre-commit", &[]);
    assert!(
        !run.passed(),
        "the failing suite must block: {}",
        run.output()
    );
}

/// `run --stamp` stamps every gate the hooks owe; in `rnd` that list leaves
/// the test gates out (`run_stamp::default_gates`), so a failing suite does
/// not fail the stamp.
#[test]
fn rnd_does_not_owe_the_dropped_gate() {
    let r = Repo::new();
    write_manifest(&r, &format!("set mode rnd\n{FAILING_SUITE}"));
    trust(&r);
    r.commit("chore: manifest");
    let rnd = r.run(&["run", "--stamp"]);
    // 0 (every owed gate stamped) or 4 (one had nothing to judge in a bare
    // scratch repository); never 1 (a gate failed) nor 2 (refused).
    assert!(
        matches!(rnd.code, 0 | 4),
        "no owed gate may fail in rnd: {}",
        rnd.output()
    );

    let maintenance_repo = Repo::new();
    write_manifest(&maintenance_repo, FAILING_SUITE);
    trust(&maintenance_repo);
    maintenance_repo.commit("chore: manifest");
    let maint = maintenance_repo.run(&["run", "--stamp"]);
    assert_eq!(
        maint.code,
        1,
        "the suite is owed without a mode: {}",
        maint.output()
    );
}

/// `list --json` names the mode in effect and the declared one; the dropped
/// built-ins say why. Untrusted, the declared `rnd` is not applied, and
/// `list` says so with the step that applies it.
#[test]
fn list_names_the_mode_and_an_untrusted_one_is_not_applied() {
    let r = Repo::new();
    write_manifest(&r, "set mode rnd\n");
    let untrusted = list_json(&r);
    assert!(
        untrusted.contains("\"mode\":\"maintenance\""),
        "{untrusted}"
    );
    assert!(
        untrusted.contains("\"mode_declared\":\"rnd\""),
        "{untrusted}"
    );
    let text = r.run(&["list"]);
    assert!(
        text.says("declares rnd, not trusted, so not applied"),
        "{}",
        text.output()
    );

    trust(&r);
    let trusted = list_json(&r);
    assert!(trusted.contains("\"mode\":\"rnd\""), "{trusted}");
    assert!(trusted.contains("skipped via mode rnd"), "{trusted}");
    let text = r.run(&["list"]);
    assert!(text.says("rnd  (greengate.conf)"), "{}", text.output());
}

/// Untrusted, the stage banner says the declared mode is not applied, and
/// the suite runs.
#[test]
fn an_untrusted_rnd_is_announced_at_the_stage_and_not_applied() {
    let r = Repo::new();
    write_manifest(&r, &format!("set mode rnd\n{FAILING_SUITE}"));
    let run = r.hook("pre-commit", &[]);
    assert!(
        run.says("declares rnd, not trusted, so not applied"),
        "{}",
        run.output()
    );
    assert!(!run.says("skipped by mode rnd"), "{}", run.output());
}

/// A repository without the key: `mode` is `maintenance`, nothing declared,
/// and no mode line in the text.
#[test]
fn no_key_is_maintenance_and_prints_no_mode_line() {
    let r = Repo::new();
    let json = list_json(&r);
    assert!(json.contains("\"mode\":\"maintenance\""), "{json}");
    assert!(json.contains("\"mode_declared\":null"), "{json}");
    let text = r.run(&["list"]);
    assert!(!text.says("\nmode "), "{}", text.output());
}

/// A bad value is a broken line, loud at the stage, and the mode stays
/// `maintenance`.
#[test]
fn a_bad_value_is_a_broken_line() {
    let r = Repo::new();
    write_manifest(&r, "set mode fast\n");
    trust(&r);
    let json = list_json(&r);
    assert!(json.contains("\"mode\":\"maintenance\""), "{json}");
    let run = r.hook("pre-commit", &[]);
    assert!(
        run.says("the value is `rnd` or `maintenance`"),
        "{}",
        run.output()
    );
}
