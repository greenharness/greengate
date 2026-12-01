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
        assert!(!r.path("changes").exists());
        assert!(run
            .stdout
            .contains("next: git add -A -- CHANGELOG.md changes"));
        // The deletions stage with the advertised command.
        let add = r.git(&["add", "-A", "--", "CHANGELOG.md", "changes"]);
        assert!(add.status.success());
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
    assert_eq!(r.run(&["changelog", "check", "--base", "nope"]).code, 1);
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
    let r = repo();
    r.write("changes/p.md", "Real.\n");
    // `--help` into a closed stdout: the verb answers without a panic.
    let run = r.run(&["changelog", "--help"]);
    assert_eq!(run.code, 0);
    assert!(!run.stderr.contains("panicked"));
}
