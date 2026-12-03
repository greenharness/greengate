//! The project-mode parts of the JS CI templates (decisions ADR-0094): the
//! shell snippet that reads `set mode`, and the script that labels a red
//! main. Both are copied verbatim between markers into each template (and
//! the mode snippet into the `merge-when-green` skill), so these tests read
//! them out of the templates and run them.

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
    for name in ["greengate project mode", "greengate red-main labels"] {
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
