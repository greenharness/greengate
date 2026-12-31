//! The project-mode parts of the CI templates (decisions ADR-0094): the
//! shell snippet that reads `set mode`, the extractors and the labeller that
//! name and label a red main's failing tests, and the snippet with which an
//! `rnd` release finds main's evidence. Each is copied verbatim between
//! markers into the templates that carry it (and the mode snippet into the
//! `merge-when-green` skill), so these tests read them out of the templates
//! and run them.

use std::path::{Path, PathBuf};
use std::process::Command;

fn template(forge: &str) -> String {
    template_of(forge, "js")
}

/// The template of `lang` (`rust`, `go`, `python` or `js`) for `forge`.
fn template_of(forge: &str, lang: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/ci")
        .join(forge)
        .join(format!("{lang}.yaml"));
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

const LANGS: [&str; 4] = ["rust", "go", "python", "js"];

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
        "greengate main-tests labels",
        "greengate failing tests js",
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

/// The names each language's template marks, spelled out: the expected
/// result is the plan's list, not read back from the templates.
fn expected_names(lang: &str) -> std::collections::BTreeSet<String> {
    let mut names = vec![
        "project mode",
        "pull-request mode",
        "main-tests labels",
        "sign evidence",
    ];
    match lang {
        "js" => names.extend(["failing tests js", "release evidence", "verified gate"]),
        "rust" => names.extend(["failing tests rust", "main note", "main verified"]),
        "go" => names.extend(["failing tests go", "main note", "main verified"]),
        "python" => names.extend(["failing tests python", "main note", "main verified"]),
        other => panic!("no language {other}"),
    }
    names.into_iter().map(str::to_string).collect()
}

/// Every block of the same name is the same bytes in all eight templates:
/// the mode, the labeller and the extractors are copied, not adapted.
#[test]
fn every_copy_of_a_name_is_identical_across_templates() {
    for name in ["project mode", "pull-request mode", "main-tests labels"] {
        let wanted = between(&template("github"), &format!("greengate {name}"));
        for (forge, _) in FORGES {
            for lang in LANGS {
                assert_eq!(
                    between(&template_of(forge, lang), &format!("greengate {name}")),
                    wanted,
                    "{name} differs in {forge}/{lang}.yaml"
                );
            }
        }
    }
    for lang in LANGS {
        let name = format!("greengate failing tests {lang}");
        assert_eq!(
            between(&template_of("github", lang), &name),
            between(&template_of("forgejo", lang), &name),
            "{name} differs between the forges"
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
    assert_eq!(known.len(), 13);
    let deprecated = "red-main labels";
    assert!(known.contains(deprecated));
    let mut marked = std::collections::BTreeSet::new();
    for (forge, _) in FORGES {
        for lang in LANGS {
            let names = marker_names(&template_of(forge, lang));
            assert_eq!(names, expected_names(lang), "{forge}/{lang}.yaml");
            marked.extend(names);
        }
    }
    // `red-main labels` stays embedded so ticket-vision's copy still
    // matches, and no template marks it any more.
    assert!(!marked.contains(deprecated));
    let mut every_name = marked.clone();
    every_name.insert(deprecated.to_string());
    assert_eq!(every_name, known);
}

/// Each embedded snippet file is the block in both templates, with the forge's
/// directory in place of `{forge_dir}`.
#[test]
fn every_embedded_snippet_equals_the_block_in_both_templates() {
    for (forge, dir) in FORGES {
        for lang in LANGS {
            let text = template_of(forge, lang);
            for name in marker_names(&text) {
                let snippet = greengate_runtime::ci_snippets::SNIPPETS
                    .iter()
                    .find(|s| s.name == name)
                    .unwrap_or_else(|| panic!("{forge}/{lang}.yaml marks unknown {name}"));
                assert_eq!(
                    between(&text, &format!("greengate {name}")),
                    snippet.body.replace("{forge_dir}", dir),
                    "{name} differs between its snippet file and {forge}/{lang}.yaml"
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
        assert_eq!(clean.found.len(), 7);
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
    pr_mode_in(&template("github"), name, base_ref, base, head_conf, bin)
}

/// `pr_mode` over the mode blocks of `text`, a template.
fn pr_mode_in(
    text: &str,
    name: &str,
    base_ref: &str,
    base: Option<&str>,
    head_conf: &str,
    bin: Option<&Path>,
) -> (String, String, String) {
    let script = format!(
        "{}{}",
        between(text, "greengate project mode"),
        between(text, "greengate pull-request mode")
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

/// The embedded body of the snippet `name`.
fn embedded(name: &str) -> String {
    greengate_runtime::ci_snippets::SNIPPETS
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no snippet {name}"))
        .body
        .to_string()
}

/// The deprecated node labeller, which no template marks any more but
/// ticket-vision's copy still carries: three main runs, a failure with no
/// baseline, the same failure, then green; and a run whose test step never
/// wrote a report.
#[cfg(unix)]
#[test]
fn the_labels_follow_main_from_red_to_green() {
    if tool_absent("node") || tool_absent("bash") {
        return;
    }
    let script = embedded("red-main labels");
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
            let text = template_of(forge, lang).replace("\r\n", "\n");
            let gate = format!("ci-main-{lang}");
            for want in [
                "    if: needs.mode.outputs.full == 'true' && !startsWith(github.ref, 'refs/tags/')\n".to_string(),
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
    let snippet = between(&template_of("github", "rust"), "greengate main note");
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

    let verified = between(&template_of("forgejo", "go"), "greengate main verified");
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

/// The last line of origin's failing read: over 76 columns, ending in the
/// HTTP status.
#[cfg(unix)]
const READ_ERROR: &str = "fatal: unable to access 'https://git.example.invalid/a-long-owner-name/a-long-repository-name.git/': The requested URL returned error: 503";

/// Stubs beside the stub `curl`: a `git` that fails the reads of origin
/// `$FAIL_OP` (`all`: any of them) numbered `$FAIL_FROM` to `$FAIL_TO`, and a
/// `date` and a `sleep` on one fake clock, so no test waits and every poll's
/// sleep is logged.
#[cfg(unix)]
fn stub_reads(stub: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let bin = stub_curl(stub);
    let git = format!(
        r#"#!/usr/bin/env bash
op=$1
[ "$op" != notes ] || op=notes-$4
case $op in
  ls-remote | fetch | notes-list | notes-show)
    if [ "$FAIL_OP" = "$op" ] || [ "$FAIL_OP" = all ]; then
      n=$(($(cat "$STUB/reads" 2> /dev/null || echo 0) + 1))
      echo "$n" > "$STUB/reads"
      if [ "$n" -ge "$FAIL_FROM" ] && [ "$n" -le "$FAIL_TO" ]; then
        echo "remote: an earlier line" >&2
        echo "{READ_ERROR}" >&2
        exit 128
      fi
    fi
    ;;
esac
exec '{}' "$@"
"#,
        real_git()
    );
    let date = "#!/usr/bin/env bash\ncat \"$STUB/clock\" 2> /dev/null || echo 0\n";
    let sleep = r#"#!/usr/bin/env bash
echo "$1" >> "$STUB/sleeps"
echo $(($(cat "$STUB/clock" 2> /dev/null || echo 0) + $1)) > "$STUB/clock"
"#;
    for (name, body) in [("git", git.as_str()), ("date", date), ("sleep", sleep)] {
        let path = bin.join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// The indented lines under each line starting `head`, joined back together.
#[cfg(unix)]
fn wrapped_after(stderr: &str, head: &str) -> Vec<String> {
    let mut lines = stderr.lines().peekable();
    let mut found = Vec::new();
    while let Some(line) = lines.next() {
        if !line.starts_with(head) {
            continue;
        }
        let mut text = String::new();
        while let Some(more) = lines.next_if(|l| l.starts_with("  ")) {
            text.push_str(&more[2..]);
        }
        found.push(text);
    }
    found
}

/// A failed read of origin is polled again like a missing note: only a wait
/// whose last poll could not read origin ends in 3.
#[cfg(unix)]
#[test]
fn a_failed_read_of_origin_is_retried_until_the_wait_ends() {
    if tool_absent("bash") || tool_absent("git") || tool_absent("awk") {
        return;
    }
    let snippet = between(&template_of("github", "rust"), "greengate main note");
    let (unsigned, _) = evidence_origin();
    let (signed, _) = evidence_origin();
    note(&signed, "t-m", "ci-main-rust");
    let wait_for_note = |origin: &Path, op: &str, from: u32, to: u32| {
        let stub = scratch("read-stub");
        stub_reads(&stub);
        let call = format!(
            "export FAIL_OP={op} FAIL_FROM={from} FAIL_TO={to}\n\
             gg_main_note ci-main-rust \"$(git rev-parse 'HEAD^{{tree}}')\" 5 1"
        );
        let run = evidence_call(&snippet, origin, 'm', &stub, &call, Some(TOKEN));
        let sleeps = std::fs::read_to_string(stub.join("sleeps")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&stub); // best-effort cleanup
        (run, sleeps)
    };
    let retry = "evidence: could not read origin's notes (";
    let refusal = "evidence: could not read refs/notes/greensummit from origin:";

    for op in ["ls-remote", "fetch", "notes-list", "notes-show"] {
        let (run, sleeps) = wait_for_note(&signed, op, 1, 1);
        assert_eq!(run.code, 0, "{op}: {}", run.stderr);
        assert_eq!(sleeps, "1\n", "{op}");
        assert!(
            run.stderr
                .contains("evidence: could not read origin's notes (0/5 s), retrying:\n"),
            "{op}: {}",
            run.stderr
        );
        assert_eq!(wrapped_after(&run.stderr, retry), [READ_ERROR], "{op}");
    }

    // Every read fails: a retry line per poll, then the refusal alone.
    let (all, sleeps) = wait_for_note(&signed, "all", 1, 999);
    assert_eq!(all.code, 3, "{}", all.stderr);
    assert_eq!(sleeps, "1\n".repeat(5));
    assert_eq!(wrapped_after(&all.stderr, retry), [READ_ERROR; 5]);
    assert_eq!(wrapped_after(&all.stderr, refusal), [READ_ERROR]);
    assert!(!all.stderr.contains("waiting for"), "{}", all.stderr);
    assert!(
        all.stderr.contains("evidence: next: check the network"),
        "{}",
        all.stderr
    );
    assert!(
        all.stderr.lines().all(|l| l.len() <= 80),
        "a line wider than 80 columns: {}",
        all.stderr
    );

    // A blip followed by clean reads that find no note is a missing note.
    let (blip, sleeps) = wait_for_note(&unsigned, "ls-remote", 1, 1);
    assert_eq!(blip.code, 1, "{}", blip.stderr);
    assert_eq!(sleeps, "1\n".repeat(5));
    assert_eq!(wrapped_after(&blip.stderr, retry), [READ_ERROR]);
    assert!(!blip.stderr.contains(refusal), "{}", blip.stderr);

    // No note, then no read: the last poll decides.
    let (lost, sleeps) = wait_for_note(&unsigned, "ls-remote", 2, 999);
    assert_eq!(lost.code, 3, "{}", lost.stderr);
    assert_eq!(sleeps, "1\n".repeat(5));
    assert_eq!(wrapped_after(&lost.stderr, refusal), [READ_ERROR]);
    assert!(
        !lost.stderr.contains("no ci-main-rust note"),
        "{}",
        lost.stderr
    );

    for origin in [&unsigned, &signed] {
        let _ = std::fs::remove_dir_all(origin); // best-effort cleanup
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
        scanned >= 70,
        "scanned only {scanned} action lines, expected at least 70"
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

// ---- the language templates: jobs, steps, extractors, labeller ----

/// One job of a template: its key, its `needs`, its job-level `if:` and its
/// text.
struct Job {
    name: String,
    needs: Vec<String>,
    condition: Option<String>,
    body: String,
}

/// The jobs of `text`, read by their indentation: a job key at two spaces,
/// its `needs:` and `if:` at four.
fn jobs_of(text: &str) -> Vec<Job> {
    let text = text.replace("\r\n", "\n");
    let after = text.split_once("\njobs:\n").expect("no jobs: key").1;
    let mut jobs: Vec<Job> = Vec::new();
    for line in after.lines() {
        let key = line
            .strip_prefix("  ")
            .and_then(|rest| rest.strip_suffix(':'))
            .filter(|k| {
                !k.is_empty()
                    && k.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            });
        if let Some(key) = key {
            jobs.push(Job {
                name: key.to_string(),
                needs: Vec::new(),
                condition: None,
                body: String::new(),
            });
        }
        let Some(job) = jobs.last_mut() else { continue };
        job.body.push_str(line);
        job.body.push('\n');
        if let Some(needs) = line.strip_prefix("    needs: ") {
            job.needs = needs
                .trim_matches(['[', ']'])
                .split(',')
                .map(|n| n.trim().to_string())
                .collect();
        }
        if let Some(condition) = line.strip_prefix("    if: ") {
            job.condition = Some(condition.to_string());
        }
    }
    jobs
}

/// A value of the expression language of a job's `if:`.
#[derive(Clone, Debug, PartialEq)]
enum Value {
    Text(String),
    Flag(bool),
}

/// What the workflow context holds for one event.
struct Context {
    mode: &'static str,
    full: &'static str,
    event: &'static str,
    git_ref: &'static str,
}

/// The few operators the templates' job conditions use: `&&`, `||`, `!`,
/// `==`, `!=`, parentheses, string literals, `startsWith` and the context
/// names of `Context`. Anything else panics, so a condition this cannot
/// read fails the test instead of passing it.
struct Condition<'a> {
    tokens: Vec<String>,
    at: usize,
    context: &'a Context,
}

impl<'a> Condition<'a> {
    fn evaluate(text: &str, context: &'a Context) -> bool {
        let text = text.trim();
        let text = text
            .strip_prefix("${{")
            .and_then(|t| t.strip_suffix("}}"))
            .unwrap_or(text);
        let mut parser = Condition {
            tokens: Self::tokens(text),
            at: 0,
            context,
        };
        let value = parser.or();
        assert_eq!(parser.at, parser.tokens.len(), "unread tail in {text:?}");
        Self::truthy(&value)
    }

    fn tokens(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        let mut tokens = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let current = chars[i];
            let next = chars.get(i + 1).copied();
            if current.is_whitespace() {
                i += 1;
            } else if current == '\'' {
                let end = chars[i + 1..]
                    .iter()
                    .position(|&x| x == '\'')
                    .expect("unterminated string")
                    + i
                    + 1;
                tokens.push(chars[i..=end].iter().collect());
                i = end + 1;
            } else if (current == '&' || current == '|' || current == '=') && next == Some(current)
                || current == '!' && next == Some('=')
            {
                tokens.push(chars[i..i + 2].iter().collect());
                i += 2;
            } else if "()!,".contains(current) {
                tokens.push(current.to_string());
                i += 1;
            } else if current.is_alphanumeric() || current == '.' || current == '_' {
                let end = chars[i..]
                    .iter()
                    .position(|&x| !(x.is_alphanumeric() || x == '.' || x == '_'))
                    .map_or(chars.len(), |p| p + i);
                tokens.push(chars[i..end].iter().collect());
                i = end;
            } else {
                panic!("cannot read {current:?} in {text:?}");
            }
        }
        tokens
    }

    fn truthy(value: &Value) -> bool {
        match value {
            Value::Flag(flag) => *flag,
            Value::Text(text) => !text.is_empty(),
        }
    }

    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.at).map(String::as_str)
    }

    fn take(&mut self) -> String {
        let token = self
            .tokens
            .get(self.at)
            .expect("expression ends early")
            .clone();
        self.at += 1;
        token
    }

    fn or(&mut self) -> Value {
        let mut left = self.and();
        while self.peek() == Some("||") {
            self.at += 1;
            let right = self.and();
            left = Value::Flag(Self::truthy(&left) || Self::truthy(&right));
        }
        left
    }

    fn and(&mut self) -> Value {
        let mut left = self.not();
        while self.peek() == Some("&&") {
            self.at += 1;
            let right = self.not();
            left = Value::Flag(Self::truthy(&left) && Self::truthy(&right));
        }
        left
    }

    fn not(&mut self) -> Value {
        if self.peek() == Some("!") {
            self.at += 1;
            return Value::Flag(!Self::truthy(&self.not()));
        }
        let left = self.primary();
        match self.peek() {
            Some(op @ ("==" | "!=")) => {
                let equal = op == "==";
                self.at += 1;
                let right = self.primary();
                Value::Flag((left == right) == equal)
            }
            _ => left,
        }
    }

    fn primary(&mut self) -> Value {
        let token = self.take();
        if token == "(" {
            let value = self.or();
            assert_eq!(self.take(), ")");
            return value;
        }
        if let Some(literal) = token.strip_prefix('\'') {
            return Value::Text(literal.trim_end_matches('\'').to_string());
        }
        if self.peek() == Some("(") {
            self.at += 1;
            let mut args = Vec::new();
            while self.peek() != Some(")") {
                args.push(self.or());
                if self.peek() == Some(",") {
                    self.at += 1;
                }
            }
            self.at += 1;
            return match (token.as_str(), args.as_slice()) {
                ("startsWith", [Value::Text(whole), Value::Text(prefix)]) => {
                    Value::Flag(whole.starts_with(prefix.as_str()))
                }
                _ => panic!("unknown function {token}"),
            };
        }
        let context = self.context;
        Value::Text(
            match token.as_str() {
                "needs.mode.outputs.full" => context.full,
                "needs.mode.outputs.mode" => context.mode,
                "github.event_name" => context.event,
                "github.ref" => context.git_ref,
                other => panic!("unknown name {other}"),
            }
            .to_string(),
        )
    }
}

/// The six events the templates are judged on: what the `mode` job outputs
/// for each (`full` is false only for a pull request in `rnd`).
fn events() -> [(&'static str, Context); 6] {
    let pull = "refs/pull/1/merge";
    let main = "refs/heads/main";
    let tag = "refs/tags/v1.0.0";
    let context = |mode, full, event, git_ref| Context {
        mode,
        full,
        event,
        git_ref,
    };
    [
        (
            "rnd pull request",
            context("rnd", "false", "pull_request", pull),
        ),
        ("rnd main", context("rnd", "true", "push", main)),
        ("rnd tag", context("rnd", "true", "push", tag)),
        (
            "maintenance pull request",
            context("maintenance", "true", "pull_request", pull),
        ),
        (
            "maintenance main",
            context("maintenance", "true", "push", main),
        ),
        (
            "maintenance tag",
            context("maintenance", "true", "push", tag),
        ),
    ]
}

/// The jobs of `jobs` that run for `context`: every job it needs ran and
/// its `if:` holds (a job without one runs).
fn runs(jobs: &[Job], context: &Context) -> Vec<String> {
    let mut ran: Vec<String> = Vec::new();
    for job in jobs {
        let needed = job.needs.iter().all(|n| ran.contains(n));
        let wanted = job
            .condition
            .as_deref()
            .map_or(true, |c| Condition::evaluate(c, context));
        if needed && wanted {
            ran.push(job.name.clone());
        }
    }
    ran.sort();
    ran
}

/// Which jobs each template runs on each event, spelled out: an `rnd` pull
/// request runs only `mode`; a push to main runs the suite and signs it, and a
/// tag ships on that evidence without running the suite again.
#[test]
fn the_jobs_each_template_runs_per_event() {
    for (forge, _) in FORGES {
        for lang in LANGS {
            let jobs = jobs_of(&template_of(forge, lang));
            for (label, context) in events() {
                let mut want: Vec<&str> = match label {
                    "rnd pull request" => vec!["mode"],
                    "maintenance pull request" => vec!["audit", "mode", lang],
                    "rnd main" | "maintenance main" => vec!["audit", "mode", "sign", lang],
                    "rnd tag" | "maintenance tag" => vec!["audit", "evidence", "mode"],
                    other => panic!("no event {other}"),
                };
                want.sort_unstable();
                assert_eq!(
                    runs(&jobs, &context),
                    want,
                    "{forge}/{lang}.yaml on {label}"
                );
            }
        }
    }
}

#[test]
fn the_condition_reader_reads_what_it_is_given() {
    let context = Context {
        mode: "rnd",
        full: "true",
        event: "push",
        git_ref: "refs/tags/v1",
    };
    for (text, want) in [
        ("needs.mode.outputs.full == 'true'", true),
        ("needs.mode.outputs.full != 'true'", false),
        (
            "needs.mode.outputs.full == 'true' && !(needs.mode.outputs.mode == 'rnd' && startsWith(github.ref, 'refs/tags/'))",
            false,
        ),
        (
            "needs.mode.outputs.mode == 'maintenance' || github.event_name == 'push'",
            true,
        ),
    ] {
        assert_eq!(Condition::evaluate(text, &context), want, "{text}");
    }
}

/// The text of `text` from `from` up to, not including, `to`.
fn section<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let start = text.find(from).unwrap_or_else(|| panic!("no {from:?}"));
    let end = text[start..]
        .find(to)
        .unwrap_or_else(|| panic!("no {to:?} after {from:?}"));
    &text[start..start + end]
}

/// What each language's test job runs on `rnd` main, spelled out.
fn test_command(lang: &str) -> &'static str {
    match lang {
        "rust" => "        shell: bash\n        run: |\n          set -o pipefail\n          mkdir -p .ci && CARGO_TERM_COLOR=never cargo test --workspace --all-features --no-fail-fast 2>&1 | tee .ci/test.log\n",
        "go" => "        shell: bash\n        run: |\n          set -o pipefail\n          mkdir -p .ci && go test -json ./... | tee .ci/go-test.json\n",
        "python" => "        run: mkdir -p .ci && pytest --color=no --junitxml=.ci/junit.xml\n",
        other => panic!("no command for {other}"),
    }
}

#[test]
fn the_language_jobs_carry_the_mode_wiring() {
    for (forge, _) in FORGES {
        let js = template_of(forge, "js").replace("\r\n", "\n");
        let mode_of = |text: &str, next: &str| {
            let job = section(text, "  mode:\n", &format!("\n  {next}:\n"));
            job.lines()
                .map(|l| {
                    if l.trim_start().starts_with("DEFERRED_TO_MAIN:") {
                        "DEFERRED_TO_MAIN"
                    } else {
                        l
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let want_mode = mode_of(&js, "js");
        let baseline = section(&js, "      - id: baseline\n", "      - id: label\n");
        let save = section(
            &js,
            "      - if: ${{ always() && steps.label.outputs.save == 'true' }}\n",
            "      # Posted on every rnd main run",
        );
        let post = section(&js, "      - name: greensummit/main-tests\n", "\n\n");
        for lang in ["rust", "go", "python"] {
            let text = template_of(forge, lang).replace("\r\n", "\n");
            let at = format!("{forge}/{lang}.yaml");
            assert_eq!(mode_of(&text, lang), want_mode, "{at}: the mode job");
            assert!(text.contains(baseline), "{at}: the baseline restore");
            assert!(text.contains(save), "{at}: the baseline save");
            assert!(text.contains(post), "{at}: the main-tests post");
            let jobs = jobs_of(&text);
            let names: Vec<&str> = jobs.iter().map(|j| j.name.as_str()).collect();
            assert_eq!(names, ["mode", lang, "sign", "evidence", "audit"], "{at}");
            let full = "needs.mode.outputs.full == 'true'";
            let no_tag = format!("{full} && !startsWith(github.ref, 'refs/tags/')");
            for (job, condition) in [(&jobs[1], no_tag.as_str()), (&jobs[4], full)] {
                assert_eq!(job.needs, ["mode"], "{at}: {}", job.name);
                assert_eq!(
                    job.condition.as_deref(),
                    Some(condition),
                    "{at}: {}",
                    job.name
                );
            }
            // A red suite signs nothing: `sign` needs the test job.
            assert_eq!(jobs[2].needs, [lang], "{at}: sign");
            let test_job = &jobs[1].body;
            for want in [
                "    permissions:\n      contents: read\n      statuses: write",
                &format!(
                    "    concurrency:\n      group: {lang}-${{{{ github.ref }}}}\n      cancel-in-progress: false\n"
                ),
                "      - id: test\n        if: ${{ !cancelled() && needs.mode.outputs.mode == 'rnd' && github.ref == 'refs/heads/main' }}\n",
                test_command(lang),
                "!(needs.mode.outputs.mode == 'rnd' && github.ref == 'refs/heads/main') && !contains(fromJSON(steps.attest.outputs.gates), 'pre-push-",
            ] {
                assert!(test_job.contains(want), "{at}: test job lacks {want:?}");
            }
            let label = section(
                test_job,
                "      - id: label\n",
                "      - if: ${{ always() &&",
            );
            let extractor = label
                .find(&format!("# >>> greengate failing tests {lang} "))
                .unwrap_or_else(|| panic!("{at}: no extractor in the label step"));
            let labeller = label
                .find("# >>> greengate main-tests labels ")
                .unwrap_or_else(|| panic!("{at}: no labeller in the label step"));
            assert!(extractor < labeller, "{at}: the extractor runs first");
            assert!(
                label.contains("TEST_OUTCOME: ${{ steps.test.outcome }}"),
                "{at}"
            );
            assert!(!jobs[4].body.contains("permissions:"), "{at}: audit");
        }
        // The JS jobs keep what they had: `sign` after `js`, `evidence`
        // on an rnd tag, and the label step now reads the shared blocks.
        let jobs = jobs_of(&js);
        let get = |name: &str| jobs.iter().find(|j| j.name == name).unwrap();
        assert_eq!(get("sign").needs, ["mode", "js"]);
        assert_eq!(get("evidence").needs, ["mode"]);
        assert!(get("js").body.contains("failing tests js"));
        assert!(!js.contains("greengate red-main labels"));
    }
}

/// The mode step, run as a pull request over each template's blocks: `rnd`
/// base and head defer the rest to main; a `maintenance` base runs it all.
#[cfg(unix)]
#[test]
fn every_template_s_mode_step_defers_an_rnd_pull_request() {
    if tool_absent("bash") || tool_absent("git") {
        return;
    }
    for (forge, _) in FORGES {
        for lang in LANGS {
            let text = template_of(forge, lang);
            let (out, _, _) = pr_mode_in(
                &text,
                "all-rnd",
                "main",
                Some("set mode rnd\n"),
                "set mode rnd\n",
                None,
            );
            assert_eq!(out, "mode=rnd\nfull=false\n", "{forge}/{lang}.yaml");
            let (out, _, _) = pr_mode_in(
                &text,
                "all-maintenance",
                "main",
                Some("set mode maintenance\n"),
                "set mode rnd\n",
                None,
            );
            assert_eq!(out, "mode=maintenance\nfull=true\n", "{forge}/{lang}.yaml");
        }
    }
}

/// ticket-vision still carries the node labeller: the binary still knows it
/// and compares a copy as matching.
#[test]
fn a_copy_of_the_deprecated_labeller_still_matches() {
    use greengate_runtime::ci_snippets::{inspect, Status};
    let indented: String = embedded("red-main labels")
        .lines()
        .map(|l| format!("          {l}\n"))
        .collect();
    let text = format!(
        "          # >>> greengate red-main labels (keep every copy identical)\n{indented}          # <<< greengate red-main labels\n"
    );
    let got = inspect(&text, ".github").unwrap();
    assert_eq!(got.found.len(), 1);
    assert_eq!(got.found[0].status, Status::Matches);
    assert_eq!(got.rewritten, text);
}

/// `--help` names every snippet one per line and none of its lines wraps.
#[test]
fn no_help_line_exceeds_80_columns() {
    let help = greengate_runtime::ci_snippets::help();
    for line in help.lines() {
        assert!(
            line.chars().count() <= 80,
            "{} columns: {line}",
            line.chars().count()
        );
    }
    for snippet in &greengate_runtime::ci_snippets::SNIPPETS {
        assert!(
            help.lines().any(|l| l == format!("  {}", snippet.name)),
            "{} is not on a line of its own",
            snippet.name
        );
    }
}

/// Run `script` as a step does (`set -euo pipefail`), in `dir`, with `env`.
#[cfg(unix)]
fn step(script: &str, dir: &Path, env: &[(&str, &str)]) -> std::process::Output {
    // Found before `env` may replace `PATH`: the child is spawned from it.
    let bash = Command::new("sh")
        .args(["-c", "command -v bash"])
        .output()
        .unwrap();
    let mut cmd = Command::new(String::from_utf8_lossy(&bash.stdout).trim());
    cmd.arg("-c")
        .arg(format!("set -euo pipefail\n{script}"))
        .current_dir(dir)
        .env_remove("GITHUB_STEP_SUMMARY");
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd.output().unwrap()
}

#[cfg(unix)]
fn ids(dir: &Path, failing: &[&str]) {
    std::fs::create_dir_all(dir.join(".ci")).unwrap();
    let text: String = failing.iter().map(|id| format!("{id}\n")).collect();
    std::fs::write(dir.join(".ci/failing.txt"), text).unwrap();
}

/// What one labeller run left behind.
#[cfg(unix)]
struct Labelled {
    stdout: String,
    status: String,
    output: String,
}

#[cfg(unix)]
fn labelled(script: &str, dir: &Path, sha: &str, outcome: &str) -> Labelled {
    let output_file = dir.join("github-output.txt");
    let _ = std::fs::remove_file(&output_file); // best-effort: a run's own output only
    let out = step(
        script,
        dir,
        &[
            ("GITHUB_SHA", sha),
            ("TEST_OUTCOME", outcome),
            ("GITHUB_OUTPUT", output_file.to_str().unwrap()),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Labelled {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        status: std::fs::read_to_string(dir.join(".ci/status.json")).unwrap(),
        output: std::fs::read_to_string(&output_file).unwrap(),
    }
}

#[cfg(unix)]
fn baseline(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(".ci/baseline/failing.tsv")).unwrap_or_default()
}

#[cfg(unix)]
fn labeller() -> String {
    between(
        &template_of("github", "rust"),
        "greengate main-tests labels",
    )
}

/// Three main runs: red with no baseline, still failing and one new id,
/// then green; then a run with no report, which leaves the baseline alone.
#[cfg(unix)]
#[test]
fn the_shared_labeller_follows_main_from_red_to_green() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let script = labeller();
    let dir = scratch("shared-label");

    ids(&dir, &["adds up"]);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    assert_eq!(
        run.stdout,
        "greensummit/main-tests: failure: red main since aaaaaaa: adds up\nnew (no baseline): adds up\n"
    );
    assert_eq!(
        run.status,
        r#"{"state":"failure","context":"greensummit/main-tests","description":"red main since aaaaaaa: adds up"}"#
    );
    assert_eq!(
        baseline(&dir),
        "sha\taaaaaaa1111111\nred_since\taaaaaaa1111111\nadds up\taaaaaaa1111111\n"
    );
    assert_eq!(run.output, "save=true\n");

    ids(&dir, &["adds up", "subtracts"]);
    let run = labelled(&script, &dir, "bbbbbbb2222222", "failure");
    assert_eq!(
        run.stdout,
        "greensummit/main-tests: failure: red main since aaaaaaa: subtracts\nstill failing since aaaaaaa: adds up\nnew since aaaaaaa: subtracts\n"
    );
    assert_eq!(
        baseline(&dir),
        "sha\tbbbbbbb2222222\nred_since\taaaaaaa1111111\nadds up\taaaaaaa1111111\nsubtracts\tbbbbbbb2222222\n"
    );

    // Only still-failing ids: they are the ones the description shows.
    ids(&dir, &["adds up"]);
    let run = labelled(&script, &dir, "ccccccc3333333", "failure");
    assert!(
        run.status.contains("red main since aaaaaaa: adds up"),
        "{}",
        run.status
    );
    assert!(run
        .stdout
        .contains("still failing since aaaaaaa: adds up\n"));

    ids(&dir, &[]);
    let run = labelled(&script, &dir, "ddddddd4444444", "success");
    assert_eq!(
        run.status,
        r#"{"state":"success","context":"greensummit/main-tests","description":"main green"}"#
    );
    assert_eq!(baseline(&dir), "sha\tddddddd4444444\nred_since\t-\n");

    // After a green main, a new failure is new since that run and its
    // streak starts here.
    ids(&dir, &["again"]);
    let run = labelled(&script, &dir, "eeeeeee5555555", "failure");
    assert!(
        run.stdout.contains("new since ddddddd: again\n"),
        "{}",
        run.stdout
    );
    assert!(run.status.contains("red main since eeeeeee: again"));

    std::fs::remove_file(dir.join(".ci/failing.txt")).unwrap();
    let before = baseline(&dir);
    let run = labelled(&script, &dir, "fffffff6666666", "skipped");
    assert!(
        run.status
            .contains("no report (test step skipped); see the run summary"),
        "{}",
        run.status
    );
    assert_eq!(run.output, "save=false\n");
    assert_eq!(
        baseline(&dir),
        before,
        "no report must not replace the baseline"
    );
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

#[cfg(unix)]
#[test]
fn an_empty_list_after_a_failed_test_step_is_a_failure_that_saves_nothing() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let script = labeller();
    let dir = scratch("shared-label-empty");
    ids(&dir, &[]);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    assert_eq!(
        run.status,
        r#"{"state":"failure","context":"greensummit/main-tests","description":"no failing test id (test step failure); see the run summary"}"#
    );
    assert_eq!(run.output, "save=false\n");
    assert_eq!(baseline(&dir), "");
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

/// A cancelled test step leaves a truncated list: its red tests are named,
/// and the last whole run's baseline stays, so an unreached red test is not
/// `new` on the next run.
#[cfg(unix)]
#[test]
fn a_cancelled_run_names_its_red_tests_and_keeps_the_baseline() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let script = labeller();
    let dir = scratch("shared-label-cancelled");
    ids(&dir, &["one", "two"]);
    labelled(&script, &dir, "aaaaaaa1111111", "failure");
    let whole = baseline(&dir);
    ids(&dir, &["one"]);
    let run = labelled(&script, &dir, "bbbbbbb2222222", "cancelled");
    assert_eq!(description(&run.status), "red main since aaaaaaa: one");
    assert_eq!(run.output, "save=false\n");
    assert_eq!(baseline(&dir), whole);
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

#[cfg(unix)]
fn description(status: &str) -> String {
    let status_json: serde_json::Value =
        serde_json::from_str(status).unwrap_or_else(|e| panic!("{e}: {status}"));
    status_json["description"].as_str().unwrap().to_string()
}

#[cfg(unix)]
#[test]
fn the_description_stays_within_140_bytes_and_is_valid_json() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let script = labeller();
    let dir = scratch("shared-label-bytes");

    // Forty failures: some names, then how many more.
    let many: Vec<String> = (0..40).map(|i| format!("case {i}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    ids(&dir, &many);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    let text = description(&run.status);
    assert!(
        text.len() <= 140 && text.starts_with("red main since aaaaaaa: case 0 case 1"),
        "{text}"
    );
    let hidden: usize = text
        .rsplit_once(" +")
        .and_then(|(_, tail)| tail.strip_suffix(" more"))
        .unwrap_or_else(|| panic!("no ' +N more' in {text}"))
        .parse()
        .unwrap();
    assert_eq!(text.matches("case ").count() + hidden, 40, "{text}");

    // A double quote and a backslash in an id stay valid JSON.
    let _ = std::fs::remove_dir_all(dir.join(".ci/baseline")); // a fresh baseline
    ids(&dir, &[r#"say "hi" \ bye"#]);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    assert_eq!(
        description(&run.status),
        r#"red main since aaaaaaa: say "hi" \ bye"#
    );

    // Bytes, not characters: 59 two-byte characters are 118 bytes, which
    // do not fit after the 24-byte prefix; 58 fill the 140 exactly.
    let _ = std::fs::remove_dir_all(dir.join(".ci/baseline")); // a fresh baseline
    ids(&dir, &["é".repeat(59).as_str()]);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    assert_eq!(description(&run.status), "red main since aaaaaaa: +1 more");
    let _ = std::fs::remove_dir_all(dir.join(".ci/baseline")); // a fresh baseline
    let fits = "é".repeat(58);
    ids(&dir, &[fits.as_str()]);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    let text = description(&run.status);
    assert_eq!(text, format!("red main since aaaaaaa: {fits}"));
    assert_eq!(text.len(), 140);
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

#[cfg(unix)]
#[test]
fn an_old_failures_json_is_no_baseline_and_is_removed_on_save() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let script = labeller();
    let dir = scratch("shared-label-old");
    std::fs::create_dir_all(dir.join(".ci/baseline")).unwrap();
    let old = dir.join(".ci/baseline/failures.json");
    std::fs::write(
        &old,
        r#"{"sha":"oldoldold","red_since":null,"failing":{"x":"oldoldold"}}"#,
    )
    .unwrap();
    ids(&dir, &["x"]);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    assert!(
        run.stdout.contains("new (no baseline): x\n"),
        "{}",
        run.stdout
    );
    assert!(!old.exists(), "the save removes failures.json");
    assert_eq!(
        baseline(&dir),
        "sha\taaaaaaa1111111\nred_since\taaaaaaa1111111\nx\taaaaaaa1111111\n"
    );
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

#[cfg(unix)]
#[test]
fn the_labeller_cleans_ids_and_leaves_no_temporary_file() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let script = labeller();
    let dir = scratch("shared-label-clean");
    std::fs::create_dir_all(dir.join(".ci")).unwrap();
    std::fs::write(
        dir.join(".ci/failing.txt"),
        "  a\tb\r\n\n\x01\ntwice\ntwice\n a\x07b \n",
    )
    .unwrap();
    let summary = dir.join("summary.md");
    let output_file = dir.join("github-output.txt");
    let out = step(
        &script,
        &dir,
        &[
            ("GITHUB_SHA", "aaaaaaa1111111"),
            ("TEST_OUTCOME", "failure"),
            ("GITHUB_OUTPUT", output_file.to_str().unwrap()),
            ("GITHUB_STEP_SUMMARY", summary.to_str().unwrap()),
        ],
    );
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        stdout,
        "greensummit/main-tests: failure: red main since aaaaaaa: a b twice\nnew (no baseline): a b\nnew (no baseline): twice\n",
        "an id is trimmed, its control characters become a space, empty lines and repeats are dropped"
    );
    assert_eq!(std::fs::read_to_string(&summary).unwrap(), stdout);
    for directory in [".ci", ".ci/baseline"] {
        let mut left: Vec<String> = std::fs::read_dir(dir.join(directory))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with('.'))
            .collect();
        left.sort();
        assert!(left.is_empty(), "{directory} keeps {left:?}");
    }
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

/// Run the extractor of `lang`'s template over `input` (a file name under
/// `.ci`) holding `content`, after a stale `failing.txt`. Returns the exit
/// code, stderr and the `failing.txt` it left, if any.
#[cfg(unix)]
fn extracted(lang: &str, input: &str, content: Option<&str>) -> (i32, String, Option<String>) {
    let script = between(
        &template_of("github", lang),
        &format!("greengate failing tests {lang}"),
    );
    let dir = scratch(&format!("extract-{lang}"));
    std::fs::create_dir_all(dir.join(".ci")).unwrap();
    std::fs::write(dir.join(".ci/failing.txt"), "stale\n").unwrap();
    if let Some(content) = content {
        std::fs::write(dir.join(".ci").join(input), content).unwrap();
    }
    let out = step(&script, &dir, &[]);
    let failing = std::fs::read_to_string(dir.join(".ci/failing.txt")).ok();
    let mut left: Vec<String> = std::fs::read_dir(dir.join(".ci"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".failing"))
        .collect();
    left.sort();
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
    assert!(left.is_empty(), "temporary files left: {left:?}");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        failing,
    )
}

#[cfg(unix)]
const CARGO_LOG: &str = "   Compiling demo v0.1.0 (/w/demo)\r\n    Finished `test` profile [unoptimized + debuginfo] target(s) in 1.20s\r\n     Running unittests src/lib.rs (target/debug/deps/demo-0a1b2c3d4e5f6071)\r\n\r\nrunning 2 tests\r\ntest tests::passes ... ok\r\ntest tests::fails ... FAILED\r\n\r\nfailures:\r\n\r\n---- tests::fails stdout ----\r\nthread 'tests::fails' panicked at src/lib.rs:9:9:\r\n  test not_a_result ... FAILED\r\n\r\nfailures:\r\n    tests::fails\r\n\r\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\r\n\r\n     Running tests\\it\\main.rs (target\\debug\\deps\\it-1122334455667788.exe)\r\n\r\nrunning 1 test\r\ntest api::rejects ... FAILED\r\n\r\ntest result: FAILED. 0 passed; 1 failed\r\n   Doc-tests demo\r\n\r\nrunning 1 test\r\ntest src/lib.rs - add (line 3) ... FAILED\r\n\r\ntest result: FAILED. 0 passed; 1 failed\r\n";

#[cfg(unix)]
#[test]
fn the_rust_extractor_names_unit_integration_and_doc_test_failures() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let (code, stderr, failing) = extracted("rust", "test.log", Some(CARGO_LOG));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        failing.as_deref(),
        Some("demo::tests::fails\nit::api::rejects\ndemo (doc)::src/lib.rs - add (line 3)\n")
    );
    // A compile error has no FAILED line: the report exists and is empty.
    let (code, stderr, failing) = extracted(
        "rust",
        "test.log",
        Some("error[E0425]: cannot find value `x` in this scope\nerror: could not compile `demo` (lib test) due to 1 previous error\n"),
    );
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(failing.as_deref(), Some(""));
    // No log, no report, and the stale one is gone.
    let (code, _, failing) = extracted("rust", "test.log", None);
    assert_eq!((code, failing), (0, None));
}

#[cfg(unix)]
const GO_JSON: &str = r#"{"Time":"2026-12-16T10:00:00Z","Action":"start","Package":"ex.com/a"}
{"Time":"2026-12-16T10:00:00Z","Action":"run","Package":"ex.com/a","Test":"TestParent"}
{"Time":"2026-12-16T10:00:00Z","Action":"output","Package":"ex.com/a","Test":"TestParent","Output":"{\"Action\":\"fail\",\"Package\":\"fake\",\"Test\":\"Fake\"}\n"}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/a","Test":"TestParent/child","Elapsed":0}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/a","Test":"TestParent","Elapsed":0}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/a","Elapsed":0.01}
{"Time":"2026-12-16T10:00:00Z","Action":"pass","Package":"ex.com/b","Test":"TestOk","Elapsed":0}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/b","Test":"TestPassParent/sub","Elapsed":0}
{"Time":"2026-12-16T10:00:00Z","Action":"pass","Package":"ex.com/b","Test":"TestPassParent","Elapsed":0}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/b","Elapsed":0}
{"ImportPath":"ex.com/c [ex.com/c.test]","Action":"build-output","Output":"c.go:3:1: syntax error\n"}
{"ImportPath":"ex.com/c [ex.com/c.test]","Action":"build-fail"}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/c","Elapsed":0,"FailedBuild":"ex.com/c [ex.com/c.test]"}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/d","Test":"TestQuote/say \"hi\" <","Elapsed":0}
{"Time":"2026-12-16T10:00:00Z","Action":"fail","Package":"ex.com/d","Elapsed":0}
"#;

#[cfg(unix)]
#[test]
fn the_go_extractor_names_tests_subtests_and_build_failures() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let (code, stderr, failing) = extracted("go", "go-test.json", Some(GO_JSON));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        failing.as_deref(),
        Some("ex.com/a.TestParent/child\nex.com/b.TestPassParent/sub\nex.com/d.TestQuote/say \"hi\" <\nex.com/c\n")
    );
    let (code, _, failing) = extracted("go", "go-test.json", None);
    assert_eq!((code, failing), (0, None));
}

#[cfg(unix)]
const JUNIT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<testsuites><testsuite name="pytest" tests="5">
<testcase classname="tests.test_a" name="test_ok" time="0.01"/>
<testcase classname="tests.test_a" name="test_bad" time="0.01"><failure message="assert 1 == 2">trace</failure></testcase>
<testcase classname="tests.test_a" name="test_err" time="0.01"><error message="boom">trace</error></testcase>
<testcase classname="" name="tests/test_broken.py" time="0"><error message="collection failure">trace</error></testcase>
<testcase classname="tests.test_a" name="test_skip"><skipped message="why"/></testcase>
</testsuite></testsuites>
"#;

#[cfg(unix)]
#[test]
fn the_python_extractor_names_failures_errors_and_collection_errors() {
    if tool_absent("bash") || tool_absent("python3") {
        return;
    }
    let (code, stderr, failing) = extracted("python", "junit.xml", Some(JUNIT));
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        failing.as_deref(),
        Some("tests.test_a::test_bad\ntests.test_a::test_err\ntests/test_broken.py\n")
    );
    let (code, stderr, failing) = extracted("python", "junit.xml", Some("<testsuites><testcase"));
    assert_ne!(code, 0);
    assert!(
        stderr.contains("failing tests python: cannot read .ci/junit.xml"),
        "{stderr}"
    );
    assert_eq!(failing, None, "a parse failure leaves no report");
    let (code, _, failing) = extracted("python", "junit.xml", None);
    assert_eq!((code, failing), (0, None));
}

#[cfg(unix)]
#[test]
fn the_python_extractor_without_python3_says_so() {
    use std::os::unix::fs::symlink;
    if tool_absent("bash") {
        return;
    }
    let script = between(
        &template_of("github", "python"),
        "greengate failing tests python",
    );
    let dir = scratch("extract-no-python");
    std::fs::create_dir_all(dir.join(".ci")).unwrap();
    std::fs::write(dir.join(".ci/junit.xml"), JUNIT).unwrap();
    // A PATH with `rm` and nothing else, so `python3` is not found.
    let bin = scratch("extract-no-python-bin");
    let rm = Command::new("sh")
        .args(["-c", "command -v rm"])
        .output()
        .unwrap();
    symlink(String::from_utf8_lossy(&rm.stdout).trim(), bin.join("rm")).unwrap();
    let out = step(&script, &dir, &[("PATH", bin.to_str().unwrap())]);
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
    let _ = std::fs::remove_dir_all(&bin); // best-effort cleanup
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("python3 not found: needed to read .ci/junit.xml"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(unix)]
#[test]
fn the_js_extractor_makes_one_id_of_a_name_with_line_breaks() {
    if tool_absent("bash") || tool_absent("node") {
        return;
    }
    let dir = scratch("extract-js");
    let real = dir.canonicalize().unwrap();
    let report = format!(
        r#"{{"testResults":[{{"name":"{root}/app/a.test.ts","status":"failed","assertionResults":[{{"fullName":"adds\nup\r\tnow","status":"failed"}},{{"fullName":"fine","status":"passed"}}]}},{{"name":"{root}/app/b.test.ts","status":"failed","assertionResults":[]}},{{"name":"{root}/app/c.test.ts","status":"passed","assertionResults":[]}}]}}"#,
        root = real.display()
    );
    let script = between(&template_of("github", "js"), "greengate failing tests js");
    std::fs::create_dir_all(dir.join(".ci")).unwrap();
    std::fs::write(dir.join(".ci/test-report.json"), report).unwrap();
    let out = step(&script, &dir, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(".ci/failing.txt")).unwrap(),
        "app/a.test.ts > adds up now\napp/b.test.ts\n"
    );
    std::fs::write(dir.join(".ci/test-report.json"), "{not json").unwrap();
    let out = step(&script, &dir, &[]);
    assert_ne!(out.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("failing tests js: cannot read .ci/test-report.json"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!dir.join(".ci/failing.txt").exists());
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
}

/// The extractor and the labeller as the label step runs them, one script:
/// with no test log the step says so instead of ending early.
#[cfg(unix)]
#[test]
fn a_step_with_no_test_output_labels_it_instead_of_ending() {
    if tool_absent("bash") || tool_absent("awk") {
        return;
    }
    let text = template_of("github", "rust");
    let script = format!(
        "{}{}",
        between(&text, "greengate failing tests rust"),
        between(&text, "greengate main-tests labels")
    );
    let dir = scratch("extract-and-label");
    ids(&dir, &["stale"]);
    let run = labelled(&script, &dir, "aaaaaaa1111111", "failure");
    assert!(
        run.status
            .contains("no report (test step failure); see the run summary"),
        "{}",
        run.status
    );
    assert_eq!(run.output, "save=false\n");
    std::fs::write(dir.join(".ci/test.log"), CARGO_LOG).unwrap();
    let run = labelled(&script, &dir, "bbbbbbb2222222", "failure");
    assert!(
        run.stdout
            .contains("new (no baseline): demo::tests::fails\n"),
        "{}",
        run.stdout
    );
    let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup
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
        let text = template_of("github", lang);
        (lang, suite_job(&text.replace("\r\n", "\n"), lang))
    })
}

#[test]
fn every_github_template_reuses_in_maintenance_and_records_last() {
    for (lang, job) in github_suite_jobs() {
        let mode = "needs.mode.outputs.mode";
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
    let script = step_script(&template_of("github", "go"), "gate");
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
        let text = template_of(forge, "go");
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
