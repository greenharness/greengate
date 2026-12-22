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

fn lang_template(forge: &str, lang: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/ci")
        .join(forge)
        .join(format!("{lang}.yaml"));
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
    // Unique per call: `cargo test` runs these tests as threads of one
    // process, so the process id alone would let two tests share a dir and
    // one would remove the other's origin.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("gg-ci-{name}-{}-{call}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir); // best-effort: a stale scratch dir
    std::fs::create_dir_all(&dir).unwrap();
    dir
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
    let (policy, _) = greengate_runtime::manifest::trusted_policy(&lines, "greengate.conf");
    greengate_runtime::project_mode::ProjectMode::of(&policy).as_str()
}

#[test]
fn every_copy_of_the_snippets_is_identical() {
    for name in [
        "greengate project mode",
        "greengate red-main labels",
        "greengate release evidence",
        "greengate verified gate",
    ] {
        assert_eq!(
            between(&template("github"), name),
            between(&template("forgejo"), name),
            "{name} differs between the two templates"
        );
    }
}

/// The two forges, with the directory each one's workflows live under.
const FORGES: [(&str, &str); 2] = [("github", ".github"), ("forgejo", ".forgejo")];

/// Every name a `# >>> greengate <name> (keep every copy identical)` line of
/// `text` opens.
fn marker_names(text: &str) -> std::collections::BTreeSet<String> {
    text.lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("# >>> greengate ")?
                .strip_suffix(" (keep every copy identical)")
        })
        .map(str::to_string)
        .collect()
}

/// The names the templates mark are the names the binary knows: a block a
/// template gained without a snippet file would never be compared, and a
/// snippet file no template marks would compare against nothing.
#[test]
fn the_templates_mark_exactly_the_known_names() {
    let known: std::collections::BTreeSet<String> = greengate_runtime::ci_snippets::SNIPPETS
        .iter()
        .map(|s| s.name.to_string())
        .collect();
    assert_eq!(known.len(), 8);
    // The js templates carry every block but the two `main` ones; the rust, go and python templates
    // carry the three language-neutral ones (`sign evidence` names its gate
    // through `$GATE`), and GitHub's also `project mode`. The rest belong to
    // the js `mode` job and its rnd release, which those families do not have
    // (2026-12-21, f346).
    let neutral: std::collections::BTreeSet<String> =
        ["main note", "main verified", "sign evidence"]
            .iter()
            .map(|s| s.to_string())
            .collect();
    let js: std::collections::BTreeSet<String> = known
        .iter()
        .filter(|n| !n.starts_with("main "))
        .cloned()
        .collect();
    for (forge, _) in FORGES {
        assert_eq!(marker_names(&template(forge)), js, "{forge}/js.yaml");
        // GitHub's also read the mode: they reuse a pull request's run in
        // `maintenance` alone (ADR-0110), which Forgejo does not offer yet.
        let mut wanted = neutral.clone();
        if forge == "github" {
            wanted.insert("project mode".to_string());
        }
        for lang in ["rust", "go", "python"] {
            assert_eq!(
                marker_names(&lang_template(forge, lang)),
                wanted,
                "{forge}/{lang}.yaml"
            );
        }
    }
}

/// Each embedded snippet file is the block in both templates, with the forge's
/// directory in place of `{forge_dir}`.
#[test]
fn every_embedded_snippet_equals_the_block_in_both_templates() {
    for (forge, dir) in FORGES {
        for snippet in &greengate_runtime::ci_snippets::SNIPPETS {
            let wanted = snippet.body.replace("{forge_dir}", dir);
            let files: Vec<(String, String)> =
                if snippet.name.starts_with("main ") || snippet.name == "sign evidence" {
                    ["rust", "go", "python"]
                        .iter()
                        .map(|l| (format!("{forge}/{l}.yaml"), lang_template(forge, l)))
                        .chain(
                            (snippet.name == "sign evidence")
                                .then(|| (format!("{forge}/js.yaml"), template(forge))),
                        )
                        .collect()
                } else if snippet.name == "project mode" && forge == "github" {
                    ["rust", "go", "python"]
                        .iter()
                        .map(|l| (format!("{forge}/{l}.yaml"), lang_template(forge, l)))
                        .chain([(format!("{forge}/js.yaml"), template(forge))])
                        .collect()
                } else {
                    vec![(format!("{forge}/js.yaml"), template(forge))]
                };
            for (name, text) in files {
                assert_eq!(
                    between(&text, &format!("greengate {}", snippet.name)),
                    wanted,
                    "{} differs between its snippet file and {name}",
                    snippet.name
                );
            }
        }
    }
}

