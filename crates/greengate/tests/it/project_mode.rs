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
    assert_eq!(mode_lines(&run.output()), 1, "{}", run.output());
}

/// Without the key the same declaration runs, and blocks: the mode, not
/// something else, is what dropped it above.
#[test]
fn without_the_key_the_suite_runs() {
    let r = Repo::new();
    write_manifest(&r, &format!("set mode maintenance\n{FAILING_SUITE}"));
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
    write_manifest(
        &maintenance_repo,
        &format!("set mode maintenance\n{FAILING_SUITE}"),
    );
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

/// A trusted manifest with no `set mode` line is `rnd`, and the stage says so
/// on stderr; an explicit key says nothing of the kind.
#[test]
fn a_trusted_manifest_without_the_key_defaults_to_rnd_and_says_so() {
    let keyless = Repo::new();
    write_manifest(&keyless, FAILING_SUITE);
    trust(&keyless);
    let json = list_json(&keyless);
    assert!(json.contains("\"mode\":\"rnd\""), "{json}");
    assert!(json.contains("\"mode_declared\":null"), "{json}");
    let run = keyless.hook("pre-commit", &[]);
    assert!(run.passed(), "the suite is dropped: {}", run.output());
    for line in [
        "mode rnd (default: greengate.conf has no set mode line)",
        "  \"set mode maintenance\" runs tests at push; \"set mode rnd\" hides this",
    ] {
        assert!(run.says(line), "{}", run.output());
        assert!(line.len() <= 80, "{line}");
    }
    assert!(!run.stderr.contains("\u{1b}["), "{}", run.stderr);

    let explicit = Repo::new();
    write_manifest(&explicit, &format!("set mode rnd\n{FAILING_SUITE}"));
    trust(&explicit);
    let run = explicit.hook("pre-commit", &[]);
    assert!(!run.says("(default:"), "{}", run.output());
}

/// Untrusted, a manifest that sets no mode and carries policy is
/// `maintenance`, and the stage says the manifest is not trusted.
#[test]
fn an_untrusted_manifest_without_the_key_is_maintenance() {
    let untrusted = Repo::new();
    write_manifest(&untrusted, &format!("skip yamllint\n{FAILING_SUITE}"));
    let json = list_json(&untrusted);
    assert!(json.contains("\"mode\":\"maintenance\""), "{json}");
    let run = untrusted.hook("pre-commit", &[]);
    assert!(!run.passed(), "{}", run.output());
    assert!(
        run.says("mode maintenance (manifest not trusted:"),
        "{}",
        run.output()
    );
    assert!(!run.says("(default:"), "{}", run.output());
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

/// How many times `text` says `skipped by mode rnd`.
fn mode_lines(text: &str) -> usize {
    text.matches("skipped by mode rnd").count()
}

/// The pre-push stage asks for its checks more than once (the stamps it
/// owes, the audits, the run itself); it says what the mode dropped once.
#[test]
fn rnd_says_its_drop_once_per_stage() {
    let fx = crate::land::fixture("feat/x");
    let repo = &fx.r;
    write_manifest(repo, "set mode rnd\n");
    repo.stage(
        "Cargo.toml",
        "[package]\nname = \"x\"\nversion = \"0.1.0\"\n",
    );
    repo.stage("src/lib.rs", "pub fn f() {}\n");
    trust(repo);
    repo.commit("feat: rnd");
    let tip = crate::land::head(&fx);
    let line = format!(
        "refs/heads/feat/x {tip} refs/heads/feat/x {}\n",
        "0".repeat(40)
    );
    let mut cmd = common::amont_cmd();
    cmd.arg("--hooks-dir")
        .arg(repo.dir.join(".git/hooks"))
        .args(["pre-push", "origin", fx.bare.to_str().unwrap()])
        .current_dir(&repo.dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().expect("pre-push");
    {
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(line.as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(mode_lines(&text), 1, "{text}");
    let skip_line = text
        .lines()
        .find(|text_line| text_line.contains("skipped by mode rnd"))
        .unwrap();
    assert!(
        skip_line.contains("4 checks skipped by mode rnd: "),
        "{skip_line}"
    );
    for check_id in [
        "pre-push-run-tests-js",
        "pre-push-cargo-test",
        "pre-push-go-test",
        "pre-push-pytest",
    ] {
        assert!(skip_line.contains(check_id), "{skip_line}");
    }

    // `land` with the real pre-push hook: the land's own stage, then the
    // hook git runs in a process of its own.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let shim = repo.path(".git/hooks/pre-push");
        std::fs::create_dir_all(shim.parent().unwrap()).unwrap();
        std::fs::copy(common::template_hook("pre-push"), &shim).unwrap();
        std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut cmd = common::amont_cmd();
        cmd.arg("land")
            .current_dir(&repo.dir)
            .env("GIT_HOOKS_BIN", env!("CARGO_BIN_EXE_greengate"))
            .stdin(std::process::Stdio::null());
        let out = cmd.output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{text}");
        assert_eq!(mode_lines(&text), 1, "{text}");

        // A land that owes a gate rehearses it first.
        write_manifest(
            repo,
            "set mode rnd\npre-push  slow  *.txt  block  heavy true\n",
        );
        repo.stage("c.txt", "more\n");
        trust(repo);
        repo.commit("feat: owes a gate");
        let out = cmd.output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{text}");
        // Two stage runs, one line each: the rehearsal's, inside its own
        // `rehearsing` .. `rehearsal of` frame, then the hook's.
        assert_eq!(mode_lines(&text), 2, "{text}");
        let first = text.find("skipped by mode rnd").unwrap();
        assert!(
            text.find("rehearsing ").unwrap() < first
                && first < text.find("rehearsal of ").unwrap(),
            "{text}"
        );
    }
}
