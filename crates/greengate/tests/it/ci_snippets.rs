//! `greengate ci-snippets` and `pre-commit-ci-snippets`: the marked blocks of
//! a repository's CI workflows, compared with the copies the binary embeds.
//!
//! These tests drive the built binary over fixture repositories. The expected
//! bytes of a rewrite are assembled here line by line from the snippet table,
//! at the indentation and line ending the fixture's opening marker has.

use crate::common::{self, Repo};
use greengate_runtime::ci_snippets::SNIPPETS;

const OPEN: &str = "# >>> greengate ";
const OPEN_END: &str = " (keep every copy identical)";
const CLOSE: &str = "# <<< greengate ";
const WORKFLOW: &str = ".forgejo/workflows/ci.yaml";
const HEADER: &str = "name: ci\njobs:\n  mode:\n    steps:\n      - run: |\n";
const INDENT: &str = "          ";

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

/// `greengate ci-snippets <args>` in the fixture repository.
fn ci(r: &Repo, args: &[&str]) -> Run {
    let mut all = vec!["ci-snippets"];
    all.extend_from_slice(args);
    let run = r.run(&all);
    Run {
        code: run.code,
        stdout: run.stdout,
        stderr: run.stderr,
    }
}

fn snippet(name: &str) -> &'static str {
    SNIPPETS.iter().find(|s| s.name == name).unwrap().body
}

/// A block as a consumer holds it: markers and body at `INDENT`.
fn block(name: &str, body: &[&str], eol: &str) -> String {
    let mut text = format!("{INDENT}{OPEN}{name}{OPEN_END}{eol}");
    for line in body {
        text.push_str(INDENT);
        text.push_str(line);
        text.push_str(eol);
    }
    text.push_str(&format!("{INDENT}{CLOSE}{name}{eol}"));
    text
}

/// A workflow holding one block whose body is out of date (`echo stale`).
fn stale(name: &str) -> String {
    format!("{HEADER}{}", block(name, &["echo stale"], "\n"))
}

/// What a rewrite of the block `name` writes at `INDENT`, line ending `eol`.
fn current(name: &str, eol: &str) -> String {
    let mut text = String::new();
    for line in snippet(name).lines() {
        if !line.is_empty() {
            text.push_str(INDENT);
            text.push_str(line);
        }
        text.push_str(eol);
    }
    text
}

/// A block holding the current body of `name`.
fn current_block(name: &str) -> String {
    format!(
        "{INDENT}{OPEN}{name}{OPEN_END}\n{}{INDENT}{CLOSE}{name}\n",
        current(name, "\n")
    )
}

fn read(r: &Repo, rel: &str) -> Vec<u8> {
    std::fs::read(r.path(rel)).unwrap()
}

#[test]
fn check_exits_1_naming_the_file_the_line_and_the_block() {
    let r = Repo::new();
    r.write(WORKFLOW, &stale("main verified"));
    let run = ci(&r, &["--check"]);
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stderr.contains(&format!(
            "{WORKFLOW}:6: main verified differs from greengate {}: run greengate ci-snippets",
            env!("CARGO_PKG_VERSION")
        )),
        "{}",
        run.stderr
    );
    assert_eq!(run.stdout, "", "no summary while a block differs");
    assert_eq!(read(&r, WORKFLOW), stale("main verified").as_bytes());
}

#[test]
fn a_rewrite_then_check_exits_0() {
    let r = Repo::new();
    r.write(WORKFLOW, &stale("main verified"));
    let rewrite = ci(&r, &[]);
    assert_eq!(rewrite.code, 0, "{}", rewrite.stderr);
    assert_eq!(
        rewrite.stdout,
        format!(
            "{WORKFLOW}: rewrote main verified\n\
             ci-snippets: 1 block(s) in 1 file(s) match greengate {}\n",
            env!("CARGO_PKG_VERSION")
        )
    );
    let check = ci(&r, &["--check"]);
    assert_eq!(check.code, 0, "{}", check.stderr);
    assert_eq!(
        check.stdout,
        format!(
            "ci-snippets: 1 block(s) in 1 file(s) match greengate {}\n",
            env!("CARGO_PKG_VERSION")
        )
    );
    assert_eq!(check.stderr, "");
}

