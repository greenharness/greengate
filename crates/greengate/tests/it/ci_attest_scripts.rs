//! The scripts CI uses to decide what a signature already covers.
//!
//! They sit between a signed note and a skipped job, so a bug in one is a skip
//! nobody checked. The properties pinned here: nothing is covered unless a
//! verified block named the gate on the right platform; a result is signed only
//! for the tree the signing job stands on, on the platform the workflow
//! declares, and only when it succeeded; every doubt reads as "run it".

use crate::common;

use common::{bash, missing, Repo};
use std::path::{Path, PathBuf};
use std::process::Command;

fn script(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts")
        .join(name)
}

/// Run `name` with `env`, in `dir`, and return (exit code, GITHUB_OUTPUT text,
/// stdout).
fn run(name: &str, dir: &Path, args: &[&str], env: &[(&str, &str)]) -> (i32, String, String) {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let out = std::env::temp_dir().join(format!(
        "ci-attest-{}-{}-{}.out",
        std::process::id(),
        CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        name.replace('.', "-")
    ));
    let _ = std::fs::remove_file(&out);
    std::fs::write(&out, "").unwrap();
    let mut cmd = Command::new("sh");
    cmd.arg(script(name))
        .args(args)
        .current_dir(dir)
        .env("GITHUB_OUTPUT", &out)
        .env("GITHUB_STEP_SUMMARY", "/dev/null")
        .env("RUNNER_TEMP", dir)
        .env_remove("EVENT")
        .env_remove("LINUX")
        .env_remove("MACOS")
        .env_remove("WINDOWS")
        .env_remove("REUSED_LINUX")
        .env_remove("REUSED_MACOS")
        .env_remove("REUSED_WINDOWS")
        .env_remove("REUSE_SWITCH");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let o = cmd.output().expect("run script");
    let outputs = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    (
        o.status.code().unwrap_or(-1),
        outputs,
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

fn value(outputs: &str, key: &str) -> String {
    outputs
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("no {key} in:\n{outputs}"))
        .to_string()
}

fn verify(env: &[(&str, &str)]) -> (String, String) {
    let dir = std::env::temp_dir();
    let (code, outputs, stdout) = run("ci-attest-verify-plan.sh", &dir, &[], env);
    assert_eq!(code, 0, "{stdout}");
    (outputs, stdout)
}

const ALL_LINUX: &str = r#"["ci-rust","ci-msrv","ci-deps","ci-hooks-ubuntu"]"#;

#[test]
fn nothing_covered_runs_everything_and_says_why() {
    if missing("jq") {
        return;
    }
    // A pull request that changes platform code runs every platform.
    let (o, said) = verify(&[("EVENT", "pull_request"), ("PLATFORM_CODE", "true")]);
    for k in [
        "rust_covered",
        "msrv_covered",
        "deps_covered",
        "windows_test_covered",
    ] {
        assert_eq!(value(&o, k), "false", "{k}");
    }
    assert_eq!(value(&o, "test_any"), "true");
    assert!(
        said.contains("ci-rust: running, no valid signature"),
        "{said}"
    );
    assert!(value(&o, "test_matrix").contains("macos-15-intel"));
    assert_eq!(value(&o, "windows_test_run"), "true");
    assert!(value(&o, "load_matrix").contains("ci-load-macos"));
}

/// The point of the tiers: a pull request that changes nothing
/// platform-specific proves Linux, and says plainly that the rest waits for
/// the push to main.
#[test]
fn a_pull_request_defers_the_other_platforms_and_says_so() {
    if missing("jq") {
        return;
    }
    let (o, said) = verify(&[("EVENT", "pull_request"), ("PLATFORM_CODE", "false")]);
    assert_eq!(
        value(&o, "test_matrix"),
        r#"[{"os":"ubuntu-latest","gate":"ci-hooks-ubuntu"}]"#
    );
    assert_eq!(value(&o, "windows_test_run"), "false");
    assert_eq!(
        value(&o, "windows_test_covered"),
        "false",
        "deferred is not covered"
    );
    assert_eq!(value(&o, "load_matrix"), "[]");
    assert_eq!(value(&o, "load_any"), "false");
    assert_eq!(value(&o, "rust_covered"), "false", "Linux still runs");
    for g in [
        "ci-windows-test",
        "ci-hooks-macos",
        "ci-load-ubuntu",
        "ci-load-macos",
    ] {
        assert!(
            said.contains(&format!("{g}: deferred to the push to main")),
            "{g}: {said}"
        );
    }
}

#[test]
fn the_full_ci_label_runs_every_platform_on_a_pull_request() {
    if missing("jq") {
        return;
    }
    let (o, said) = verify(&[
        ("EVENT", "pull_request"),
        ("PLATFORM_CODE", "false"),
        ("FULL_CI", "true"),
    ]);
    assert!(value(&o, "test_matrix").contains("macos-15-intel"));
    assert_eq!(value(&o, "windows_test_run"), "true");
    assert_eq!(value(&o, "load_any"), "true");
    assert!(!said.contains("deferred"), "{said}");
}

/// The push to main proves what the pull request deferred, and a signature
/// still skips it.
#[test]
fn a_push_runs_the_load_legs_a_signature_does_not_cover() {
    if missing("jq") {
        return;
    }
    let (o, _) = verify(&[
        ("EVENT", "push"),
        ("LINUX", r#"["ci-load-ubuntu"]"#),
        ("PLATFORM_CODE", "false"),
    ]);
    assert_eq!(
        value(&o, "load_matrix"),
        r#"[{"os":"macos-15-intel","gate":"ci-load-macos"}]"#
    );
    assert_eq!(value(&o, "windows_test_run"), "true");
}

#[test]
fn everything_covered_skips_every_job_and_says_why() {
    if missing("jq") {
        return;
    }
    let (o, said) = verify(&[
        ("EVENT", "pull_request"),
        ("LINUX", ALL_LINUX),
        ("MACOS", r#"["ci-hooks-macos"]"#),
        ("WINDOWS", r#"["ci-windows-test"]"#),
    ]);
    for k in [
        "rust_covered",
        "msrv_covered",
        "deps_covered",
        "windows_test_covered",
    ] {
        assert_eq!(value(&o, k), "true", "{k}");
    }
    assert_eq!(value(&o, "test_matrix"), "[]");
    assert_eq!(value(&o, "test_any"), "false");
    assert!(
        said.contains(
            "ci-hooks-macos: skipped, a signature covers this tree's declared inputs (ADR-0024)"
        ),
        "{said}"
    );
}

#[test]
fn only_the_uncovered_test_leg_runs() {
    if missing("jq") {
        return;
    }
    let (o, _) = verify(&[("EVENT", "push"), ("LINUX", ALL_LINUX)]);
    assert_eq!(
        value(&o, "test_matrix"),
        r#"[{"os":"macos-15-intel","gate":"ci-hooks-macos"}]"#
    );
    assert_eq!(value(&o, "test_any"), "true");
}

#[test]
fn a_scheduled_run_covers_nothing() {
    if missing("jq") {
        return;
    }
    let (o, said) = verify(&[
        ("EVENT", "schedule"),
        ("LINUX", ALL_LINUX),
        ("MACOS", r#"["ci-hooks-macos"]"#),
        ("WINDOWS", r#"["ci-windows-test"]"#),
    ]);
    assert_eq!(value(&o, "rust_covered"), "false");
    assert_eq!(value(&o, "windows_test_covered"), "false");
    assert_eq!(value(&o, "test_any"), "true");
    assert!(said.contains("a scheduled run covers nothing"), "{said}");
}

#[test]
fn a_gate_covered_on_the_wrong_platform_covers_nothing() {
    if missing("jq") {
        return;
    }
    // ci-rust arrives in the macOS array: the verifier was asked about macOS,
    // so that is not evidence about the Linux job.
    let (o, _) = verify(&[("EVENT", "push"), ("MACOS", r#"["ci-rust"]"#)]);
    assert_eq!(value(&o, "rust_covered"), "false");
}

#[test]
fn unreadable_input_reads_as_not_covered() {
    if missing("jq") {
        return;
    }
    let (o, said) = verify(&[("EVENT", "push"), ("LINUX", "not json at all")]);
    assert_eq!(value(&o, "rust_covered"), "false");
    assert_eq!(value(&o, "test_any"), "true");
    // Said as what it is, not as "no valid signature".
    assert!(
        said.contains("ci-rust: running, the verifier's output was unreadable"),
        "{said}"
    );
    // The platform whose output WAS readable keeps its honest reason.
    assert!(
        said.contains("ci-hooks-macos: running, no valid signature"),
        "{said}"
    );
}

#[test]
fn a_local_windows_signature_still_covers_the_windows_suite() {
    if missing("jq") {
        return;
    }
    let (o, _) = verify(&[("EVENT", "push"), ("WINDOWS", r#"["pre-push-cargo-test"]"#)]);
    assert_eq!(value(&o, "windows_test_covered"), "true");
}

// ---- signing ---------------------------------------------------------------

fn repo_with_commit() -> (Repo, String) {
    let repo = Repo::new();
    repo.stage("a.txt", "a");
    repo.commit("fixture");
    let tree = String::from_utf8_lossy(&repo.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();
    (repo, tree)
}

/// A results directory beside the fixture repository, unique to it: tests run
/// in parallel and each must see only its own results.
fn results_name(repo: &Repo) -> String {
    let dir = repo.path("");
    format!(
        "{}-results",
        dir.file_name().and_then(|n| n.to_str()).unwrap_or("repo")
    )
}

fn result(repo: &Repo, gate: &str, platform: &str, tree: &str, outcome: &str) {
    result_in(
        repo,
        &format!("attest-result-{gate}"),
        gate,
        platform,
        tree,
        outcome,
    );
}

/// A result file whose directory (the artifact name) is `dir`, not necessarily
/// the one its gate would give it.
fn result_in(repo: &Repo, dir: &str, gate: &str, platform: &str, tree: &str, outcome: &str) {
    repo.write(
        &format!("../{}/{dir}/attest-result-{gate}.json", results_name(repo)),
        &format!(
            r#"{{"gate":"{gate}","platform":"{platform}","tree":"{tree}","sha":"x","outcome":"{outcome}"}}"#
        ),
    );
}

fn results_dir(repo: &Repo) -> PathBuf {
    repo.path(&format!("../{}", results_name(repo)))
}

fn plan(repo: &Repo) -> (String, String) {
    let dir = results_dir(repo);
    let (code, outputs, said) = run(
        "ci-attest-sign-plan.sh",
        &repo.path(""),
        &[dir.to_str().unwrap()],
        &[],
    );
    assert_eq!(code, 0, "{said}");
    (outputs, said)
}

#[test]
fn a_result_for_this_tree_on_the_declared_platform_is_signed() {
    if missing("jq") {
        return;
    }
    let (repo, tree) = repo_with_commit();
    result(&repo, "ci-rust", "x86_64-linux", &tree, "success");
    result(&repo, "ci-hooks-macos", "x86_64-macos", &tree, "success");
    result(&repo, "ci-windows-test", "x86_64-windows", &tree, "success");
    let (o, _) = plan(&repo);
    assert_eq!(value(&o, "linux"), "ci-rust");
    assert_eq!(value(&o, "macos"), "ci-hooks-macos");
    assert_eq!(value(&o, "windows"), "ci-windows-test");
    let _ = std::fs::remove_dir_all(results_dir(&repo));
}

#[test]
fn a_result_for_another_tree_is_not_signed() {
    if missing("jq") {
        return;
    }
    let (repo, _) = repo_with_commit();
    let other = "0".repeat(40);
    result(&repo, "ci-rust", "x86_64-linux", &other, "success");
    let (o, said) = plan(&repo);
    assert_eq!(value(&o, "linux"), "");
    assert!(said.contains("ci-rust: result is for tree"), "{said}");
    let _ = std::fs::remove_dir_all(results_dir(&repo));
}

#[test]
fn a_result_from_the_wrong_platform_or_a_failure_is_not_signed() {
    if missing("jq") {
        return;
    }
    let (repo, tree) = repo_with_commit();
    // The macOS suite claiming to be a Linux result, and a failed Linux job.
    result(&repo, "ci-hooks-ubuntu", "x86_64-macos", &tree, "success");
    result(&repo, "ci-deps", "x86_64-linux", &tree, "failure");
    let (o, said) = plan(&repo);
    assert_eq!(value(&o, "linux"), "");
    assert!(
        said.contains("the workflow declares 'x86_64-linux'"),
        "{said}"
    );
    assert!(said.contains("outcome 'failure'"), "{said}");
    let _ = std::fs::remove_dir_all(results_dir(&repo));
}

#[test]
fn an_unknown_gate_and_garbage_are_ignored() {
    if missing("jq") {
        return;
    }
    let (repo, tree) = repo_with_commit();
    result(&repo, "publish", "x86_64-linux", &tree, "success");
    repo.write(
        &format!(
            "../results-{}/b/attest-result-ci-rust.json",
            std::process::id()
        ),
        "not json",
    );
    let (o, said) = plan(&repo);
    assert_eq!(value(&o, "linux"), "");
    assert!(said.contains("not a gate this workflow signs"), "{said}");
    let _ = std::fs::remove_dir_all(results_dir(&repo));
}

#[test]
fn a_result_must_sit_in_the_artifact_named_for_its_gate() {
    if missing("jq") {
        return;
    }
    let (repo, tree) = repo_with_commit();
    // A result claiming ci-rust but uploaded as another gate's artifact.
    result_in(
        &repo,
        "attest-result-ci-deps",
        "ci-rust",
        "x86_64-linux",
        &tree,
        "success",
    );
    // And one whose artifact directory has no relation to any gate.
    result_in(&repo, "a", "ci-msrv", "x86_64-linux", &tree, "success");
    let (o, said) = plan(&repo);
    assert_eq!(value(&o, "linux"), "");
    assert!(
        said.contains("names gate ci-rust but is not artifact"),
        "{said}"
    );
    assert!(
        said.contains("names gate ci-msrv but is not artifact"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(results_dir(&repo));
}

/// Only `<artifact>/<file>` at the top counts: a directory inside an artifact
/// cannot stand in for another gate's artifact.
#[test]
fn a_result_nested_or_without_its_directory_is_not_signed() {
    if missing("jq") {
        return;
    }
    let (repo, tree) = repo_with_commit();
    result_in(&repo, "", "ci-rust", "x86_64-linux", &tree, "success");
    result_in(
        &repo,
        "attest-result-ci-deps/attest-result-ci-msrv",
        "ci-msrv",
        "x86_64-linux",
        &tree,
        "success",
    );
    let (o, said) = plan(&repo);
    assert_eq!(value(&o, "linux"), "", "{said}");
    let _ = std::fs::remove_dir_all(results_dir(&repo));
}

#[test]
fn every_gate_is_downloaded_by_name_into_its_own_directory() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // A Windows checkout may hold CRLF line ends.
    let workflow = std::fs::read_to_string(root.join(".github/workflows/ci.yaml"))
        .unwrap()
        .replace("\r\n", "\n");
    for gate in [
        "ci-rust",
        "ci-msrv",
        "ci-deps",
        "ci-hooks-ubuntu",
        "ci-load-ubuntu",
        "ci-hooks-macos",
        "ci-load-macos",
        "ci-windows-test",
    ] {
        let step = format!(
            "name: attest-result-{gate}\n          \
             path: ${{{{ runner.temp }}}}/attest-results/attest-result-{gate}\n"
        );
        assert!(workflow.contains(&step), "no download step for {gate}");
    }
}

#[test]
fn no_results_signs_nothing() {
    if missing("jq") {
        return;
    }
    let (repo, _) = repo_with_commit();
    let (o, _) = plan(&repo);
    assert_eq!(value(&o, "linux"), "");
    assert_eq!(value(&o, "macos"), "");
    assert_eq!(value(&o, "windows"), "");
}

#[test]
fn the_result_a_job_writes_is_the_one_the_plan_reads() {
    if missing("jq") {
        return;
    }
    let (repo, tree) = repo_with_commit();
    let (code, _, said) = run("ci-attest-result.sh", &repo.path(""), &["ci-rust"], &[]);
    assert_eq!(code, 0, "{said}");
    let file = repo.path("attest-result-ci-rust.json");
    let body = std::fs::read_to_string(&file).expect("result written");
    assert!(body.contains(&format!(r#""tree":"{tree}""#)), "{body}");
    assert!(body.contains(r#""gate":"ci-rust""#), "{body}");
    assert!(body.contains(r#""outcome":"success""#), "{body}");
    // And it is valid JSON the sign plan can parse.
    let ok = Command::new("jq")
        .args(["-e", ".tree"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(ok.status.success());
}

// ---- drift -----------------------------------------------------------------

#[test]
fn every_ci_gate_the_makefile_requires_is_known_to_every_script_and_the_workflow() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let makefile = std::fs::read_to_string(root.join("Makefile")).unwrap();
    let gates: Vec<&str> = makefile
        .split("ATTEST_GATES :=")
        .nth(1)
        .expect("ATTEST_GATES in the Makefile")
        .lines()
        .take(2)
        .flat_map(|l| l.trim_end_matches('\\').split_whitespace())
        .filter(|g| g.starts_with("ci-"))
        .collect();
    assert_eq!(gates.len(), 8, "{gates:?}");
    let sign = std::fs::read_to_string(script("ci-attest-sign-plan.sh")).unwrap();
    let verify = std::fs::read_to_string(script("ci-attest-verify-plan.sh")).unwrap();
    let workflow = std::fs::read_to_string(root.join(".github/workflows/ci.yaml")).unwrap();
    let spec = std::fs::read_to_string(root.join(".github/greensummit-inputs")).unwrap();
    let release = std::fs::read_to_string(script("ci-release-gates.sh")).unwrap();
    for g in gates {
        assert!(
            release.contains(g),
            "{g} is not required by ci-release-gates.sh"
        );
        assert!(sign.contains(g), "{g} is not in ci-attest-sign-plan.sh");
        assert!(verify.contains(g), "{g} is not in ci-attest-verify-plan.sh");
        assert!(workflow.contains(g), "{g} is not in ci.yaml");
        assert!(
            spec.lines().any(|l| l.starts_with(&format!("{g} "))),
            "{g} is not declared in .github/greensummit-inputs"
        );
    }
}

// ---- what a pull request touches -------------------------------------------

/// `ci-platform-touched.sh` over a real history: the last line says whether
/// the change since `base` behaves per platform.
fn touched(repo: &Repo, base: &str) -> (String, String) {
    let o = Command::new("sh")
        .arg(script("ci-platform-touched.sh"))
        .arg(base)
        .current_dir(&repo.dir)
        .output()
        .expect("run script");
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let last = out.lines().last().unwrap_or("").to_string();
    (last, out)
}

#[test]
fn a_change_is_platform_specific_only_where_the_product_differs_by_platform() {
    let repo = Repo::new();
    repo.stage("README.md", "r");
    repo.stage("crates/x/src/lib.rs", "pub fn f() {}\n");
    repo.commit("base");
    let base = String::from_utf8_lossy(&repo.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();

    // Docs, and a test that is merely `cfg(unix)`: not platform code.
    repo.stage("README.md", "r2");
    repo.stage("crates/x/tests/t.rs", "#![cfg(unix)]\n");
    repo.commit("docs and a unix-only test");
    let (last, out) = touched(&repo, &base);
    assert_eq!(last, "false", "{out}");

    // A product file that compiles per platform: platform code, named.
    repo.stage("crates/x/src/lib.rs", "#[cfg(windows)]\npub fn f() {}\n");
    repo.commit("windows code");
    let (last, out) = touched(&repo, &base);
    assert_eq!(last, "true", "{out}");
    assert!(
        out.contains("crates/x/src/lib.rs: compiles per platform"),
        "{out}"
    );
}

#[test]
fn what_ci_builds_from_counts_as_platform_specific() {
    let repo = Repo::new();
    repo.stage("README.md", "r");
    repo.commit("base");
    let base = String::from_utf8_lossy(&repo.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    repo.stage("Cargo.lock", "# deps\n");
    repo.commit("deps");
    let (last, out) = touched(&repo, &base);
    assert_eq!(last, "true", "{out}");
    // An unreadable base runs everything.
    let (last, _) = touched(&repo, "0000000000000000000000000000000000000000");
    assert_eq!(last, "true");
}

#[test]
fn a_change_to_the_cargo_test_runner_alone_is_platform_specific() {
    let repo = Repo::new();
    repo.stage("README.md", "r");
    repo.commit("base");
    let base = String::from_utf8_lossy(&repo.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    repo.stage("scripts/test-tmpdir.sh", "#!/bin/sh\n");
    repo.commit("runner");
    let (last, out) = touched(&repo, &base);
    assert_eq!(last, "true", "{out}");
    assert!(
        out.contains("scripts/test-tmpdir.sh: builds or ships per platform"),
        "{out}"
    );
}

// ---- the release waits for every platform ------------------------------------

/// A stand-in for attest's verifier: `covered --platform P` prints the gates
/// `answers` gives for P.
fn fake_verifier(dir: &Path, answers: &[(&str, &str)]) -> PathBuf {
    let mut body = String::from("#!/bin/sh\ncase \"$3\" in\n");
    for (p, gates) in answers {
        body.push_str(&format!("  {p}) echo \"{gates}\" ;;\n"));
    }
    body.push_str("esac\n");
    let bin = dir.join("greensummit");
    std::fs::write(&bin, body).unwrap();
    let ok = Command::new("chmod")
        .arg("+x")
        .arg(&bin)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    bin
}

fn release_gates(answers: &[(&str, &str)]) -> (i32, String) {
    // One directory per call: tests run in parallel in one process, and two
    // calls with as many answers shared a directory and each other's verifier.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "release-gates-{}-{}",
        std::process::id(),
        CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let bin = fake_verifier(&dir, answers);
    let o = Command::new("sh")
        .arg(script("ci-release-gates.sh"))
        .env("GREENSUMMIT_BIN", &bin)
        .output()
        .expect("run script");
    let _ = std::fs::remove_dir_all(&dir);
    (
        o.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ),
    )
}

const LINUX_GATES: &str = "ci-rust ci-msrv ci-deps ci-hooks-ubuntu ci-load-ubuntu";

#[cfg(unix)]
#[test]
fn a_tree_proven_on_every_platform_may_be_released() {
    let (code, out) = release_gates(&[
        ("x86_64-linux", LINUX_GATES),
        ("x86_64-macos", "ci-hooks-macos ci-load-macos"),
        ("x86_64-windows", "ci-windows-test"),
    ]);
    assert_eq!(code, 0, "{out}");
}

#[cfg(unix)]
#[test]
fn a_release_names_every_platform_gate_still_missing() {
    let (code, out) = release_gates(&[
        ("x86_64-linux", LINUX_GATES),
        ("x86_64-macos", "ci-hooks-macos"),
    ]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("ci-load-macos@x86_64-macos"), "{out}");
    assert!(
        out.contains("ci-windows-test|pre-push-cargo-test@x86_64-windows"),
        "{out}"
    );
    assert!(!out.contains("ci-rust"), "{out}");
}

/// A gate proven on the wrong platform proves nothing here, and a Windows
/// machine's own suite counts for Windows as the CI plan already accepts.
#[cfg(unix)]
#[test]
fn only_the_gate_s_own_platform_counts() {
    let (code, out) = release_gates(&[
        (
            "x86_64-linux",
            &format!("{LINUX_GATES} ci-hooks-macos ci-load-macos"),
        ),
        ("x86_64-windows", "pre-push-cargo-test"),
    ]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("ci-hooks-macos@x86_64-macos"), "{out}");
    assert!(!out.contains("x86_64-windows"), "{out}");
}

// A push to main reuses the pull request's run (decisions ADR-0110).

#[test]
fn a_reused_gate_skips_its_job_and_leg_and_names_the_run() {
    if missing("jq") {
        return;
    }
    let (outputs, said) = verify(&[
        ("EVENT", "push"),
        ("REUSED_LINUX", "ci-rust   ci-hooks-ubuntu"),
        ("REUSED_MACOS", "ci-hooks-macos"),
        ("REUSED_WINDOWS", "ci-windows-test"),
        ("WHY_CI_RUST", "reused rust from run 42"),
        ("WHY_CI_MSRV", "ran: no merged pull request for abc"),
    ]);
    assert_eq!(value(&outputs, "rust_covered"), "true");
    assert_eq!(value(&outputs, "msrv_covered"), "false");
    assert_eq!(value(&outputs, "windows_test_run"), "false");
    assert_eq!(value(&outputs, "test_any"), "false");
    assert_eq!(value(&outputs, "reused_linux"), "ci-rust ci-hooks-ubuntu");
    assert_eq!(value(&outputs, "reused_macos"), "ci-hooks-macos");
    assert_eq!(value(&outputs, "reused_windows"), "ci-windows-test");
    for want in [
        "ci-rust: skipped, reused rust from run 42 (ADR-0110)\n",
        "ci-msrv: running, no valid signature; not reused: no merged pull request for abc\n",
        "ci-deps: running, no valid signature; not reused: the reuse step gave no answer\n",
    ] {
        assert!(said.contains(want), "missing {want:?} in {said}");
    }
}

#[test]
fn a_signature_wins_over_a_reuse() {
    if missing("jq") {
        return;
    }
    let (outputs, said) = verify(&[
        ("EVENT", "push"),
        ("LINUX", r#"["ci-rust"]"#),
        ("REUSED_LINUX", "ci-rust"),
    ]);
    assert_eq!(value(&outputs, "reused_linux"), "");
    assert!(
        said.contains("ci-rust: skipped, a signature covers"),
        "{said}"
    );
}

#[test]
fn only_a_push_reuses_anything() {
    if missing("jq") {
        return;
    }
    for event in ["schedule", "pull_request"] {
        let (outputs, said) = verify(&[
            ("EVENT", event),
            ("PLATFORM_CODE", "true"),
            ("REUSED_LINUX", "ci-rust"),
        ]);
        assert_eq!(value(&outputs, "rust_covered"), "false", "{event}");
        assert_eq!(value(&outputs, "reused_linux"), "", "{event}");
        assert!(!said.contains("not reused"), "{said}");
    }
}

#[test]
fn the_off_switch_is_said_on_a_running_gate_in_any_case() {
    if missing("jq") {
        return;
    }
    for switch in ["off", "OFF"] {
        let (_, said) = verify(&[("EVENT", "push"), ("REUSE_SWITCH", switch)]);
        assert!(
            said.contains("ci-rust: running, no valid signature; not reused: reuse is off"),
            "{said}"
        );
    }
}

#[test]
fn a_reused_gate_is_signed_once_and_only_on_its_platform() {
    if missing("jq") {
        return;
    }
    let (repo, tree) = repo_with_commit();
    result(&repo, "ci-rust", "x86_64-linux", &tree, "success");
    let dir = results_dir(&repo);
    let (code, outputs, said) = run(
        "ci-attest-sign-plan.sh",
        &repo.path(""),
        &[dir.to_str().unwrap()],
        &[
            ("REUSED_LINUX", "ci-rust ci-msrv ci-hooks-macos nonsense *"),
            ("REUSED_WINDOWS", "ci-windows-test"),
        ],
    );
    assert_eq!(code, 0, "{said}");
    assert_eq!(value(&outputs, "linux"), "ci-rust ci-msrv");
    assert_eq!(value(&outputs, "macos"), "");
    assert_eq!(value(&outputs, "windows"), "ci-windows-test");
    let _ = std::fs::remove_dir_all(dir); // best-effort cleanup
}

#[test]
fn reused_gates_are_signed_with_no_results_directory() {
    if missing("jq") {
        return;
    }
    let (repo, _) = repo_with_commit();
    let (code, outputs, said) = run(
        "ci-attest-sign-plan.sh",
        &repo.path(""),
        &["/nonexistent-attest-results"],
        &[("REUSED_MACOS", "ci-load-macos")],
    );
    assert_eq!(code, 0, "{said}");
    assert_eq!(value(&outputs, "macos"), "ci-load-macos");
}

/// The text of each step of `workflow`, up to its first blank line.
fn steps(workflow: &str) -> Vec<String> {
    let mut steps: Vec<String> = Vec::new();
    let mut inside = false;
    for line in workflow.lines() {
        if line.starts_with("      - ") {
            steps.push(String::new());
            inside = true;
        } else if !line.starts_with("       ") {
            inside = false;
        }
        if inside {
            let step = steps.last_mut().unwrap();
            step.push_str(line);
            step.push('\n');
        }
    }
    steps
}

/// The text of each step of `workflow` that uses the reuse sub-action, with
/// whether it records.
fn reuse_steps(workflow: &str) -> Vec<(bool, String)> {
    steps(workflow)
        .into_iter()
        .filter(|step| step.contains("greensummit/reuse@"))
        .map(|step| (step.contains("mode: record"), step))
        .collect()
}

fn field(step: &str, key: &str) -> String {
    step.lines()
        .find_map(|line| line.trim().strip_prefix(&format!("{key}: ")))
        .unwrap_or_else(|| panic!("no {key} in:\n{step}"))
        .to_string()
}

/// The platform a single-platform gate is declared on.
fn platform_of(gate: &str) -> &'static str {
    if gate == "ci-windows-test" {
        "x86_64-windows"
    } else {
        "x86_64-linux"
    }
}

/// The text of each job of `workflow`, its key line first.
fn jobs(workflow: &str) -> Vec<String> {
    let mut jobs: Vec<String> = Vec::new();
    for line in workflow.split_once("\njobs:\n").unwrap().1.lines() {
        let key = line
            .strip_prefix("  ")
            .is_some_and(|rest| !rest.starts_with([' ', '#']) && rest.ends_with(':'));
        if key {
            jobs.push(String::new());
        }
        if let Some(job) = jobs.last_mut() {
            job.push_str(line);
            job.push('\n');
        }
    }
    jobs
}

/// The text of the job of `workflow` whose check-run name is `name`: the
/// job's `name:`, or its key when it has none.
fn job_named(workflow: &str, name: &str) -> String {
    jobs(workflow)
        .into_iter()
        .find(|job| {
            let declared = job.lines().find_map(|l| l.strip_prefix("    name: "));
            let key = job.lines().next().map(|l| l.trim().trim_end_matches(':'));
            declared.or(key) == Some(name)
        })
        .unwrap_or_else(|| panic!("no job named {name}"))
}

/// The platform a matrix job's record step takes from its runner.
const MATRIX_PLATFORM: &str = "${{ runner.os == 'macOS' && 'x86_64-macos' || 'x86_64-linux' }}";

/// This repository's own workflow, with LF line ends on every platform.
fn ci_workflow() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(".github/workflows/ci.yaml"))
        .unwrap()
        .replace("\r\n", "\n")
}

/// Panics unless every reuse read of `workflow` names a gate, a command and a
/// platform that the job it asks for records.
fn assert_reads_match_records(workflow: &str) {
    for (_, step) in reuse_steps(workflow).iter().filter(|(records, _)| !records) {
        let gate_line = field(step, "gates");
        let (gate, command) = gate_line.split_once('=').unwrap();
        for want in [
            "vars.CI_PR_PROOF_REUSE != 'off'",
            "github.event_name == 'push'",
            "timeout-minutes: 1",
            "continue-on-error: true",
            "workflow: .github/workflows/ci.yaml",
        ] {
            assert!(step.contains(want), "missing {want:?} in {step}");
        }
        // The record must be in the job the read asks by its check-run name.
        let job = field(step, "job");
        let (name, command_gate, platform) = match job.split_once(" (") {
            Some((leg @ ("hooks" | "load"), os)) => {
                let (platform, system) = if os.starts_with("macos") {
                    ("x86_64-macos", "macos")
                } else {
                    ("x86_64-linux", "ubuntu")
                };
                let wanted_gate = format!("ci-{leg}-{system}");
                assert_eq!(
                    gate, wanted_gate,
                    "job {job}: the read step in ci.yaml must name gate {wanted_gate}"
                );
                (
                    format!("{leg} (${{{{ matrix.os }}}})"),
                    "${{ matrix.gate }}".to_string(),
                    platform,
                )
            }
            _ => (job.clone(), gate.to_string(), platform_of(gate)),
        };
        assert_eq!(field(step, "platform"), platform, "{gate}");
        let wanted = format!("{command_gate}={command}");
        let job_text = job_named(workflow, &name);
        let (_, record) = reuse_steps(&job_text)
            .into_iter()
            .find(|(records, record)| *records && field(record, "gates") == wanted)
            .unwrap_or_else(|| panic!("job {name} records no gates {wanted}"));
        if command_gate == gate {
            assert_eq!(field(&record, "platform"), platform, "{gate}");
        } else {
            assert_eq!(
                field(&record, "platform"),
                MATRIX_PLATFORM,
                "job {name}: the record step's platform in ci.yaml must be {MATRIX_PLATFORM}"
            );
        }
    }
}

/// The workflow with `from` replaced by `to`, which must change it. The guard
/// prints neither text, so it cannot satisfy a `should_panic`.
fn broken_workflow(from: &str, to: &str) -> String {
    let workflow = ci_workflow();
    let edited = workflow.replace(from, to);
    assert!(edited != workflow, "edit did not apply");
    edited
}

#[test]
#[should_panic(expected = "no platform in")]
fn a_matrix_reuse_record_without_a_platform_is_caught() {
    let line = format!("          platform: {MATRIX_PLATFORM}\n");
    assert_reads_match_records(&broken_workflow(&line, ""));
}

#[test]
#[should_panic(expected = "the record step's platform in ci.yaml must be")]
fn a_matrix_reuse_record_with_a_fixed_platform_is_caught() {
    assert_reads_match_records(&broken_workflow(MATRIX_PLATFORM, "x86_64-linux"));
}

#[test]
#[should_panic(expected = "the read step in ci.yaml must name gate ci-hooks-macos")]
fn a_matrix_reuse_read_of_another_os_gate_is_caught() {
    assert_reads_match_records(&broken_workflow(
        "gates: ci-hooks-macos=",
        "gates: ci-hooks-ubuntu=",
    ));
}

/// Every gate `verify` asks to reuse is one a leg records, with the same
/// command and platform: the command's hash is what the reader compares.
#[test]
fn every_reuse_step_matches_what_a_leg_records() {
    let workflow = ci_workflow();
    let (records, reads): (Vec<_>, Vec<_>) = reuse_steps(&workflow)
        .into_iter()
        .partition(|(records, _)| *records);
    assert_eq!(reads.len(), 8);
    assert_eq!(records.len(), 6, "matrix jobs record through one step each");
    assert_reads_match_records(&workflow);
    let (_, windows) = records
        .iter()
        .find(|(_, record)| field(record, "gates").starts_with("ci-windows-test="))
        .unwrap();
    assert!(
        windows.contains("if: ${{ steps.cargotest.outcome == 'success' }}"),
        "{windows}"
    );
    for want in [
        "!contains(github.event.pull_request.labels.*.name, 'no-pr-sign')",
        "    timeout-minutes: 30\n",
        "    permissions:\n      contents: read\n      actions: read\n      checks: read\n      pull-requests: read\n",
    ] {
        assert!(workflow.contains(want), "missing {want:?}");
    }
}

// The dispatch audit.

/// The script of a step's `run: |` block.
fn run_block(step: &str) -> String {
    let (_, block) = step
        .split_once("        run: |\n")
        .unwrap_or_else(|| panic!("no run block in:\n{step}"));
    block
        .lines()
        .map(|line| line.strip_prefix("          ").expect("block indent"))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn the_audit_guard_refuses_a_commit_not_on_main() {
    let workflow = ci_workflow();
    let guard_job = job_named(&workflow, "audit input");
    // The guard job runs on every event and gates only its steps: a skipped
    // job would skip every job down the `needs` chain, the legs after
    // `verify` included, and the run would pass with no test run.
    assert!(!guard_job.contains("\n    if:"), "{guard_job}");
    // Every other job waits for the guard, or for `verify`, which waits for
    // it, so a refused input checks out nothing. A plain `needs` keeps the
    // implicit `success()`.
    for job in jobs(&workflow) {
        let key = job.lines().next().unwrap_or_default();
        if key == "  audit-guard:" {
            continue;
        }
        let waits = job.lines().any(|line| {
            line == "    needs: audit-guard"
                || (line.starts_with("    needs: ") && line.contains("verify"))
        });
        assert!(waits, "{key} waits for neither audit-guard nor verify");
        assert!(!job.contains("needs.audit-guard.result"), "{key}");
    }
    // An audit has its own concurrency group, even of main's tip.
    assert!(
        workflow.contains(
            "${{ github.event_name == 'workflow_dispatch' && format('-audit-{0}', inputs.sha) || '' }}"
        ),
        "concurrency"
    );
    let all = steps(&guard_job);
    let guards: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].contains("        run: |\n"))
        .collect();
    // Each step of the guard runs on a dispatch only.
    for step in &all {
        assert!(
            step.contains("if: ${{ github.event_name == 'workflow_dispatch' }}"),
            "{step}"
        );
    }
    let checkout = all
        .iter()
        .position(|step| step.contains("actions/checkout@"))
        .expect("the audit guard checks out");
    assert_eq!(guards, [checkout - 1, checkout + 1], "{guard_job}");
    let scripts: Vec<String> = guards
        .iter()
        .map(|&i| {
            assert!(all[i].contains("SHA: ${{ inputs.sha }}"), "{}", all[i]);
            let script = run_block(&all[i]);
            assert!(!script.contains("${{"), "{script}");
            script
        })
        .collect();

    let (repo, _) = repo_with_commit();
    let git = |args: &[&str]| {
        let out = repo.git(args);
        assert!(out.status.success(), "git {args:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let on_main = git(&["rev-parse", "HEAD"]);
    git(&["update-ref", "refs/remotes/origin/main", &on_main]);
    git(&["checkout", "-q", "-b", "side"]);
    repo.stage("b.txt", "b");
    repo.commit("side");
    let off_main = git(&["rev-parse", "HEAD"]);

    // The guards in order, as the job runs them: the first failure ends it.
    let guard_from = |git_ref: &str, sha: &str| {
        for script in &scripts {
            let mut cmd = bash();
            cmd.args(["-eo", "pipefail", "-c", script])
                .current_dir(repo.path(""))
                .env("GITHUB_REF", git_ref)
                .env("SHA", sha);
            Repo::strip_git_env_impl(&mut cmd);
            let out = cmd.output().expect("run bash");
            if !out.status.success() {
                let said = String::from_utf8_lossy(&out.stdout).into_owned();
                return (out.status.code(), said);
            }
        }
        (Some(0), String::new())
    };
    let guard = |sha: &str| guard_from("refs/heads/main", sha);
    let rerun = "gh workflow run ci.yaml --ref main -f \
                 sha=\"$(git rev-parse --verify \"<commit>^{commit}\")\"";

    assert_eq!(guard(&on_main), (Some(0), String::new()));
    let refused =
        format!("::error::{off_main} is not on main; pick one from: git log origin/main\n");
    assert_eq!(guard(&off_main), (Some(1), refused));
    for bad in ["side", &on_main[..7]] {
        let refused = format!("::error::sha '{bad}' is not a full commit SHA; rerun: {rerun}\n");
        assert_eq!(guard(bad), (Some(1), refused));
    }
    let refused = format!(
        "::error::an audit is dispatched from main, not 'refs/heads/side'; rerun: {rerun}\n"
    );
    assert_eq!(guard_from("refs/heads/side", &on_main), (Some(1), refused));
}

#[test]
fn a_dispatch_audit_covers_and_reuses_nothing() {
    if missing("jq") {
        return;
    }
    let (outputs, stdout) = verify(&[
        ("EVENT", "workflow_dispatch"),
        (
            "LINUX",
            r#"["ci-rust","ci-msrv","ci-deps","ci-hooks-ubuntu","ci-load-ubuntu"]"#,
        ),
        ("MACOS", r#"["ci-hooks-macos","ci-load-macos"]"#),
        ("WINDOWS", r#"["ci-windows-test","pre-push-cargo-test"]"#),
        (
            "REUSED_LINUX",
            "ci-rust ci-msrv ci-deps ci-hooks-ubuntu ci-load-ubuntu",
        ),
        ("REUSED_MACOS", "ci-hooks-macos ci-load-macos"),
        ("REUSED_WINDOWS", "ci-windows-test"),
    ]);
    for key in [
        "rust_covered",
        "msrv_covered",
        "deps_covered",
        "windows_test_covered",
    ] {
        assert_eq!(value(&outputs, key), "false", "{key}");
    }
    assert_eq!(value(&outputs, "windows_test_run"), "true");
    for (matrix, gates) in [
        ("test_matrix", ["ci-hooks-ubuntu", "ci-hooks-macos"]),
        ("load_matrix", ["ci-load-ubuntu", "ci-load-macos"]),
    ] {
        let legs = value(&outputs, matrix);
        for gate in gates {
            assert!(legs.contains(gate), "{matrix}: {legs}");
        }
    }
    for key in ["reused_linux", "reused_macos", "reused_windows"] {
        assert_eq!(value(&outputs, key), "", "{key}");
    }
    for gate in [
        "ci-rust",
        "ci-msrv",
        "ci-deps",
        "ci-windows-test",
        "ci-hooks-ubuntu",
        "ci-hooks-macos",
        "ci-load-ubuntu",
        "ci-load-macos",
    ] {
        let line =
            format!("{gate}: running, an audit run covers nothing (signatures and reuse ignored)");
        assert!(stdout.lines().any(|l| l == line), "{stdout}");
    }
}

#[test]
fn every_checkout_checks_out_the_audited_commit() {
    let workflow = ci_workflow();
    let checkouts: Vec<String> = steps(&workflow)
        .into_iter()
        .filter(|step| step.contains("actions/checkout@"))
        .collect();
    assert!(!checkouts.is_empty());
    assert_eq!(
        checkouts.len(),
        workflow.matches("actions/checkout@").count()
    );
    for step in &checkouts {
        assert!(
            step.contains("        with:\n          ref: ${{ inputs.sha }}\n"),
            "{step}"
        );
    }
    let sign = job_named(&workflow, "sign attestations");
    let (_, condition) = sign.split_once("    if: >-\n").expect("sign has an if");
    let (condition, _) = condition.split_once("    runs-on:").unwrap();
    assert_eq!(
        condition.matches("github.event_name").count(),
        2,
        "{condition}"
    );
    for event in ["push", "pull_request"] {
        let want = format!("github.event_name == '{event}'");
        assert!(condition.contains(&want), "{condition}");
    }
}
