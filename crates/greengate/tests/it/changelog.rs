//! `amont changelog`: fragments per PR, collected at release.

use crate::common::Repo;

const BASE: &str = "# Changelog\n\n## Unreleased\n\n## v1.0.0\n\nold\n";

fn repo() -> Repo {
    let r = Repo::new();
    r.write("CHANGELOG.md", BASE);
    r.write("README.md", "x\n");
    r.git(&["add", "-A"]);
    r.commit("init");
    r
}

/// A branch that adds one fragment, merged into main with a merge commit.
fn merge_fragment(r: &Repo, branch: &str, file: &str, text: &str) {
    r.git(&["checkout", "-q", "-b", branch, "main"]);
    r.write(&format!("changes/{file}"), text);
    r.git(&["add", "-A"]);
    r.commit(&format!("note {file}"));
    r.git(&["checkout", "-q", "main"]);
    r.git(&[
        "merge",
        "-q",
        "--no-ff",
        "-m",
        &format!("merge {branch}"),
        branch,
    ]);
}

#[test]
fn two_siblings_merge_in_either_order_and_collect_in_merge_order() {
    for flip in [false, true] {
        let r = repo();
        // Both branches start from the same main: no rebase between them.
        r.git(&["checkout", "-q", "-b", "a", "main"]);
        r.write("changes/zeta.md", "Zeta note.\n");
        r.git(&["add", "-A"]);
        r.commit("a");
        r.git(&["checkout", "-q", "-b", "b", "main"]);
        r.write("changes/alpha.md", "Alpha note.\n");
        r.git(&["add", "-A"]);
        r.commit("b");
        r.git(&["checkout", "-q", "main"]);
        let order = if flip { ["b", "a"] } else { ["a", "b"] };
        for br in order {
            let m = r.git(&["merge", "-q", "--no-ff", "-m", br, br]);
            assert!(m.status.success(), "merge {br}");
        }
        let run = r.run(&["changelog", "collect", "1.1.0"]);
        assert_eq!(run.code, 0, "{}", run.output());
        let text = std::fs::read_to_string(r.path("CHANGELOG.md")).unwrap();
        let (z, a) = (
            text.find("Zeta note.").unwrap(),
            text.find("Alpha note.").unwrap(),
        );
        assert_eq!(z < a, !flip, "merge order, flip={flip}\n{text}");
        assert!(text.contains("## Unreleased\n\n## v1.1.0\n\n"), "{text}");
        // changes/ stays, so a gate input naming it still resolves.
        assert_eq!(std::fs::read(r.path("changes/.gitkeep")).unwrap(), b"");
        assert!(run
            .stdout
            .contains("kept changes/ (wrote changes/.gitkeep)"));
        assert!(run
            .stderr
            .contains("next: git add -A -- CHANGELOG.md changes"));
        // The deletions and the keep file stage with the advertised command.
        let add = r.git(&["add", "-A", "--", "CHANGELOG.md", "changes"]);
        assert!(add.status.success());
        let tracked = r.git(&["ls-files", "changes"]);
        assert_eq!(
            String::from_utf8_lossy(&tracked.stdout),
            "changes/.gitkeep\n"
        );
        // The release workflow's own heading test.
        assert!(text.lines().any(|l| l.trim_end() == "## v1.1.0"));
    }
}

#[test]
fn collect_refuses_without_writing() {
    let r = repo();
    let none = r.run(&["changelog", "collect", "1.1.0"]);
    assert_eq!(none.code, 1);
    assert!(none.says("no fragment") && none.says("changelog new"));

    r.write("changes/p.md", "<!-- placeholder -->\n");
    let empty = r.run(&["changelog", "collect", "1.1.0"]);
    assert_eq!(empty.code, 1);
    assert!(empty.says("changes/p.md"));
    assert_eq!(
        std::fs::read_to_string(r.path("CHANGELOG.md")).unwrap(),
        BASE
    );

    r.write("changes/p.md", "Real.\n");
    let dup = r.run(&["changelog", "collect", "1.0.0"]);
    assert_eq!(dup.code, 1);
    assert!(dup.says("already has"));
    assert!(r.path("changes/p.md").exists());
}