#[test]
fn a_rewrite_changes_only_the_body_bytes() {
    let r = Repo::new();
    r.write(WORKFLOW, &stale("main verified"));
    assert_eq!(ci(&r, &[]).code, 0);
    let expected = format!(
        "{HEADER}{INDENT}{OPEN}main verified{OPEN_END}\n{}{INDENT}{CLOSE}main verified\n",
        current("main verified", "\n")
    );
    assert_eq!(read(&r, WORKFLOW), expected.as_bytes());
}

#[test]
fn an_unpaired_marker_exits_3_and_no_file_changes() {
    let r = Repo::new();
    let differing = stale("main verified");
    let unpaired = format!("{HEADER}{INDENT}{OPEN}project mode{OPEN_END}\n{INDENT}echo x\n");
    r.write(".github/workflows/a.yaml", &differing);
    r.write(".forgejo/workflows/b.yaml", &unpaired);
    for args in [&[][..], &["--check"][..]] {
        let run = ci(&r, args);
        assert_eq!(run.code, 3, "exit 3 wins over 1: {}", run.stderr);
        assert!(
            run.stderr.contains(
                ".forgejo/workflows/b.yaml:6: unpaired marker project mode: add the \
                 matching marker or remove this line; no file was changed"
            ),
            "{}",
            run.stderr
        );
        assert_eq!(read(&r, ".github/workflows/a.yaml"), differing.as_bytes());
        assert_eq!(read(&r, ".forgejo/workflows/b.yaml"), unpaired.as_bytes());
    }
}

#[test]
fn a_closing_marker_alone_exits_3() {
    let r = Repo::new();
    r.write(WORKFLOW, &format!("{HEADER}{INDENT}{CLOSE}project mode\n"));
    let run = ci(&r, &["--check"]);
    assert_eq!(run.code, 3, "{}", run.stderr);
    assert!(run
        .stderr
        .contains(&format!("{WORKFLOW}:6: unpaired marker project mode")));
}

