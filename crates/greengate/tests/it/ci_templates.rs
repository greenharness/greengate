//! The project-mode parts of the JS CI templates (decisions ADR-0094): the
//! shell snippet that reads `set mode`, the script that labels a red main,
//! and the snippet with which an `rnd` release finds main's evidence. Each
//! is copied verbatim between markers into each template (and the mode
//! snippet into the `merge-when-green` skill), so these tests read them out
//! of the templates and run them.

use std::path::{Path, PathBuf};
use std::process::Command;

fn template(forge: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/ci")
        .join(forge)
        .join("js.yaml");
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The lines strictly between `# >>> <name>` and `# <<< <name>`, dedented.
fn between(text: &str, name: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.trim_start().starts_with(&format!("# >>> {name}")))
        .unwrap_or_else(|| panic!("no `# >>> {name}` marker"));
    let end = lines
        .iter()
        .position(|l| l.trim_start().starts_with(&format!("# <<< {name}")))
        .unwrap_or_else(|| panic!("no `# <<< {name}` marker"));
    let body = &lines[start + 1..end];
    let indent = body
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    body.iter()
        .map(|l| {
            if l.len() >= indent {
                &l[indent..]
            } else {
                l.trim_start()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gg-ci-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d); // best-effort: a stale scratch dir
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn git(dir: &Path, args: &[&str]) {
    let mut cmd = Command::new("git");
    crate::common::Repo::strip_git_env_impl(&mut cmd);
    let out = cmd
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// What the snippet says for a commit holding `files`.
fn snippet_mode(snippet: &str, files: &[(&str, &str)]) -> String {
    let scratch_dir = scratch("mode");
    git(&scratch_dir, &["init", "-q"]);
    for (name, body) in files {
        std::fs::write(scratch_dir.join(name), body).unwrap();
    }
    std::fs::write(scratch_dir.join("README"), "x\n").unwrap();
    git(&scratch_dir, &["add", "-A"]);
    git(
        &scratch_dir,
        &["commit", "-q", "--no-verify", "-m", "fixture"],
    );
    let mut cmd = Command::new("bash");
    crate::common::Repo::strip_git_env_impl(&mut cmd);
    let out = cmd
        .arg("-c")
        .arg(format!("set -euo pipefail\n{snippet}gg_mode HEAD\n"))
        .current_dir(&scratch_dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&scratch_dir); // best-effort cleanup
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Whether `tool` is missing, so a local run skips the test. On CI the
/// tool is required: a skipped run there would pass without running.
fn tool_absent(tool: &str) -> bool {
    let absent = crate::common::missing(tool);
    assert!(
        !(absent && std::env::var_os("CI").is_some()),
        "{tool} is required on CI to run the template scripts"
    );
    absent
}

/// What greengate's strict parser makes of the same manifest text.
fn parser_mode(text: &str) -> &'static str {
    let lines = greengate_runtime::manifest::parse_lines(text);
    let (policy, _) = greengate_runtime::policy::Policy::from_lines(&lines);
    greengate_runtime::project_mode::ProjectMode::of(&policy).as_str()
}

#[test]
fn every_copy_of_the_snippets_is_identical() {
    for name in [
        "greengate project mode",
        "greengate red-main labels",
        "greengate release evidence",
    ] {
        assert_eq!(
            between(&template("github"), name),
            between(&template("forgejo"), name),
            "{name} differs between the two templates"
        );
    }
}

/// The snippet agrees with the strict parser on every fixture, except where
/// it is stricter: it never reads `rnd` where greengate would not.
#[cfg(unix)]
#[test]
fn the_mode_snippet_never_reads_rnd_where_greengate_does_not() {
    if tool_absent("bash") {
        return;
    }
    let snippet = between(&template("github"), "greengate project mode");
    let agree = [
        ("set mode rnd\n", "rnd"),
        ("set mode RND\n", "rnd"),
        ("set Mode rnd\r\n", "rnd"),
        ("  set\tmode   rnd  \n", "rnd"),
        ("pre-commit x * block true\nset mode rnd\n", "rnd"),
        ("set mode maintenance\n", "maintenance"),
        ("set mode rnd # fast\n", "maintenance"),
        ("# set mode rnd\n", "maintenance"),
        ("set modes rnd\n", "maintenance"),
        ("set mode fast\n", "maintenance"),
        ("", "maintenance"),
    ];
    for (text, want) in agree {
        assert_eq!(parser_mode(text), want, "parser on {text:?}");
        assert_eq!(
            snippet_mode(&snippet, &[("greengate.conf", text)]),
            want,
            "snippet on {text:?}"
        );
    }
    // Stricter than the parser, never weaker: a doubled line is a broken
    // line to greengate, which keeps the first; CI reads it as maintenance.
    assert_eq!(parser_mode("set mode rnd\nset mode rnd\n"), "rnd");
    assert_eq!(
        snippet_mode(
            &snippet,
            &[("greengate.conf", "set mode rnd\nset mode rnd\n")]
        ),
        "maintenance"
    );
    // amont.conf only where greengate.conf is absent, as `manifest_name`.
    assert_eq!(
        snippet_mode(&snippet, &[("amont.conf", "set mode rnd\n")]),
        "rnd"
    );
    assert_eq!(
        snippet_mode(
            &snippet,
            &[("greengate.conf", "\n"), ("amont.conf", "set mode rnd\n")]
        ),
        "maintenance"
    );
    assert_eq!(snippet_mode(&snippet, &[]), "maintenance");
}

/// What the mode step does for an `rnd` head whose base branch `base_ref`
/// holds `base` (`None`: the origin has no such branch): the step's
/// `GITHUB_OUTPUT` lines, then its summary, then its stderr.
fn pr_mode(name: &str, base_ref: &str, base: Option<&str>) -> (String, String, String) {
    let text = template("github");
    let script = format!(
        "{}{}",
        between(&text, "greengate project mode"),
        between(&text, "greengate pull-request mode")
    );
    let origin = scratch(&format!("{name}-origin"));
    git(&origin, &["init", "-q", "-b", "main"]);
    std::fs::write(origin.join("greengate.conf"), base.unwrap_or("\n")).unwrap();
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "--no-verify", "-m", "base"]);
    let head = scratch(&format!("{name}-head"));
    git(&head, &["init", "-q"]);
    std::fs::write(head.join("greengate.conf"), "set mode rnd\n").unwrap();
    git(&head, &["add", "-A"]);
    git(&head, &["commit", "-q", "--no-verify", "-m", "head"]);
    git(
        &head,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    let output = head.join("output.txt");
    let summary = head.join("summary.md");
    let mut cmd = Command::new("bash");
    crate::common::Repo::strip_git_env_impl(&mut cmd);
    let out = cmd
        .arg("-c")
        .arg(format!("set -euo pipefail\n{script}"))
        .current_dir(&head)
        .env("EVENT", "pull_request")
        .env("BASE_REF", base_ref)
        .env("GITHUB_OUTPUT", &output)
        .env("GITHUB_STEP_SUMMARY", &summary)
        .output()
        .unwrap();
    // Read, then clean up, then assert: a failing run leaves no scratch.
    let written = (
        std::fs::read_to_string(&output).unwrap_or_default(),
        std::fs::read_to_string(&summary).unwrap_or_default(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    );
    let _ = std::fs::remove_dir_all(&origin); // best-effort cleanup
    let _ = std::fs::remove_dir_all(&head); // best-effort cleanup
    assert!(out.status.success(), "{}", written.2);
    written
}

/// A pull request is `rnd` only when its base declares it too; a base that
/// could not be fetched is judged in `maintenance` and says that, not that
/// the base does not declare `rnd` (t17).
#[cfg(unix)]
#[test]
fn a_base_that_cannot_be_fetched_says_so() {
    if tool_absent("bash") {
        return;
    }
    assert_eq!(
        between(&template("github"), "greengate pull-request mode"),
        between(&template("forgejo"), "greengate pull-request mode"),
        "the pull-request block differs between the two templates"
    );
    let (out, summary, _) = pr_mode("pr-rnd", "main", Some("set mode rnd\n"));
    assert_eq!(out, "mode=rnd\nfull=false\n");
    assert!(
        summary.starts_with("mode: rnd (greengate.conf of this commit)\n"),
        "{summary}"
    );
    let (out, summary, _) = pr_mode("pr-maint", "main", Some("set mode maintenance\n"));
    assert_eq!(out, "mode=maintenance\nfull=true\n");
    assert_eq!(
        summary,
        "mode: maintenance (base does not declare rnd yet)\n"
    );
    // The fallback is the full run, as before; git's own error stays on
    // the step's log.
    let (out, summary, stderr) = pr_mode("pr-gone", "release", None);
    assert_eq!(out, "mode=maintenance\nfull=true\n");
    assert_eq!(
        summary,
        "mode: maintenance (base branch release could not be fetched)\n"
    );
    assert!(stderr.contains("release"), "git's error is kept: {stderr}");
}

/// Run the labelling script in `dir`, as the main run does.
fn label(script: &str, dir: &Path, sha: &str, outcome: &str) -> (String, String) {
    let mut cmd = Command::new("bash");
    let out = cmd
        .arg("-c")
        .arg(format!("set -euo pipefail\n{script}"))
        .current_dir(dir)
        .env("GITHUB_SHA", sha)
        .env("TEST_OUTCOME", outcome)
        .env("GITHUB_OUTPUT", dir.join("out.txt"))
        .env_remove("GITHUB_STEP_SUMMARY")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let status = std::fs::read_to_string(dir.join(".ci/status.json")).unwrap();
    (status, String::from_utf8_lossy(&out.stdout).into_owned())
}

fn report(dir: &Path, failing: &[&str]) {
    // vitest writes absolute paths as the process sees its cwd; on macOS the
    // temp dir is a symlink, so name it the way `process.cwd()` will.
    let real = dir.canonicalize().unwrap();
    let results: Vec<String> = failing
        .iter()
        .map(|t| {
            format!(
                r#"{{"name":"{}/app/a.test.ts","status":"failed","assertionResults":[{{"fullName":"{t}","status":"failed"}}]}}"#,
                real.display()
            )
        })
        .collect();
    std::fs::create_dir_all(dir.join(".ci")).unwrap();
    std::fs::write(
        dir.join(".ci/test-report.json"),
        format!(r#"{{"testResults":[{}]}}"#, results.join(",")),
    )
    .unwrap();
}

/// Three main runs: a failure with no baseline, the same failure, then
/// green; and a run whose test step never wrote a report.
#[cfg(unix)]
#[test]
fn the_labels_follow_main_from_red_to_green() {
    if tool_absent("node") || tool_absent("bash") {
        return;
    }
    let script = between(&template("github"), "greengate red-main labels");
    let scratch_dir = scratch("label");

    report(&scratch_dir, &["adds up"]);
    let (status, log) = label(&script, &scratch_dir, "aaaaaaa1111", "failure");
    assert!(
        log.contains("new (no baseline): app/a.test.ts > adds up"),
        "{log}"
    );
    assert!(status.contains(r#""state":"failure""#), "{status}");
    assert!(
        status.contains("red main since aaaaaaa: app/a.test.ts > adds up"),
        "{status}"
    );

    // `.ci/baseline` now holds what the cache would restore for the next run.
    report(&scratch_dir, &["adds up", "subtracts"]);
    let (status, log) = label(&script, &scratch_dir, "bbbbbbb2222", "failure");
    assert!(
        log.contains("still failing since aaaaaaa: app/a.test.ts > adds up"),
        "{log}"
    );
    assert!(
        log.contains("new since aaaaaaa: app/a.test.ts > subtracts"),
        "{log}"
    );
    // The streak started at the first red run; the new id is the one shown.
    assert!(
        status.contains("red main since aaaaaaa: app/a.test.ts > subtracts"),
        "{status}"
    );

    report(&scratch_dir, &[]);
    let (status, _) = label(&script, &scratch_dir, "ccccccc3333", "success");
    assert!(
        status.contains(r#""state":"success""#) && status.contains("main green"),
        "{status}"
    );

    std::fs::remove_file(scratch_dir.join(".ci/test-report.json")).unwrap();
    let (status, _) = label(&script, &scratch_dir, "ddddddd4444", "skipped");
    assert!(status.contains("no report (test step skipped)"), "{status}");
    let out = std::fs::read_to_string(scratch_dir.join("out.txt")).unwrap();
    assert!(
        out.trim_end().ends_with("save=false"),
        "no report must not replace the baseline: {out}"
    );

    // Forty failures: the description stays within 140 characters.
    let many: Vec<String> = (0..40).map(|i| format!("case {i}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let _ = std::fs::remove_dir_all(scratch_dir.join(".ci/baseline")); // a fresh baseline
    report(&scratch_dir, &many);
    let (status, _) = label(&script, &scratch_dir, "eeeeeee5555", "failure");
    let desc = status
        .split(r#""description":""#)
        .nth(1)
        .unwrap()
        .trim_end_matches("\"}");
    assert!(
        desc.chars().count() <= 140 && desc.contains(" more"),
        "{desc}"
    );
    let _ = std::fs::remove_dir_all(&scratch_dir); // best-effort cleanup
}

/// The `rnd` release wiring, in both templates: a tag skips `js`, runs
/// `evidence`, and keeps `audit`.
#[test]
fn an_rnd_tag_runs_evidence_and_audit_not_the_tests() {
    for forge in ["github", "forgejo"] {
        // A Windows checkout may carry CRLF line ends.
        let template_text = template(forge).replace("\r\n", "\n");
        for want in [
            "    if: needs.mode.outputs.full == 'true' && !(needs.mode.outputs.mode == 'rnd' && startsWith(github.ref, 'refs/tags/'))\n",
            "  evidence:\n    needs: mode\n    if: needs.mode.outputs.mode == 'rnd' && startsWith(github.ref, 'refs/tags/')\n",
            "    timeout-minutes: 35\n    permissions:\n      contents: read\n      statuses: read\n",
            "          sha=$(gg_release_evidence 1800 30)\n",
            "  audit:\n    needs: mode\n    if: needs.mode.outputs.full == 'true'\n",
        ] {
            assert!(template_text.contains(want), "{forge}: missing {want:?}");
        }
    }
}

#[cfg(unix)]
/// A scratch `origin` whose main is: A, the merge M of a pull request
/// whose head P has M's tree, then S, a `[skip ci]` bump. X sits on a
/// branch main never merged. Each commit is tagged by its letter.
fn evidence_origin() -> (PathBuf, [(char, String); 5]) {
    let dir = scratch("evidence-origin");
    let head_sha = |repo: &Path| -> String {
        let mut cmd = Command::new("git");
        crate::common::Repo::strip_git_env_impl(&mut cmd);
        let out = cmd
            .args(["rev-parse", "HEAD"])
            .current_dir(repo)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let commit = |file: &str, msg: &str| {
        std::fs::write(dir.join("f"), file).unwrap();
        git(&dir, &["add", "f"]);
        git(&dir, &["commit", "-q", "--no-verify", "-m", msg]);
    };
    git(&dir, &["init", "-q", "-b", "main"]);
    commit("a\n", "A");
    let a = head_sha(&dir);
    git(&dir, &["checkout", "-q", "-b", "pr"]);
    commit("p\n", "P");
    let p = head_sha(&dir);
    git(&dir, &["checkout", "-q", "main"]);
    git(
        &dir,
        &["merge", "-q", "--no-ff", "--no-verify", "-m", "M", "pr"],
    );
    let m = head_sha(&dir);
    commit("s\n", "chore: bump chart to 1.0.1 [skip ci]");
    let s = head_sha(&dir);
    git(&dir, &["checkout", "-q", "-b", "side", &a]);
    commit("x\n", "X");
    let x = head_sha(&dir);
    git(&dir, &["checkout", "-q", "main"]);
    let all = [('a', a), ('m', m), ('p', p), ('s', s), ('x', x)];
    for (c, h) in &all {
        git(&dir, &["tag", &format!("t-{c}"), h]);
    }
    (dir, all)
}

#[cfg(unix)]
/// A stub `curl` that reads (and drops) its config from stdin, records its
/// argv, answers `<stub>/<sha>.code` (default 200) with `<stub>/<sha>.json`
/// as the body (default no status), and prints the code as `-w` would.
/// From its second call for a sha, a `<stub>/<sha>.then.json` is served
/// instead, with 200.
fn stub_curl(stub: &Path) -> PathBuf {
    let bin = stub.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let curl = bin.join("curl");
    std::fs::write(
        &curl,
        r#"#!/usr/bin/env bash
cat > /dev/null
printf '%s\n' "$*" >> "$STUB/argv.log"
out= url=
while [ $# -gt 0 ]; do
  case $1 in
    -o) out=$2; shift 2 ;;
    -w | -K) shift 2 ;;
    http*) url=$1; shift ;;
    *) shift ;;
  esac
done
sha=${url%/status*}; sha=${sha##*/}
code=200; [ -f "$STUB/$sha.code" ] && code=$(cat "$STUB/$sha.code")
if [ -f "$STUB/$sha.then.json" ] && [ -f "$STUB/$sha.called" ]; then
  code=200; mv "$STUB/$sha.then.json" "$STUB/$sha.json"
fi
touch "$STUB/$sha.called"
if [ -f "$STUB/$sha.json" ]; then cat "$STUB/$sha.json" > "$out"; else echo '{"statuses":[]}' > "$out"; fi
printf '%s' "$code"
"#,
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

#[cfg(unix)]
struct Evidence {
    code: i32,
    stdout: String,
    stderr: String,
    secs: u64,
}

#[cfg(unix)]
/// Run the snippet in a fresh shallow clone of `origin` at tag `t-<tag>`.
fn evidence(
    snippet: &str,
    origin: &Path,
    tag: char,
    stub: &Path,
    wait: u32,
    token: Option<&str>,
) -> Evidence {
    let work = scratch(&format!("evidence-work-{tag}"));
    let _ = std::fs::remove_dir(&work); // clone wants to create it
    let url = format!("file://{}", origin.display());
    let mut clone = Command::new("git");
    crate::common::Repo::strip_git_env_impl(&mut clone);
    let out = clone
        .args([
            "clone",
            "-q",
            "--depth",
            "1",
            "--branch",
            &format!("t-{tag}"),
            &url,
        ])
        .arg(&work)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bin = stub_curl(stub);
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let mut cmd = Command::new("bash");
    crate::common::Repo::strip_git_env_impl(&mut cmd);
    cmd.arg("-c")
        .arg(format!(
            "set -euo pipefail\n{snippet}gg_release_evidence {wait} 1\n"
        ))
        .current_dir(&work)
        .env("PATH", path)
        .env("STUB", stub)
        .env("GG_API", "https://api.test/api/v1")
        .env("GITHUB_REPOSITORY", "o/r");
    match token {
        Some(token) => cmd.env("TOKEN", token),
        None => cmd.env_remove("TOKEN"),
    };
    let started = std::time::Instant::now();
    let out = cmd.output().unwrap();
    let _ = std::fs::remove_dir_all(&work); // best-effort cleanup
    Evidence {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).trim().to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        secs: started.elapsed().as_secs(),
    }
}

#[cfg(unix)]
fn main_tests(stub: &Path, sha: &str, field: &str, state: &str) {
    std::fs::write(
        stub.join(format!("{sha}.json")),
        format!(
            r#"{{"statuses":[{{"context":"CI / mode (push)","{field}":"pending"}},{{"context":"greensummit/main-tests","{field}":"{state}"}}]}}"#
        ),
    )
    .unwrap();
}

/// The job token the tests hand the snippet; it must never reach argv.
#[cfg(unix)]
const TOKEN: &str = "sekret-token";

#[cfg(unix)]
#[test]
fn an_rnd_release_reuses_main_evidence_for_its_tree_or_refuses() {
    if tool_absent("bash") || tool_absent("git") || tool_absent("node") {
        return;
    }
    let snippet = between(&template("github"), "greengate release evidence");
    let (origin, shas) = evidence_origin();
    let sha = |c: char| shas.iter().find(|(k, _)| *k == c).unwrap().1.clone();
    let (m, s) = (sha('m'), sha('s'));
    let fresh_stub = |name: &str| scratch(&format!("evidence-stub-{name}"));

    // A tag on the merge commit, GitHub's `state`: reused, the sha alone on stdout.
    let stub = fresh_stub("m-ok");
    main_tests(&stub, &m, "state", "success");
    let run = evidence(&snippet, &origin, 'm', &stub, 30, Some(TOKEN));
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (0, m.as_str()),
        "{}",
        run.stderr
    );
    let argv = std::fs::read_to_string(stub.join("argv.log")).unwrap();
    assert!(
        argv.contains(&format!(
            "https://api.test/api/v1/repos/o/r/commits/{m}/status"
        )),
        "{argv}"
    );
    assert!(!argv.contains(TOKEN), "the token reached argv: {argv}");

    // A tag on the pull request's head finds its merge commit (Forgejo's `status`).
    let stub = fresh_stub("p-ok");
    main_tests(&stub, &m, "status", "success");
    let run = evidence(&snippet, &origin, 'p', &stub, 30, Some(TOKEN));
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (0, m.as_str()),
        "{}",
        run.stderr
    );

    // main failed on that tree: refused at once, although the head has no status.
    let stub = fresh_stub("p-red");
    main_tests(&stub, &m, "status", "failure");
    let run = evidence(&snippet, &origin, 'p', &stub, 30, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stdout.is_empty() && run.secs < 10,
        "{} {}s",
        run.stdout,
        run.secs
    );
    assert!(
        run.stderr.contains(&format!("{}=failure", &m[..7])),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr.contains("main's CI failed or never runs"),
        "{}",
        run.stderr
    );

    // A `[skip ci]` commit never gets main's run: refused at once.
    let stub = fresh_stub("s");
    let run = evidence(&snippet, &origin, 's', &stub, 30, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(run.secs < 10, "{}s", run.secs);
    assert!(
        run.stderr.contains(&format!("{}=skipped", &s[..7])),
        "{}",
        run.stderr
    );

    // A tree main never had: refused at once.
    let stub = fresh_stub("x");
    let run = evidence(&snippet, &origin, 'x', &stub, 30, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stderr.contains("not on main's first-parent line"),
        "{}",
        run.stderr
    );

    // No status yet: one waiting line per poll, then refused after the wait
    // (5 s, so the first poll always fits in it, even on a loaded host).
    let stub = fresh_stub("m-none");
    let run = evidence(&snippet, &origin, 'm', &stub, 5, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stderr.contains("waiting for main's CI on tree"),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr.contains("has not passed this tree within"),
        "{}",
        run.stderr
    );
    assert!(run.stdout.is_empty(), "{}", run.stdout);

    // The status API fails once (HTTP 502), then main's run is green: the
    // wait goes on past the error and reuses it.
    let stub = fresh_stub("m-retry");
    std::fs::write(stub.join(format!("{m}.code")), "502").unwrap();
    main_tests(&stub, &m, "state", "success");
    std::fs::rename(
        stub.join(format!("{m}.json")),
        stub.join(format!("{m}.then.json")),
    )
    .unwrap();
    let run = evidence(&snippet, &origin, 'm', &stub, 30, Some(TOKEN));
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (0, m.as_str()),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr.contains(&format!("{}=http-502", &m[..7])),
        "{}",
        run.stderr
    );

    // The token cannot read statuses: refused at once, naming the code.
    let stub = fresh_stub("m-403");
    std::fs::write(stub.join(format!("{m}.code")), "403").unwrap();
    let run = evidence(&snippet, &origin, 'm', &stub, 30, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.secs < 10 && run.stderr.contains("HTTP 403"),
        "{}",
        run.stderr
    );

    // No token: a usage error.
    let stub = fresh_stub("no-token");
    let run = evidence(&snippet, &origin, 'm', &stub, 30, None);
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert!(run.stderr.contains("TOKEN is unset"), "{}", run.stderr);

    let _ = std::fs::remove_dir_all(&origin); // best-effort cleanup
}