/// The binary's own comparison reads both templates as in step, and reports a
/// block of which one byte changed.
#[test]
fn a_changed_byte_in_a_copy_is_reported() {
    use greengate_runtime::ci_snippets::{inspect, Status};
    for (forge, dir) in FORGES {
        // A CRLF checkout (Git for Windows) reads the template with `\r\n`;
        // the fixture below is written with `\n`.
        let text = template(forge).replace("\r\n", "\n");
        let clean = inspect(&text, dir).unwrap();
        assert_eq!(clean.found.len(), 6);
        assert!(clean.found.iter().all(|f| f.status == Status::Matches));
        assert_eq!(clean.rewritten, text, "{forge}: a match rewrites nothing");

        let changed = text.replacen(
            "return 1\n          }\n          # <<< greengate verified gate",
            "return 2\n          }\n          # <<< greengate verified gate",
            1,
        );
        assert_ne!(changed, text, "the fixture changes a byte");
        let got = inspect(&changed, dir).unwrap();
        let differing: Vec<&str> = got
            .found
            .iter()
            .filter(|f| f.status.is_differs())
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(differing, ["verified gate"], "{forge}");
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
        ("# set mode rnd\n", "rnd"),
        ("set modes rnd\n", "maintenance"),
        ("set mode\n", "maintenance"),
        ("set mode=maintenance\n", "maintenance"),
        ("set modes maintenance\n", "maintenance"),
        ("set mode fast\n", "maintenance"),
        ("", "rnd"),
        ("\n", "rnd"),
        ("# nothing here\n", "rnd"),
        ("pre-commit x * block true\n", "rnd"),
        ("set mode rnd\nset mode rnd\n", "maintenance"),
        ("set mode rnd\nset mode maintenance\n", "maintenance"),
    ];
    for (text, want) in agree {
        assert_eq!(parser_mode(text), want, "parser on {text:?}");
        assert_eq!(
            snippet_mode(&snippet, &[("greengate.conf", text)]),
            want,
            "snippet on {text:?}"
        );
    }
    // amont.conf only where greengate.conf is absent, as `manifest_name`.
    assert_eq!(
        snippet_mode(&snippet, &[("amont.conf", "set mode rnd\n")]),
        "rnd"
    );
    assert_eq!(
        snippet_mode(
            &snippet,
            &[
                ("greengate.conf", "set mode maintenance\n"),
                ("amont.conf", "set mode rnd\n")
            ]
        ),
        "maintenance"
    );
    assert_eq!(snippet_mode(&snippet, &[]), "maintenance");
}

/// A `git show` that fails is maintenance, not an empty file read as rnd, and
/// the cause goes to stderr.
#[cfg(unix)]
#[test]
fn a_failing_git_show_is_maintenance() {
    use std::os::unix::fs::PermissionsExt;
    if tool_absent("bash") {
        return;
    }
    let snippet = between(&template("github"), "greengate project mode");
    let dir = scratch("mode-show");
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("greengate.conf"), "set mode rnd\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "--no-verify", "-m", "fixture"]);
    let bin = scratch("mode-show-bin");
    let fake = bin.join("git");
    std::fs::write(
        &fake,
        "#!/bin/sh\nif [ \"$1\" = show ]; then exit 1; fi\nexec \"$REAL_GIT\" \"$@\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let real = real_git();
    let mut cmd = Command::new("bash");
    crate::common::Repo::strip_git_env_impl(&mut cmd);
    let out = cmd
        .arg("-c")
        .arg(format!("set -euo pipefail\n{snippet}gg_mode HEAD\n"))
        .current_dir(&dir)
        .env("REAL_GIT", real)
        .env("PATH", path_with_first(&bin))
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
    let _ = std::fs::remove_dir_all(&bin); // best-effort cleanup
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "maintenance");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("failed"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `PATH` with `dir` searched first.
fn path_with_first(dir: &Path) -> std::ffi::OsString {
    let current = std::env::var_os("PATH").unwrap_or_default();
    std::env::join_paths(std::iter::once(dir.to_path_buf()).chain(std::env::split_paths(&current)))
        .unwrap()
}

/// The `git` on `PATH`, for the fake to hand through to.
fn real_git() -> String {
    let real = Command::new("sh")
        .arg("-c")
        .arg("command -v git")
        .output()
        .unwrap();
    String::from_utf8_lossy(&real.stdout).trim().to_string()
}

/// What the mode step does for an `rnd` head whose base branch `base_ref`
/// holds `base` (`None`: the origin has no such branch): the step's
/// `GITHUB_OUTPUT` lines, then its summary, then its stderr.
fn pr_mode(
    name: &str,
    base_ref: &str,
    base: Option<&str>,
    head_conf: &str,
    bin: Option<&Path>,
) -> (String, String, String) {
    let text = template("github");
    let script = format!(
        "{}{}",
        between(&text, "greengate project mode"),
        between(&text, "greengate pull-request mode")
    );
    let origin = scratch(&format!("{name}-origin"));
    git(&origin, &["init", "-q", "-b", "main"]);
    match base {
        Some(conf) => std::fs::write(origin.join("greengate.conf"), conf).unwrap(),
        None => std::fs::write(origin.join("README"), "x\n").unwrap(),
    }
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "--no-verify", "-m", "base"]);
    let head = scratch(&format!("{name}-head"));
    git(&head, &["init", "-q"]);
    std::fs::write(head.join("greengate.conf"), head_conf).unwrap();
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
    if let Some(bin) = bin {
        cmd.env("PATH", path_with_first(bin))
            .env("REAL_GIT", real_git());
    }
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
    let (out, summary, _) = pr_mode(
        "pr-rnd",
        "main",
        Some("set mode rnd\n"),
        "set mode rnd\n",
        None,
    );
    assert_eq!(out, "mode=rnd\nfull=false\n");
    assert!(
        summary.starts_with("mode: rnd (greengate.conf of this commit)\n"),
        "{summary}"
    );
    let (out, summary, _) = pr_mode(
        "pr-maint",
        "main",
        Some("set mode maintenance\n"),
        "set mode rnd\n",
        None,
    );
    assert_eq!(out, "mode=maintenance\nfull=true\n");
    assert_eq!(summary, "mode: maintenance (base declares maintenance)\n");
    // A head that deletes `set mode maintenance` defaults to rnd, and the
    // base still says maintenance: the downgrade guard judges it so.
    let (out, summary, _) = pr_mode(
        "pr-deleted",
        "main",
        Some("set mode maintenance\n"),
        "# no mode\n",
        None,
    );
    assert_eq!(out, "mode=maintenance\nfull=true\n");
    assert_eq!(summary, "mode: maintenance (base declares maintenance)\n");
    // A defaulted head over a base that agrees says it is a default.
    let (out, summary, _) = pr_mode("pr-default", "main", Some("# none\n"), "# none\n", None);
    assert_eq!(out, "mode=rnd\nfull=false\n");
    assert!(
        summary.starts_with("mode: rnd (no set mode line in greengate.conf, the default)\n"),
        "{summary}"
    );
    // The fallback is the full run, as before; git's own error stays on
    // the step's log.
    let (out, summary, stderr) = pr_mode("pr-gone", "release", None, "set mode rnd\n", None);
    assert_eq!(out, "mode=maintenance\nfull=true\n");
    assert_eq!(
        summary,
        "mode: maintenance (base branch release could not be fetched)\n"
    );
    assert!(stderr.contains("release"), "git's error is kept: {stderr}");
    // A base without a greengate.conf is maintenance, and says so.
    let (out, summary, _) = pr_mode("pr-noconf", "main", None, "set mode rnd\n", None);
    assert_eq!(out, "mode=maintenance\nfull=true\n");
    assert_eq!(summary, "mode: maintenance (base has no greengate.conf)\n");
    // A keyless head over a base without one is judged the same way.
    let (out, summary, _) = pr_mode("pr-noconf-keyless", "main", None, "# none\n", None);
    assert_eq!(out, "mode=maintenance\nfull=true\n");
    assert_eq!(summary, "mode: maintenance (base has no greengate.conf)\n");
}