#[test]
fn an_unknown_name_is_warned_and_counted_with_exit_0() {
    let r = Repo::new();
    let typo = format!(
        "{HEADER}{}{}",
        block("verifed gate", &["echo x"], "\n"),
        block("projct mode", &["echo y"], "\n")
    );
    r.write(WORKFLOW, &typo);
    for args in [&["--check"][..], &[][..]] {
        let run = ci(&r, args);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            run.stderr.contains(&format!(
                "warning: {WORKFLOW}:6: unknown snippet verifed gate"
            )),
            "{}",
            run.stderr
        );
        assert!(
            run.stderr.contains(&format!(
                "warning: {WORKFLOW}:9: unknown snippet projct mode"
            )),
            "{}",
            run.stderr
        );
        let names = greengate_runtime::ci_snippets::known_names();
        assert_eq!(
            run.stderr.matches(&names).count(),
            1,
            "the known names follow the last warning once: {}",
            run.stderr
        );
        assert!(
            run.stderr.trim_end().ends_with("a typo is the usual cause"),
            "{}",
            run.stderr
        );
        assert_eq!(
            run.stdout,
            format!(
                "ci-snippets: 0 block(s) in 0 file(s) match greengate {}, 2 unknown, not compared\n",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert_eq!(read(&r, WORKFLOW), typo.as_bytes());
    }
}

#[test]
fn no_workflows_or_no_marker_says_no_marked_block() {
    let r = Repo::new();
    let none = ci(&r, &["--check"]);
    assert_eq!(
        (none.code, none.stdout.as_str()),
        (0, "ci-snippets: no marked block\n")
    );
    r.write(".github/workflows/plain.yml", "name: plain\n");
    let plain = ci(&r, &[]);
    assert_eq!(
        (plain.code, plain.stdout.as_str()),
        (0, "ci-snippets: no marked block\n")
    );
}

#[test]
fn a_file_that_is_not_utf8_is_skipped_and_counted() {
    let r = Repo::new();
    r.write(
        WORKFLOW,
        &format!("{HEADER}{}", current_block("main verified")),
    );
    r.write(".github/workflows/bin.yaml", "");
    std::fs::write(
        r.path(".github/workflows/bin.yaml"),
        [0x66u8, 0xff, 0xfe, 0x0a],
    )
    .unwrap();
    let run = ci(&r, &["--check"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(
        run.stderr
            .contains("warning: .github/workflows/bin.yaml: not UTF-8, not compared"),
        "{}",
        run.stderr
    );
    assert_eq!(
        run.stdout,
        format!(
            "ci-snippets: 1 block(s) in 1 file(s) match greengate {}, 1 skipped (not UTF-8)\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn crlf_files_match_and_are_rewritten_with_crlf() {
    let r = Repo::new();
    let crlf_header = HEADER.replace('\n', "\r\n");
    // A CRLF copy of the current body matches: the `\r` is trailing whitespace.
    let same = format!(
        "{crlf_header}{}",
        current_block("main verified").replace('\n', "\r\n")
    );
    r.write(WORKFLOW, &same);
    assert_eq!(ci(&r, &["--check"]).code, 0);
    assert_eq!(read(&r, WORKFLOW), same.as_bytes());

    let old = format!(
        "{crlf_header}{}",
        block("main verified", &["echo stale"], "\r\n")
    );
    r.write(WORKFLOW, &old);
    assert_eq!(ci(&r, &[]).code, 0);
    let expected = format!(
        "{crlf_header}{INDENT}{OPEN}main verified{OPEN_END}\r\n{}{INDENT}{CLOSE}main verified\r\n",
        current("main verified", "\r\n")
    );
    assert_eq!(read(&r, WORKFLOW), expected.as_bytes());
}

#[test]
fn whitespace_only_lines_are_replaced_and_a_missing_final_newline_is_kept() {
    let r = Repo::new();
    let name = "main verified";
    // Whitespace-only lines inside the stale body, and no final newline.
    let old = format!(
        "{HEADER}{INDENT}{OPEN}{name}{OPEN_END}\n{INDENT}echo a\n{INDENT}  \n\t\n{INDENT}echo b\n{INDENT}{CLOSE}{name}"
    );
    r.write(WORKFLOW, &old);
    assert_eq!(ci(&r, &[]).code, 0);
    let expected = format!(
        "{HEADER}{INDENT}{OPEN}{name}{OPEN_END}\n{}{INDENT}{CLOSE}{name}",
        current(name, "\n")
    );
    let got = read(&r, WORKFLOW);
    assert_eq!(got, expected.as_bytes());
    assert_eq!(ci(&r, &["--check"]).code, 0);
    assert_eq!(read(&r, WORKFLOW), expected.as_bytes());
}

#[test]
fn tab_indented_blocks_are_rewritten_at_the_opening_markers_tab() {
    let r = Repo::new();
    let old =
        format!("a:\n\t{OPEN}main verified{OPEN_END}\n\t\techo stale\n\t{CLOSE}main verified\n");
    r.write(WORKFLOW, &old);
    assert_eq!(ci(&r, &[]).code, 0);
    let text = String::from_utf8(read(&r, WORKFLOW)).unwrap();
    assert!(text.contains("\n\tgg_main_verified() {"), "{text}");
    assert!(!text.contains("echo stale"));
    assert_eq!(ci(&r, &["--check"]).code, 0);
}

#[test]
fn the_deferred_sentence_note_is_printed_when_a_literal_one_is_replaced() {
    let r = Repo::new();
    let old = format!(
        "{HEADER}{}",
        block(
            "pull-request mode",
            &["echo \"deferred to main: lint, test\""],
            "\n"
        )
    );
    r.write(WORKFLOW, &old);
    let run = ci(&r, &[]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stderr.contains("note: "), "{}", run.stderr);
    assert!(run.stderr.contains("DEFERRED_TO_MAIN"), "{}", run.stderr);
    let quiet = ci(&r, &[]);
    assert_eq!(quiet.stderr, "", "a second run has nothing to say");
}

#[test]
fn the_sign_evidence_block_names_the_workflows_forge_directory() {
    let r = Repo::new();
    r.write(".github/workflows/a.yaml", &stale("sign evidence"));
    r.write(WORKFLOW, &stale("sign evidence"));
    assert_eq!(ci(&r, &[]).code, 0);
    let github = String::from_utf8(read(&r, ".github/workflows/a.yaml")).unwrap();
    let forgejo = String::from_utf8(read(&r, WORKFLOW)).unwrap();
    assert!(github.contains(".github/allowed_signers"), "{github}");
    assert!(forgejo.contains(".forgejo/allowed_signers"), "{forgejo}");
}

/// The bash that runs a CI step. On Windows the bare name starts System32's
/// WSL launcher, so this is Git's own, found above `git --exec-path`.
fn bash() -> std::process::Command {
    if !cfg!(windows) {
        return std::process::Command::new("bash");
    }
    let out = std::process::Command::new("git")
        .arg("--exec-path")
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git --exec-path: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let exec = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let found = std::path::Path::new(&exec)
        .ancestors()
        .map(|dir| dir.join("bin/bash.exe"))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("no bin/bash.exe above git's exec path {exec:?}"));
    std::process::Command::new(found)
}

/// The `sign evidence` block, run in `repo` as its CI step runs it.
fn sign_evidence(repo: &Repo, status: &str, gate: Option<&str>) -> std::process::Output {
    let body = snippet("sign evidence").replace("{forge_dir}", ".github");
    let mut cmd = bash();
    Repo::strip_git_env_impl(&mut cmd);
    cmd.args(["-c", &format!("set -euo pipefail\nSTATUS={status}\n{body}")])
        .current_dir(&repo.dir)
        .env_remove("GATE");
    if let Some(gate) = gate {
        cmd.env("GATE", gate);
    }
    cmd.output().expect("run bash")
}

#[test]
fn the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset() {
    let out = sign_evidence(&Repo::new(), "pushed", None);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{stderr}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains("GATE"), "{stderr}");
    assert!(stderr.contains("ci-main-<family>"), "{stderr}");
    assert!(!stderr.contains("unbound variable"), "{stderr}");
}

#[test]
fn the_sign_evidence_block_reports_the_signature_when_gate_is_set() {
    let repo = Repo::new();
    repo.stage("README", "x\n");
    repo.commit("fixture");
    let tree = repo.git(&["rev-parse", "--short=7", "HEAD^{tree}"]).stdout;
    let tree = String::from_utf8_lossy(&tree);

    let out = sign_evidence(&repo, "pushed", Some("ci-main-rust"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!(
            "ci-main-rust signed by ci@main for tree {}: pushed\n",
            tree.trim()
        )
    );
    assert_eq!(stderr, "");

    let out = sign_evidence(&repo, "failed", Some("ci-main-rust"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("::error::ci-main-rust not signed"),
        "{stderr}"
    );
    assert!(stderr.contains("next: "), "{stderr}");
    assert_eq!(stdout, "", "the refusal goes to stderr");
}

#[test]
fn root_names_another_repository() {
    let r = Repo::new();
    r.write(WORKFLOW, &stale("main verified"));
    let mut cmd = common::amont_cmd();
    cmd.args(["ci-snippets", "--check", "--root"]).arg(&r.dir);
    let out = cmd.output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains(&format!("{WORKFLOW}:6:")));
    let mut cmd = common::amont_cmd();
    cmd.arg("ci-snippets")
        .arg(format!("--root={}", r.dir.display()));
    assert_eq!(cmd.output().unwrap().status.code(), Some(0));
}

#[test]
fn help_exits_0_and_names_the_flags_the_names_and_the_exit_codes() {
    let r = Repo::new();
    let names = greengate_runtime::ci_snippets::known_names();
    for flag in ["--help", "-h"] {
        let run = ci(&r, &[flag]);
        assert_eq!(run.code, 0);
        for needle in ["--check", "--root", names.as_str()] {
            assert!(run.stdout.contains(needle), "{needle}: {}", run.stdout);
        }
        for code in ["0 ", "1 ", "2 ", "3 "] {
            assert!(
                run.stdout.lines().any(|l| l.trim_start().starts_with(code)),
                "exit code {code}: {}",
                run.stdout
            );
        }
        assert_eq!(run.stderr, "");
    }
}

#[test]
fn a_usage_error_exits_2_with_the_usage_on_stderr() {
    let r = Repo::new();
    for args in [&["--bogus"][..], &["--root"][..], &["stray"][..]] {
        let run = ci(&r, args);
        assert_eq!(run.code, 2, "{args:?}: {}", run.stderr);
        assert_eq!(run.stdout, "");
        assert!(run.stderr.contains("usage"), "{args:?}: {}", run.stderr);
    }
}

#[cfg(unix)]
#[test]
fn a_write_failure_names_the_files_already_written_and_exits_3() {
    use std::os::unix::fs::PermissionsExt;
    let r = Repo::new();
    r.write(".github/workflows/a.yaml", &stale("main verified"));
    r.write(WORKFLOW, &stale("main verified"));
    let locked = r.path(".forgejo/workflows");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let probe = locked.join("probe");
    let can_write_anyway = std::fs::write(&probe, "x").is_ok();
    let run = ci(&r, &[]);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if can_write_anyway {
        return; // running as a user the permission bits do not bind
    }
    assert_eq!(run.code, 3, "{}", run.stderr);
    assert!(
        run.stderr
            .contains(&format!("{WORKFLOW}: could not be written")),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr
            .contains("already written: .github/workflows/a.yaml"),
        "{}",
        run.stderr
    );
    assert_eq!(read(&r, WORKFLOW), stale("main verified").as_bytes());
}

#[test]
fn the_check_is_listed_and_warns_without_blocking() {
    let r = Repo::new();
    let list = r.run(&["list"]);
    assert!(list.says("ci-snippets"), "{}", list.output());
    r.stage(WORKFLOW, &stale("main verified"));
    let run = r.run(&["run", "pre-commit-ci-snippets"]);
    assert!(run.passed(), "a warning must not block: {}", run.output());
    assert!(
        run.says(&format!(
            "{WORKFLOW}:6: main verified differs from greengate"
        )),
        "{}",
        run.output()
    );
    assert!(
        run.says("set greengate.fix true or run greengate ci-snippets"),
        "{}",
        run.output()
    );
    assert_eq!(read(&r, WORKFLOW), stale("main verified").as_bytes());
}

#[test]
fn a_severity_line_makes_a_drifted_copy_block() {
    let r = Repo::new();
    r.stage(WORKFLOW, &stale("main verified"));
    r.git(&[
        "config",
        "greengate.severity.pre-commit-ci-snippets",
        "block",
    ]);
    let run = r.run(&["run", "pre-commit-ci-snippets"]);
    assert!(!run.passed(), "block must refuse: {}", run.output());
    assert!(
        run.says(&format!(
            "{WORKFLOW}:6: main verified differs from greengate"
        )),
        "{}",
        run.output()
    );
    assert!(
        run.says("set greengate.fix true or run greengate ci-snippets"),
        "{}",
        run.output()
    );
    // As a commit calls it.
    let hook = r.hook("pre-commit-ci-snippets", &[]);
    assert!(!hook.passed(), "the hook must refuse: {}", hook.output());
    r.stage(WORKFLOW, &current_block("main verified"));
    let run = r.run(&["run", "pre-commit-ci-snippets"]);
    assert!(run.passed(), "a matching copy passes: {}", run.output());
}

#[test]
fn under_block_a_copy_left_alone_still_blocks() {
    let r = Repo::new();
    r.stage(WORKFLOW, &stale("main verified"));
    r.write(
        WORKFLOW,
        &format!("{}# the user's own edit\n", stale("main verified")),
    );
    r.git(&["config", "greengate.fix", "true"]);
    r.git(&[
        "config",
        "greengate.severity.pre-commit-ci-snippets",
        "block",
    ]);
    let run = r.hook("pre-commit-ci-snippets", &[]);
    assert!(!run.passed(), "{}", run.output());
    assert!(run.says("unstaged changes"), "{}", run.output());
}

#[test]
fn the_check_is_silent_without_a_marker() {
    let r = Repo::new();
    r.stage(".github/workflows/plain.yaml", "name: plain\n");
    let run = r.run(&["run", "pre-commit-ci-snippets"]);
    assert!(run.passed(), "{}", run.output());
    assert!(!run.says("ci-snippets"), "{}", run.output());
}

#[test]
fn an_unpaired_marker_warns_once_and_passes() {
    let r = Repo::new();
    r.stage(
        WORKFLOW,
        &format!("{HEADER}{INDENT}{OPEN}project mode{OPEN_END}\n"),
    );
    let run = r.run(&["run", "pre-commit-ci-snippets"]);
    assert!(run.passed(), "{}", run.output());
    assert_eq!(
        run.output().matches("unpaired marker project mode").count(),
        1,
        "{}",
        run.output()
    );
}

#[test]
fn with_fixing_on_the_file_is_rewritten_and_restaged() {
    let r = Repo::new();
    r.stage(WORKFLOW, &stale("main verified"));
    r.git(&["config", "greengate.fix", "true"]);
    let run = r.run(&["run", "pre-commit-ci-snippets"]);
    assert!(run.passed(), "{}", run.output());
    assert!(run.says("rewritten"), "{}", run.output());
    let worktree = read(&r, WORKFLOW);
    assert!(!String::from_utf8_lossy(&worktree).contains("echo stale"));
    let staged = r.git(&["show", &format!(":{WORKFLOW}")]);
    assert_eq!(staged.stdout, worktree, "the index holds the rewrite");
    assert_eq!(ci(&r, &["--check"]).code, 0);
}

#[test]
fn with_fixing_on_a_file_with_unstaged_changes_is_left_alone() {
    let r = Repo::new();
    r.stage(WORKFLOW, &stale("main verified"));
    let unstaged = format!("{}# the user's own edit\n", stale("main verified"));
    r.write(WORKFLOW, &unstaged);
    r.git(&["config", "greengate.fix", "true"]);
    // As the shim calls it: the dispatcher's index-fidelity hold, which parks
    // unstaged changes first, is not taken, so the check sees them itself.
    let run = r.hook("pre-commit-ci-snippets", &[]);
    assert!(run.passed(), "{}", run.output());
    assert!(run.says("unstaged changes"), "{}", run.output());
    assert_eq!(
        read(&r, WORKFLOW),
        unstaged.as_bytes(),
        "the file is untouched"
    );
    let staged = r.git(&["show", &format!(":{WORKFLOW}")]);
    assert_eq!(
        staged.stdout,
        stale("main verified").as_bytes(),
        "nothing was staged"
    );
}

#[test]
fn with_fixing_on_an_untracked_file_is_left_alone() {
    let r = Repo::new();
    r.write(WORKFLOW, &stale("main verified"));
    r.git(&["config", "greengate.fix", "true"]);
    let run = r.hook("pre-commit-ci-snippets", &[]);
    assert!(run.passed(), "{}", run.output());
    assert!(run.says("is not tracked by git"), "{}", run.output());
    assert_eq!(
        read(&r, WORKFLOW),
        stale("main verified").as_bytes(),
        "the file is untouched"
    );
    let staged = r.git(&["diff", "--cached", "--name-only"]);
    assert_eq!(staged.stdout, b"", "nothing was staged");
}

#[test]
fn outside_a_git_repository_exits_3() {
    let outside =
        std::env::temp_dir().join(format!("greengate-ci-snippets-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let mut cmd = common::amont_cmd();
    cmd.args(["ci-snippets", "--check"]).current_dir(&outside);
    let out = cmd.output().unwrap();
    std::fs::remove_dir_all(&outside).unwrap();
    assert_eq!(
        out.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_root_that_is_a_flag_or_not_a_directory_exits_2() {
    let r = Repo::new();
    let missing = r.path("no-such-directory");
    let missing = missing.to_str().unwrap();
    for args in [&["--root", "--check"][..], &["--root", missing][..]] {
        let run = ci(&r, args);
        assert_eq!(run.code, 2, "{args:?}: {}", run.stderr);
        assert_eq!(run.stdout, "");
    }
}

#[cfg(unix)]
#[test]
fn a_symlinked_workflow_is_rewritten_through_its_link() {
    let r = Repo::new();
    r.write("shared/ci.yaml", &stale("main verified"));
    std::fs::create_dir_all(r.path(".forgejo/workflows")).unwrap();
    std::os::unix::fs::symlink(r.path("shared/ci.yaml"), r.path(WORKFLOW)).unwrap();
    let run = ci(&r, &[]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(
        std::fs::symlink_metadata(r.path(WORKFLOW))
            .unwrap()
            .file_type()
            .is_symlink(),
        "the link is still a link"
    );
    assert_eq!(ci(&r, &["--check"]).code, 0);
    assert_ne!(
        read(&r, "shared/ci.yaml"),
        stale("main verified").as_bytes()
    );
}