#[test]
fn collect_usage_errors_are_exit_2() {
    let r = repo();
    r.write("changes/p.md", "Real.\n");
    for args in [
        vec!["changelog"],
        vec!["changelog", "bogus"],
        vec!["changelog", "collect"],
        vec!["changelog", "collect", "1.2"],
        vec!["changelog", "collect", "1.2.3\n# x"],
        vec!["changelog", "new", "a/b"],
        vec!["changelog", "new", "README"],
        vec!["changelog", "check", "--base"],
    ] {
        let run = r.run(&args);
        assert_eq!(run.code, 2, "{args:?}: {}", run.output());
    }
    assert!(r.path("changes/p.md").exists());
}

#[test]
fn dry_run_writes_nothing() {
    let r = repo();
    r.write("changes/p.md", "Real.\n");
    let run = r.run(&["changelog", "collect", "v1.1.0", "--dry-run"]);
    assert_eq!(run.code, 0, "{}", run.output());
    assert!(run.stdout.contains("dry run: nothing written"));
    assert_eq!(
        std::fs::read_to_string(r.path("CHANGELOG.md")).unwrap(),
        BASE
    );
    assert!(r.path("changes/p.md").exists());
    assert!(run.stdout.contains("dry run: would write changes/.gitkeep"));
    assert!(!r.path("changes/.gitkeep").exists());
}