/// A `git` that fails `show FETCH_HEAD:...` and passes everything else on.
#[cfg(unix)]
fn git_failing_base_show(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let fake = dir.join("git");
    std::fs::write(
        &fake,
        "#!/bin/sh\ncase \"$1 $2\" in \"show FETCH_HEAD:\"*) exit 1 ;; esac\nexec \"$REAL_GIT\" \"$@\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A base whose `git show` fails is maintenance, never a base read as empty.
#[cfg(unix)]
#[test]
fn a_base_whose_git_show_fails_is_maintenance() {
    if tool_absent("bash") {
        return;
    }
    let bin = scratch("pr-show-bin");
    git_failing_base_show(&bin);
    let (out, summary, stderr) = pr_mode(
        "pr-show",
        "main",
        Some("set mode rnd\n"),
        "set mode rnd\n",
        Some(&bin),
    );
    let _ = std::fs::remove_dir_all(&bin); // best-effort cleanup
    assert_eq!(out, "mode=maintenance\nfull=true\n", "{stderr}");
    assert!(
        summary.starts_with("mode: maintenance (base mode could not be read"),
        "{summary}"
    );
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
fn a_tag_in_either_mode_runs_evidence_and_audit_not_the_tests() {
    for forge in ["github", "forgejo"] {
        // A Windows checkout may carry CRLF line ends.
        let template_text = template(forge).replace("\r\n", "\n");
        let from = template_text.find("  evidence:\n").unwrap();
        let to = template_text.find("  audit:\n").unwrap();
        assert_timeout_exceeds_wait(&format!("{forge}/js"), &template_text[from..to]);
        for want in [
            "    if: needs.mode.outputs.full == 'true' && !startsWith(github.ref, 'refs/tags/')\n",
            "  evidence:\n    needs: mode\n    if: startsWith(github.ref, 'refs/tags/')\n",
            "    timeout-minutes: 50\n",
            "    permissions:\n      contents: read\n      statuses: read\n",
            "            sha=$(gg_release_evidence 1800 30)\n            note_wait=900\n",
            "            sha=none\n            note_wait=2700 # no status wait came first: 45 min alone\n",
            "          gg_signed_note \"$(git rev-parse 'HEAD^{tree}')\" \"$note_wait\" 30\n",
            "greensummit@9a54c1db68fc641e123f91fbb98a715bba5474ab # v2.0.0\n        with:\n          principal: ci@main\n          platform: linux\n",
            "          gg_verified_gate \"$GATES\" \"$tree\"\n",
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
/// Run the snippet's `gg_release_evidence` in a fresh shallow clone of
/// `origin` at tag `t-<tag>`.
fn evidence(
    snippet: &str,
    origin: &Path,
    tag: char,
    stub: &Path,
    wait: u32,
    token: Option<&str>,
) -> Evidence {
    evidence_call(
        snippet,
        origin,
        tag,
        stub,
        &format!("gg_release_evidence {wait} 1"),
        token,
    )
}

#[cfg(unix)]
/// Run the snippet, then `call`, in a fresh shallow clone of `origin` at
/// tag `t-<tag>`.
fn evidence_call(
    snippet: &str,
    origin: &Path,
    tag: char,
    stub: &Path,
    call: &str,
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
        .arg(format!("set -euo pipefail\n{snippet}{call}\n"))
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

/// The comment that opens the job after `sign` in both templates.
const AFTER_SIGN: &str = "\n  # Release, in either mode";

/// The `sign` job of `forge`'s template, from its key to the next job.
fn sign_job(forge: &str) -> String {
    let text = template(forge).replace("\r\n", "\n");
    let start = text.find("\n  sign:\n").expect("no `  sign:` job");
    let rest = &text[start + 1..];
    let end = rest[1..]
        .find(AFTER_SIGN)
        .unwrap_or_else(|| panic!("no {AFTER_SIGN:?} after the sign job"));
    rest[..end + 1].to_string()
}

/// rnd main signs `ci-main-js` in a job of its own, only after `js`
/// succeeded, and no other job sees the key (ADR-0087: a red main signs
/// nothing; the key never shares a container with the tests).
#[test]
fn only_the_sign_job_holds_the_key_and_only_after_js_passed() {
    for forge in ["github", "forgejo"] {
        let job = sign_job(forge);
        for want in [
            "  sign:\n    needs: [mode, js]\n    if: github.event_name == 'push' && github.ref == 'refs/heads/main'\n",
            "      contents: write # refs/notes/greensummit\n",
            "/sign@9a54c1db68fc641e123f91fbb98a715bba5474ab # v2.0.0\n        with:\n          key: ${{ secrets.ATTEST_SIGNING_KEY }}\n          gates: ci-main-js\n",
            "            pushed | already-present)\n",
        ] {
            assert!(job.contains(want), "{forge}: sign job lacks {want:?}");
        }
        assert!(
            !job.contains("always()"),
            "{forge}: sign runs on a red main"
        );
        assert!(
            !job.contains("npm "),
            "{forge}: sign runs the repository's code"
        );
        assert_eq!(
            template(forge).matches("ATTEST_SIGNING_KEY }}").count(),
            1,
            "{forge}: another job sees the key"
        );
    }
}

#[cfg(unix)]
/// Put a greensummit-shaped note naming `gates` on `origin`'s tree of `rev`.
fn note(origin: &Path, rev: &str, gates: &str) {
    let mut cmd = Command::new("git");
    crate::common::Repo::strip_git_env_impl(&mut cmd);
    let out = cmd
        .args(["rev-parse", &format!("{rev}^{{tree}}")])
        .current_dir(origin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "rev-parse {rev}^{{tree}}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tree = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let body = format!("greensummit-v2\ntree {tree}\ngates {gates}\nplatform x86_64-linux\n");
    git(
        origin,
        &[
            "notes",
            "--ref",
            "greensummit",
            "add",
            "-f",
            "-m",
            &body,
            &tree,
        ],
    );
}

#[cfg(unix)]
#[test]
fn an_rnd_release_waits_for_main_s_ci_main_js_note() {
    if tool_absent("bash") || tool_absent("git") || tool_absent("awk") {
        return;
    }
    let snippet = between(&template("github"), "greengate release evidence");
    let call = "gg_signed_note \"$(git rev-parse 'HEAD^{tree}')\" 2 1";
    let stub = scratch("note-stub");

    // No notes on origin yet: "not yet", a waiting line, then refused after
    // the wait with what, why and next, each within 80 columns.
    let (origin, _) = evidence_origin();
    let run = evidence_call(&snippet, &origin, 'm', &stub, call, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    for want in [
        "waiting for the ci-main-js note on tree",
        "signed no ci-main-js note.",
        "why: main's sign job failed, or ATTEST_SIGNING_KEY is unset.",
        "next: set ATTEST_SIGNING_KEY if unset, re-run main's sign",
        "  job, then this release; see",
        "  https://greenharness.github.io/greengate/ci.html#signing-mains-evidence",
    ] {
        assert!(run.stderr.contains(want), "{want}: {}", run.stderr);
    }
    // The snippet's own lines (ASCII) fit 80 columns; git's are not ours.
    let ours = ["waiting ", "main's ", "why: ", "next: ", "  job", "  https"];
    assert!(
        run.stderr
            .lines()
            .filter(|l| ours.iter().any(|p| l.starts_with(p)))
            .all(|l| l.len() <= 80),
        "a line wider than 80 columns: {}",
        run.stderr
    );
    assert!(!run.stderr.contains("+U+"), "{}", run.stderr);

    // A note on the tree that names other gates, or a longer name: refused
    // on the first look (wait 0), saying the note names no ci-main-js.
    let once = "gg_signed_note \"$(git rev-parse 'HEAD^{tree}')\" 0 1";
    note(&origin, "t-m", "pre-push-typecheck ci-main-js2");
    let run = evidence_call(&snippet, &origin, 'm', &stub, once, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stderr
            .contains("has a note, but it names no ci-main-js"),
        "{}",
        run.stderr
    );

    // The note names ci-main-js as a word: found on the first look.
    note(&origin, "t-m", "pre-push-typecheck ci-main-js");
    let run = evidence_call(&snippet, &origin, 'm', &stub, once, Some(TOKEN));
    assert_eq!(run.code, 0, "{}", run.stderr);

    // The pull request's head has the merge commit's tree: the same note.
    let run = evidence_call(&snippet, &origin, 'p', &stub, once, Some(TOKEN));
    assert_eq!(run.code, 0, "{}", run.stderr);

    // Origin cannot be read: 3, with the reason and what to do.
    let unreachable = format!(
        "git remote set-url origin file://{}/gone && {once}",
        origin.display()
    );
    let run = evidence_call(&snippet, &origin, 'm', &stub, &unreachable, Some(TOKEN));
    assert_eq!(run.code, 3, "{}", run.stderr);
    assert!(
        run.stderr
            .contains("could not read refs/notes/greensummit from origin")
            && run
                .stderr
                .contains("next: check the network and the job token"),
        "{}",
        run.stderr
    );

    // A missing or non-numeric argument: a usage error.
    for bad in [
        "gg_signed_note",
        "gg_signed_note abc 2",
        "gg_signed_note abc x 1",
    ] {
        let run = evidence_call(&snippet, &origin, 'm', &stub, bad, Some(TOKEN));
        assert_eq!(run.code, 2, "{bad}: {}", run.stderr);
        assert!(
            run.stderr.contains("usage: gg_signed_note"),
            "{}",
            run.stderr
        );
    }

    let _ = std::fs::remove_dir_all(&origin); // best-effort cleanup
}

/// The release's decision: only a verified `ci-main-js` element ships it.
#[cfg(unix)]
#[test]
fn only_a_verified_ci_main_js_ships_the_release() {
    if tool_absent("bash") {
        return;
    }
    let snippet = between(&template("forgejo"), "greengate verified gate");
    for (gates, code) in [
        ("", 1),
        ("[]", 1),
        (r#"["ci-main-js2"]"#, 1),
        (r#"["pre-push-typecheck"]"#, 1),
        (r#"["pre-push-typecheck","ci-main-js"]"#, 0),
    ] {
        let mut cmd = Command::new("bash");
        let out = cmd
            .arg("-c")
            .arg(format!(
                "set -euo pipefail\n{snippet}gg_verified_gate \"$GATES\" abc1234\n"
            ))
            .env("GATES", gates)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{gates:?}: {stderr}");
        if code == 1 {
            assert!(
                stderr.contains("no verified ci-main-js on linux for tree abc1234"),
                "{stderr}"
            );
        }
    }
}

/// The longest wait of an `evidence` job: the numbers its `gg_main_note`
/// call or `note_wait=` assignments carry, and for the JS `rnd` path the
/// status wait first (`gg_release_evidence <wait> <poll>`) and then the
/// 900 s note wait.
fn longest_wait(job: &str) -> u64 {
    let number = |s: &str| s.trim_matches('"').parse::<u64>().ok();
    let mut longest = 0;
    let mut status = 0;
    for l in job.lines().map(str::trim) {
        if let Some(rest) = l.strip_prefix("gg_main_note ") {
            let w: Vec<&str> = rest.split_whitespace().collect();
            longest = longest.max(number(w[w.len() - 2]).unwrap_or(0));
        } else if let Some(rest) = l.strip_prefix("note_wait=") {
            longest =
                longest.max(number(rest.split_whitespace().next().unwrap_or("")).unwrap_or(0));
            if rest.starts_with("900") {
                // the `rnd` leg: the status wait came first
                longest = longest.max(900 + status);
            }
        } else if let Some(rest) = l.split("gg_release_evidence ").nth(1) {
            status = number(rest.split_whitespace().next().unwrap_or("")).unwrap_or(0);
        }
    }
    longest
}

fn assert_timeout_exceeds_wait(name: &str, job: &str) {
    let minutes: u64 = job
        .lines()
        .find_map(|l| l.trim().strip_prefix("timeout-minutes: "))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or_else(|| panic!("{name}: evidence has no timeout-minutes"));
    let wait = longest_wait(job);
    assert!(wait > 0, "{name}: found no wait in the evidence job");
    assert!(
        minutes * 60 > wait,
        "{name}: timeout-minutes {minutes} does not exceed its {wait} s wait"
    );
}

/// The rust, go and python templates in a Maintenance (or any) repository:
/// a `v*` tag skips the suite job and runs `evidence`, main's push signs
/// `ci-main-<lang>` in a job of its own, only after the suite job passed.
#[test]
fn a_tag_in_every_language_template_runs_evidence_not_the_suite() {
    for forge in ["github", "forgejo"] {
        for lang in ["rust", "go", "python"] {
            let text = lang_template(forge, lang).replace("\r\n", "\n");
            let gate = format!("ci-main-{lang}");
            for want in [
                format!("jobs:\n  {lang}:\n"),
                "    if: ${{ !startsWith(github.ref, 'refs/tags/') }}\n".to_string(),
                format!("  sign:\n    needs: {lang}\n    if: github.event_name == 'push' && github.ref == 'refs/heads/main'\n"),
                "      contents: write # refs/notes/greensummit\n".to_string(),
                format!("/sign@9a54c1db68fc641e123f91fbb98a715bba5474ab # v2.0.0\n        with:\n          key: ${{{{ secrets.ATTEST_SIGNING_KEY }}}}\n          gates: {gate}\n"),
                "  evidence:\n    if: startsWith(github.ref, 'refs/tags/')\n".to_string(),
                "    timeout-minutes: 50\n".to_string(),
                format!("          gg_main_note {gate} \"$(git rev-parse 'HEAD^{{tree}}')\" 2700 30\n"),
                "          principal: ci@main\n          platform: linux\n".to_string(),
                format!("          gg_main_verified {gate} \"$GATES\" \"$tree\"\n"),
            ] {
                assert!(text.contains(&want), "{forge}/{lang}: missing {want:?}");
            }
            let sign = &text[text.find("  sign:\n").unwrap()..text.find("  evidence:\n").unwrap()];
            assert!(
                !sign.contains("always()"),
                "{forge}/{lang}: sign runs on a red main"
            );
            assert_eq!(
                text.matches("ATTEST_SIGNING_KEY }}").count(),
                1,
                "{forge}/{lang}: another job sees the key"
            );
            // The suite job is the only one that tests; `evidence` and
            // `sign` run no repository code.
            let evidence = &text
                [text.find("  evidence:\n").unwrap()..text.find("  # pre-push-audit-").unwrap()];
            for test in ["cargo ", "go test", "pytest", "pip "] {
                assert!(
                    !evidence.contains(test) && !sign.contains(test),
                    "{forge}/{lang}: {test}"
                );
            }
            // The job outlives the longest wait it makes.
            assert_timeout_exceeds_wait(&format!("{forge}/{lang}"), evidence);
            // `audit` still runs on a tag, blocking.
            assert!(text.contains("  audit:\n"), "{forge}/{lang}: no audit");
        }
    }
}

/// `gg_main_note` and `gg_main_verified`, as the rust template carries them:
/// a tree main never signed is refused after the wait; a note naming the
/// gate as a whole word ships; only a verified element of the gate passes.
#[cfg(unix)]
#[test]
fn a_tag_on_an_unsigned_tree_is_refused_and_a_signed_one_is_not() {
    if tool_absent("bash") || tool_absent("git") || tool_absent("awk") {
        return;
    }
    let snippet = between(&lang_template("github", "rust"), "greengate main note");
    let stub = scratch("lang-note-stub");
    let call = "gg_main_note ci-main-rust \"$(git rev-parse 'HEAD^{tree}')\" 2 1";

    let (origin, _) = evidence_origin();
    let run = evidence_call(&snippet, &origin, 'm', &stub, call, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    for want in [
        "evidence: waiting for the ci-main-rust note on tree",
        "no ci-main-rust note for tree",
        "why: main's CI never passed this tree",
        "secret ATTEST_SIGNING_KEY, re-run main's sign job, then this",
    ] {
        assert!(run.stderr.contains(want), "{want}: {}", run.stderr);
    }
    assert!(
        run.stderr
            .lines()
            .all(|l| l.starts_with("evidence:") || l.starts_with("  ")),
        "a line without the prefix or an indent: {}",
        run.stderr
    );
    assert!(
        run.stderr.lines().all(|l| l.len() <= 80),
        "a line wider than 80 columns: {}",
        run.stderr
    );

    // A note naming another language's gate, or a longer name, is no evidence.
    let once = "gg_main_note ci-main-rust \"$(git rev-parse 'HEAD^{tree}')\" 0 1";
    note(&origin, "t-m", "ci-main-js ci-main-rust2");
    let run = evidence_call(&snippet, &origin, 'm', &stub, once, Some(TOKEN));
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stderr
            .contains("has a note, but it names no ci-main-rust"),
        "{}",
        run.stderr
    );
    // The word itself is found at once.
    note(&origin, "t-m", "pre-push-cargo-test ci-main-rust");
    let run = evidence_call(&snippet, &origin, 'm', &stub, once, Some(TOKEN));
    assert_eq!(run.code, 0, "{}", run.stderr);
    // No gate, or a non-numeric wait, is a usage error.
    let run = evidence_call(
        &snippet,
        &origin,
        'm',
        &stub,
        "gg_main_note '' tree 1 1",
        Some(TOKEN),
    );
    assert_eq!(run.code, 2, "{}", run.stderr);
    for bad in [
        "gg_main_note ci-main-rust '' 1 1",
        "gg_main_note ci-main-rust tree x 1",
        "gg_main_note ci-main-rust tree 1 ''",
    ] {
        let run = evidence_call(&snippet, &origin, 'm', &stub, bad, Some(TOKEN));
        assert_eq!(run.code, 2, "{bad}: {}", run.stderr);
        assert!(run.stderr.starts_with("evidence: usage:"), "{}", run.stderr);
    }
    // Origin cannot be read: 3, with the reason and what to do.
    let unreachable = format!(
        "git remote set-url origin file://{}/gone && {once}",
        origin.display()
    );
    let run = evidence_call(&snippet, &origin, 'm', &stub, &unreachable, Some(TOKEN));
    assert_eq!(run.code, 3, "{}", run.stderr);
    assert!(
        run.stderr
            .contains("evidence: could not read refs/notes/greensummit")
            && run.stderr.contains("evidence: next: check the network"),
        "{}",
        run.stderr
    );
    // A poll below 1 would hammer origin: usage too.
    let zero = "gg_main_note ci-main-rust \"$(git rev-parse 'HEAD^{tree}')\" 5 0";
    let run = evidence_call(&snippet, &origin, 'm', &stub, zero, Some(TOKEN));
    assert_eq!(run.code, 2, "{}", run.stderr);
    let zeros = "gg_main_note ci-main-rust \"$(git rev-parse 'HEAD^{tree}')\" 5 00";
    let run = evidence_call(&snippet, &origin, 'm', &stub, zeros, Some(TOKEN));
    assert_eq!(run.code, 2, "{}", run.stderr);
    let _ = std::fs::remove_dir_all(&origin);

    let verified = between(&lang_template("forgejo", "go"), "greengate main verified");
    let out = Command::new("bash")
        .arg("-c")
        .arg(format!("{verified}gg_main_verified '' '[]' abc1234\n"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    for (gates, code) in [
        ("", 1),
        ("[]", 1),
        (r#"["ci-main-go2"]"#, 1),
        (r#"["ci-main-js"]"#, 1),
        (r#"["pre-push-go-test","ci-main-go"]"#, 0),
    ] {
        let out = Command::new("bash")
            .arg("-c")
            .arg(format!(
                "set -euo pipefail\n{verified}gg_main_verified ci-main-go \"$GATES\" abc1234\n"
            ))
            .env("GATES", gates)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "{gates:?}: {stderr}");
        if code == 1 {
            assert!(
                stderr.contains("evidence: no verified ci-main-go on linux for tree abc1234"),
                "{stderr}"
            );
        }
    }
}

/// The ref of an action line (`uses: <ref>` or `- uses: <ref>`), or `None`
/// for any other line. Matched on the key, not a substring: the templates'
/// `statuses: write` lines contain `uses:`.
fn action_ref(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let key = trimmed
        .strip_prefix("- ")
        .map(str::trim_start)
        .unwrap_or(trimmed);
    Some(key.strip_prefix("uses:")?.trim())
}

/// `text` without the quotes YAML allows around a scalar.
fn unquote(text: &str) -> &str {
    text.trim().trim_matches(['"', '\''])
}

/// Whether `reference` is `<owner>/<repo>[/<path>]@<40 lowercase hex> # vX.Y.Z`,
/// quotes allowed around the part before the comment.
fn pinned(reference: &str) -> bool {
    let Some((action, comment)) = reference.split_once(" # ") else {
        return false;
    };
    let Some((name, sha)) = unquote(action).rsplit_once('@') else {
        return false;
    };
    let sha_ok = sha.len() == 40 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let tag_ok = comment.trim().strip_prefix('v').is_some_and(|version| {
        let mut parts = 0;
        version.split('.').all(|part| {
            parts += 1;
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())
        }) && parts == 3
    });
    name.contains('/') && sha_ok && tag_ok
}

/// Every action a template (or the docs' copy of one) names is pinned to a
/// commit sha with its exact tag as a comment, so a repository that copies
/// it runs the code it copied, not whatever the tag points at later.
#[test]
fn every_template_action_is_pinned_by_sha() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for forge in std::fs::read_dir(root.join("templates/ci")).unwrap() {
        let forge = forge.unwrap().path();
        if !forge.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&forge).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "yaml" || e == "yml") {
                files.push(path);
            }
        }
    }
    files.sort();
    // A floor, so an emptied or moved directory cannot pass with nothing read.
    assert!(
        files.len() >= 8,
        "found {} templates under templates/ci, expected at least 8",
        files.len()
    );
    files.push(root.join("docs/ci.md"));

    let mut scanned = 0;
    let mut offenders = Vec::new();
    for template_path in &files {
        let text = std::fs::read_to_string(template_path)
            .unwrap_or_else(|e| panic!("{}: {e}", template_path.display()));
        for (index, line) in text.lines().enumerate() {
            let Some(reference) = action_ref(line) else {
                continue;
            };
            let bare = unquote(reference);
            if bare.starts_with("./") || bare.starts_with("docker://") {
                continue;
            }
            scanned += 1;
            if !pinned(reference) {
                let shown = template_path.strip_prefix(&root).unwrap_or(template_path);
                offenders.push(format!(
                    "{}:{}: {}",
                    shown.display(),
                    index + 1,
                    line.trim()
                ));
            }
        }
    }
    // A floor, so a matcher that stops matching cannot pass with nothing read.
    assert!(
        scanned >= 30,
        "scanned only {scanned} action lines, expected at least 30"
    );
    assert!(
        offenders.is_empty(),
        "{} action line(s) not pinned by sha:\n{}\n\nexpected: uses: <owner>/<repo>[/<path>]@<40 hex sha> # vX.Y.Z\n\
         read the sha with: git ls-remote --tags <host>/<owner>/<repo> 'refs/tags/vX.Y.Z'\n\
         (the repository is the action's first two path segments: actions/cache/restore is actions/cache)",
        offenders.len(),
        offenders.join("\n")
    );
}

#[test]
fn the_pin_check_reads_the_key_not_a_substring() {
    assert_eq!(
        action_ref("      statuses: write # greensummit/push-gate"),
        None
    );
    assert_eq!(
        action_ref("      - uses: actions/checkout@v4"),
        Some("actions/checkout@v4")
    );
    assert!(!pinned("actions/checkout@v4"));
    assert!(!pinned(
        "@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0"
    ));
    assert!(!pinned(
        "actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0.1"
    ));
    assert!(!pinned(
        "actions/checkout@11d5960a326750d5838078e36cf38b85af677262"
    ));
    assert!(!pinned(
        "actions/checkout@11D5960A326750D5838078E36CF38B85AF677262 # v4.4.0"
    ));
    assert!(!pinned(
        "actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4"
    ));
    assert!(pinned(
        "actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0"
    ));
    assert!(pinned(
        "https://github.com/greenharness/greensummit/sign@9a54c1db68fc641e123f91fbb98a715bba5474ab # v2.0.0"
    ));
}

/// No template installs or selects a tool by a moving name. Go is read from
/// the repository's own `go.mod` (toolchain.one-pin-read-by-both) or, where an
/// image is the launcher, declared a float with its reason on the line before;
/// `govulncheck` is an exact version and Node a major.
#[test]
fn every_template_tool_is_pinned_or_read_from_the_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for forge in ["forgejo", "github"] {
        for entry in std::fs::read_dir(root.join("templates/ci").join(forge)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "yaml") {
                files.push(path);
            }
        }
    }
    files.sort();
    files.push(root.join("docs/ci.md"));

    let mut seen = 0;
    let mut offenders = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let body = line.trim();
            let declared = index > 0 && lines[index - 1].trim_start().starts_with("# float:");
            if body.starts_with("go-version-file: go.mod")
                || body.starts_with("image: golang:latest") && declared
                || body.contains("govulncheck@v")
                || body.starts_with("node-version: 2")
                || body.starts_with("image: node:2")
            {
                seen += 1;
            }
            let moving = body.contains("go install") && body.contains("@latest")
                || body.starts_with("go-version: stable")
                || body.starts_with("image: golang:latest") && !declared
                || body.starts_with("node-version: lts")
                || body.starts_with("node-version: latest")
                || body.starts_with("image: node:lts")
                || body.starts_with("image: node:latest")
                || body.starts_with("image: node:current");
            if moving {
                offenders.push(format!("{}:{}: {body}", path.display(), index + 1));
            }
        }
    }
    // A floor, so a matcher that stops matching cannot pass with nothing read.
    assert!(
        seen >= 10,
        "read only {seen} pinned tool lines, expected at least 10"
    );
    assert!(
        offenders.is_empty(),
        "tool(s) selected by a moving name:\n{}\n\npin an exact version (govulncheck@vX.Y.Z, node-version: <major>), \
         read go from go.mod, or put `# float: <reason>` on the line before",
        offenders.join("\n")
    );
}

// A push to main reuses the pull request's run (decisions ADR-0110).

/// The `run: |` script of the step `- id: <id>` in `text`, dedented.
fn step_script(text: &str, id: &str) -> String {
    let from = text
        .find(&format!("      - id: {id}\n"))
        .unwrap_or_else(|| panic!("no step {id}"));
    let body = &text[from..];
    let body = &body[body.find("        run: |\n").unwrap() + "        run: |\n".len()..];
    body.lines()
        .take_while(|l| l.is_empty() || l.starts_with("          "))
        .map(|l| l.strip_prefix("          ").unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The suite job of a GitHub template: from its key to the `sign` job's comment.
fn suite_job(text: &str, job: &str) -> String {
    let from = text.find(&format!("\n  {job}:\n")).unwrap();
    let rest = &text[from..];
    rest[..rest.find("\n  # main only").unwrap()].to_string()
}

fn github_suite_jobs() -> [(&'static str, String); 4] {
    ["rust", "go", "python", "js"].map(|lang| {
        let text = if lang == "js" {
            template("github")
        } else {
            lang_template("github", lang)
        };
        (lang, suite_job(&text.replace("\r\n", "\n"), lang))
    })
}

#[test]
fn every_github_template_reuses_in_maintenance_and_records_last() {
    for (lang, job) in github_suite_jobs() {
        let mode = if lang == "js" {
            "needs.mode.outputs.mode"
        } else {
            "steps.mode.outputs.mode"
        };
        for want in [
            "      actions: read\n      checks: read\n      pull-requests: read\n".to_string(),
            format!("if: ${{{{ github.event_name == 'push' && github.ref == 'refs/heads/main' && {mode} == 'maintenance' && vars.CI_PR_PROOF_REUSE != 'off' }}}}\n        timeout-minutes: 2\n        continue-on-error: true\n"),
            "          workflow: ${{ steps.gate.outputs.workflow }}\n          job: ${{ github.job }}\n          gates: ${{ steps.gate.outputs.line }}\n".to_string(),
        ] {
            assert!(job.contains(&want), "{lang}: missing {want:?}");
        }
        let record = format!(
            "      - if: ${{{{ github.event_name == 'pull_request' && {mode} == 'maintenance' }}}}\n        uses: greenharness/greensummit/reuse@7e00ef11a4cbc01c9c45738d7da7ea7f94f99984 # v2.1.0\n        continue-on-error: true\n        with:\n          mode: record\n          gates: ${{{{ steps.gate.outputs.line }}}}"
        );
        assert!(
            job.trim_end().ends_with(&record),
            "{lang}: record is not the job's last step"
        );
    }
}

/// A check step the reuse does not guard runs twice; one that the gate line
/// does not name is skipped on a record that never ran it.
#[test]
fn every_reused_check_is_skipped_and_named_in_the_gate_line() {
    for (lang, job) in github_suite_jobs() {
        let line = step_script(&format!("{job}\n"), "gate");
        let line = line.split("line=ci-main-").nth(1).unwrap();
        let line = line.split(" # $versions").next().unwrap();
        let (gate, commands) = line.split_once('=').unwrap();
        assert_eq!(gate, lang);
        let after = &job[job.find("      - id: reuse\n").unwrap()..];
        let lines: Vec<&str> = after.lines().collect();
        let mut checks = 0;
        for (i, step_line) in lines.iter().enumerate() {
            let Some(run) = step_line.strip_prefix("      - run: ") else {
                continue;
            };
            checks += 1;
            assert!(
                lines[i + 1].contains("steps.reuse.outputs.reused != 'true'"),
                "{lang}: {run} runs although reused"
            );
            let run = run.split(" # ").next().unwrap().trim_end();
            let run = match run {
                "out=$(gofmt -l .) && test -z \"$out\"" => "gofmt -l .",
                other => other,
            };
            assert!(commands.contains(run), "{lang}: {run} is not in {commands}");
        }
        assert_eq!(checks, commands.split(" && ").count(), "{lang}: {commands}");
    }
}

#[cfg(unix)]
#[test]
fn the_gate_step_names_the_tool_versions_and_the_renamed_workflow() {
    let script = step_script(&lang_template("github", "go"), "gate");
    let dir = scratch("gate-step");
    // `go` as a shell function: a stub file executed right after it is
    // written can be busy under a parallel test's fork.
    let line_for = |go: &str, run_id: &str| {
        let out = dir.join("out");
        std::fs::write(&out, "").unwrap();
        let status = std::process::Command::new("bash")
            .arg("-c")
            .arg(format!("go() {{ {go}; }}\n{script}"))
            .env("GITHUB_OUTPUT", &out)
            .env("GITHUB_REPOSITORY", "o/r")
            .env("GITHUB_RUN_ID", run_id)
            .env(
                "GITHUB_WORKFLOW_REF",
                "o/r/.github/workflows/renamed.yml@refs/heads/main",
            )
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::read_to_string(&out).unwrap()
    };
    let one = line_for("echo go version go1.25.1", "1");
    assert!(
        one.contains("workflow=.github/workflows/renamed.yml\n"),
        "{one}"
    );
    assert!(one.contains("# go version go1.25.1"), "{one}");
    assert_ne!(one, line_for("echo go version go1.25.2", "1"));
    // A version nobody could read matches no other run.
    assert_ne!(line_for("return 1", "1"), line_for("return 1", "2"));
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

/// A missing `gofmt` writes nothing to stdout, so `test -z "$(gofmt -l .)"`
/// passed on a runner without Go (f88).
#[cfg(unix)]
#[test]
fn the_go_format_step_fails_when_gofmt_cannot_run() {
    // Shell functions, not stub files: a file executed right after it is
    // written can be busy under a parallel test's fork.
    let stub = |body: &str| format!("gofmt() {{ [ \"$*\" = '-l .' ] || return 64; {body}; }}\n");
    // Not an empty PATH: that searches the current directory.
    let cases = [
        ("missing", "PATH=/nonexistent\n".to_string(), 127),
        ("cannot parse", stub("return 2"), 2),
        ("lists a file", stub("echo a.go"), 1),
        ("clean", stub("return 0"), 0),
    ];
    for forge in ["forgejo", "github"] {
        let text = lang_template(forge, "go");
        let runs: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("      - run: "))
            .filter_map(|l| l.trim_end().strip_suffix(" # pre-commit-gofmt"))
            .collect();
        assert_eq!(runs.len(), 1, "{forge}: {runs:?}");
        for (case, setup, want) in &cases {
            let status = std::process::Command::new("bash")
                .args(["--noprofile", "--norc", "-e", "-c"])
                .arg(format!("{setup}{}", runs[0]))
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(*want), "{forge}, gofmt {case}");
        }
    }
}