#[test]
fn an_existing_keep_file_stays_and_is_not_announced() {
    let r = repo();
    r.write("changes/.gitkeep", "");
    r.write("changes/p.md", "Real.\n");
    let dry = r.run(&["changelog", "collect", "1.1.0", "--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.output());
    assert!(!dry.stdout.contains("would write"), "{}", dry.output());
    let run = r.run(&["changelog", "collect", "1.1.0"]);
    assert_eq!(run.code, 0, "{}", run.output());
    assert_eq!(std::fs::read(r.path("changes/.gitkeep")).unwrap(), b"");
    assert!(!r.path("changes/p.md").exists());
    assert!(!run.stdout.contains("kept changes/"), "{}", run.output());
}

#[test]
fn a_readme_in_changes_gets_no_keep_file() {
    let r = repo();
    r.write("changes/README.md", "How to write a fragment.\n");
    r.write("changes/p.md", "Real.\n");
    let run = r.run(&["changelog", "collect", "1.1.0"]);
    assert_eq!(run.code, 0, "{}", run.output());
    assert!(r.path("changes/README.md").exists());
    assert!(!r.path("changes/.gitkeep").exists());
    assert!(!run.stdout.contains("kept changes/"), "{}", run.output());
}

#[test]
fn new_writes_a_placeholder_once() {
    let r = repo();
    r.git(&["checkout", "-q", "-b", "feat/my-thing"]);
    let a = r.run(&["changelog", "new"]);
    assert_eq!(a.code, 0, "{}", a.output());
    assert_eq!(a.stdout.trim(), "changes/feat-my-thing.md");
    let again = r.run(&["changelog", "new"]);
    assert_eq!(again.code, 1);
    // An untouched placeholder is refused by collect, never published.
    let c = r.run(&["changelog", "collect", "1.1.0"]);
    assert_eq!(c.code, 1);
    // main has no slug of its own.
    r.git(&["checkout", "-q", "main"]);
    assert_eq!(r.run(&["changelog", "new"]).code, 2);
    assert_eq!(r.run(&["changelog", "new", "named"]).code, 0);
}

#[test]
fn check_refuses_a_direct_edit_under_unreleased() {
    let r = repo();
    r.git(&["checkout", "-q", "-b", "work"]);
    let clean = r.run(&["changelog", "check", "--base", "main"]);
    assert_eq!(clean.code, 0, "{}", clean.output());
    r.write(
        "CHANGELOG.md",
        "# Changelog\n\n## Unreleased\n\nA hand-written note.\n\n## v1.0.0\n\nold\n",
    );
    let bad = r.run(&["changelog", "check", "--base", "main"]);
    assert_eq!(bad.code, 1);
    assert!(bad.says("changelog new"));
    // Default base: no origin, so main.
    assert_eq!(r.run(&["changelog", "check"]).code, 1);
}

#[test]
fn check_names_an_unresolvable_base() {
    let r = repo();
    let run = r.run(&["changelog", "check", "--base", "nope"]);
    assert_eq!(run.code, 1);
    assert!(run.says("cannot resolve --base"), "{}", run.output());
}

#[test]
fn a_heading_in_a_fragment_is_refused_and_a_leftover_run_finishes() {
    let r = repo();
    r.write("changes/h.md", "Note.\n## v9.9.9\n");
    let bad = r.run(&["changelog", "collect", "1.1.0"]);
    assert_eq!(bad.code, 1);
    assert!(bad.says("changes/h.md"));
    r.write("changes/h.md", "Note.\n");
    assert_eq!(r.run(&["changelog", "collect", "1.1.0"]).code, 0);
    // A run cut off after the rename: the section is in, the fragment stayed.
    r.write("changes/h.md", "Note.\n");
    let again = r.run(&["changelog", "collect", "1.1.0"]);
    assert_eq!(again.code, 0, "{}", again.output());
    assert!(!r.path("changes/h.md").exists());
    let text = std::fs::read_to_string(r.path("CHANGELOG.md")).unwrap();
    assert_eq!(text.matches("Note.").count(), 1, "{text}");
}

#[test]
fn a_note_found_only_under_an_older_release_is_still_collected() {
    let r = repo();
    // "old" appears under v1.0.0; a fragment saying the same must still fold in.
    r.write("changes/s.md", "old\n");
    assert_eq!(r.run(&["changelog", "collect", "1.1.0"]).code, 0);
    let text = std::fs::read_to_string(r.path("CHANGELOG.md")).unwrap();
    let section = &text[text.find("## v1.1.0").unwrap()..text.find("## v1.0.0").unwrap()];
    assert!(section.contains("old"), "{text}");
}

#[test]
fn a_reused_slug_sorts_with_its_new_merge() {
    let r = repo();
    merge_fragment(&r, "a", "fix.md", "Old fix.\n");
    merge_fragment(&r, "b", "other.md", "Other.\n");
    assert_eq!(r.run(&["changelog", "collect", "1.1.0"]).code, 0);
    r.git(&["add", "-A"]);
    r.commit("release 1.1.0");
    merge_fragment(&r, "c", "zz.md", "Zz.\n");
    merge_fragment(&r, "d", "fix.md", "New fix.\n");
    assert_eq!(r.run(&["changelog", "collect", "1.2.0"]).code, 0);
    let text = std::fs::read_to_string(r.path("CHANGELOG.md")).unwrap();
    let section = &text[text.find("## v1.2.0").unwrap()..text.find("## v1.1.0").unwrap()];
    assert!(
        section.find("Zz.").unwrap() < section.find("New fix.").unwrap(),
        "{section}"
    );
}

#[test]
fn flags_work_after_the_verb_and_double_dash_ends_them() {
    let r = repo();
    assert_eq!(r.run(&["changelog", "collect", "--help"]).code, 0);
    assert_eq!(r.run(&["changelog", "new", "--help"]).code, 0);
    assert_eq!(r.run(&["changelog", "new", "--", "-odd"]).code, 2);
    assert_eq!(r.run(&["changelog", "new", "--", "fine"]).code, 0);
}

#[test]
fn check_accepts_a_release_commit_and_a_missing_file() {
    let r = repo();
    merge_fragment(&r, "a", "a.md", "Note.\n");
    assert_eq!(r.run(&["changelog", "collect", "1.1.0"]).code, 0);
    assert_eq!(r.run(&["changelog", "check", "--base", "HEAD"]).code, 0);
    std::fs::remove_file(r.path("CHANGELOG.md")).unwrap();
    assert_eq!(r.run(&["changelog", "check", "--base", "HEAD"]).code, 0);
}

#[test]
fn check_names_an_empty_fragment() {
    let r = repo();
    r.write("changes/e.md", "<!-- todo -->\n");
    let run = r.run(&["changelog", "check", "--base", "main"]);
    assert_eq!(run.code, 1);
    assert!(run.says("changes/e.md"));
}

#[test]
fn a_closed_pipe_does_not_panic() {
    use std::process::Stdio;
    let r = repo();
    r.write("changes/p.md", "Real.\n");
    // stdout is a pipe whose reader is gone before the verb prints.
    let mut child = crate::common::amont_cmd()
        .args(["changelog", "collect", "1.1.0"])
        .current_dir(r.path(""))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn amont");
    drop(child.stdout.take());
    let out = child.wait_with_output().expect("wait");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
    // The binary restores SIGPIPE's default, so it may die of the signal, as
    // `| head` expects, but never of a panic (101).
    assert_ne!(out.status.code(), Some(101), "{stderr}");
    assert!(!r.path("changes/p.md").exists());
}
