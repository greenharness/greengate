//! `greengate commit`: named paths only, the refusals, the exit codes.

use crate::common::Repo;

fn seeded() -> Repo {
    let r = Repo::new();
    r.write("keep.txt", "one\n");
    r.git(&["add", "keep.txt"]);
    r.commit("chore: seed");
    r
}

fn head(r: &Repo) -> String {
    String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string()
}

#[test]
fn commits_only_the_named_paths_and_reports_sha_and_stat() {
    let r = seeded();
    r.write("a.txt", "a\n");
    r.write("b.txt", "b\n");
    let before = head(&r);
    let run = r.run(&["commit", "a.txt", "-m", "feat: add a"]);
    assert_eq!(run.code, 0, "{}", run.output());
    assert_ne!(head(&r), before);
    assert!(run.says("a.txt"), "{}", run.output());
    let tracked = String::from_utf8_lossy(&r.git(&["ls-files"]).stdout).into_owned();
    assert!(
        tracked.contains("a.txt") && !tracked.contains("b.txt"),
        "{tracked}"
    );
}

#[test]
fn an_already_staged_other_path_stays_out() {
    let r = seeded();
    r.stage("other.txt", "x\n");
    r.write("a.txt", "a\n");
    let run = r.run(&["commit", "a.txt", "-m", "feat: add a"]);
    assert_eq!(run.code, 0, "{}", run.output());
    let shown =
        String::from_utf8_lossy(&r.git(&["show", "--name-only", "--format=", "HEAD"]).stdout)
            .into_owned();
    assert_eq!(shown.trim(), "a.txt");
}

#[test]
fn no_paths_is_a_usage_error() {
    let r = seeded();
    let run = r.run(&["commit", "-m", "feat: x"]);
    assert_eq!(run.code, 2, "{}", run.output());
}

#[test]
fn a_directory_with_untracked_files_is_refused() {
    let r = seeded();
    r.write("dir/x.txt", "x\n");
    let before = head(&r);
    let run = r.run(&["commit", "dir", "-m", "feat: x"]);
    assert_eq!(run.code, 10, "{}", run.output());
    assert!(run.says("untracked"), "{}", run.output());
    assert_eq!(head(&r), before);
}

#[test]
fn a_bad_subject_is_refused_before_anything_is_staged() {
    let r = seeded();
    r.write("a.txt", "a\n");
    for subject in [
        "no prefix here".to_string(),
        "✨ feat: emoji".to_string(),
        format!("feat: {}", "x".repeat(60)),
    ] {
        let run = r.run(&["commit", "a.txt", "-m", &subject]);
        assert_eq!(run.code, 10, "{subject}: {}", run.output());
    }
    let staged =
        String::from_utf8_lossy(&r.git(&["diff", "--cached", "--name-only"]).stdout).into_owned();
    assert!(staged.is_empty(), "{staged}");
}

#[test]
#[cfg(unix)]
fn a_rejecting_hook_exits_11_and_head_stays() {
    let r = seeded();
    let hook = r.path(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    crate::common::fixture_exec(&hook, "#!/bin/sh\necho no >&2\nexit 1\n");
    r.write("a.txt", "a\n");
    let before = head(&r);
    let run = r.run(&["commit", "a.txt", "-m", "feat: x"]);
    assert_eq!(run.code, 11, "{}", run.output());
    assert_eq!(head(&r), before);
    let staged =
        String::from_utf8_lossy(&r.git(&["diff", "--cached", "--name-only"]).stdout).into_owned();
    assert_eq!(staged.trim(), "a.txt");
}

#[test]
fn the_trailer_is_added_only_for_an_owned_origin() {
    let r = seeded();
    r.git(&["remote", "add", "origin", "git@example.com:me/repo.git"]);
    r.write("a.txt", "a\n");
    let t = "Co-Authored-By: Claude <x@y>";
    let run = r.run(&["commit", "a.txt", "-m", "feat: a", "--trailer", t]);
    assert_eq!(run.code, 0, "{}", run.output());
    assert!(run.says("not added"), "{}", run.output());
    let first = String::from_utf8_lossy(&r.git(&["log", "-1", "--format=%B"]).stdout).into_owned();
    assert!(!first.contains(t), "{first}");
    r.git(&["config", "--add", "greengate.commit.ownOwners", "me"]);
    r.write("b.txt", "b\n");
    let run = r.run(&["commit", "b.txt", "-m", "feat: b", "--trailer", t]);
    assert_eq!(run.code, 0, "{}", run.output());
    let body = String::from_utf8_lossy(&r.git(&["log", "-1", "--format=%B"]).stdout).into_owned();
    assert!(body.contains(t), "{body}");
}

#[test]
fn json_names_the_sha() {
    let r = seeded();
    r.write("a.txt", "a\n");
    let run = r.run(&["commit", "a.txt", "-m", "feat: a", "--json"]);
    assert_eq!(run.code, 0, "{}", run.output());
    assert!(
        run.says("\"status\":\"committed\"") && run.says(&head(&r)),
        "{}",
        run.output()
    );
}

#[test]
fn paths_resolve_from_the_directory_the_agent_stands_in() {
    let r = seeded();
    r.write("sub/a.txt", "sub\n");
    r.write("a.txt", "root\n");
    let out = crate::common::amont_cmd()
        .args(["commit", "a.txt", "-m", "feat: sub a"])
        .current_dir(r.path("sub"))
        .env("GIT_CONFIG_GLOBAL", r.path("fake-gitconfig"))
        .output()
        .expect("run");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let shown =
        String::from_utf8_lossy(&r.git(&["show", "--name-only", "--format=", "HEAD"]).stdout)
            .into_owned();
    assert_eq!(shown.trim(), "sub/a.txt");
}

#[test]
fn pathspec_magic_is_taken_literally() {
    let r = seeded();
    r.write("a.txt", "a\n");
    let run = r.run(&["commit", ":(top)a.txt", "-m", "feat: a"]);
    assert_eq!(run.code, 10, "{}", run.output());
    let staged =
        String::from_utf8_lossy(&r.git(&["diff", "--cached", "--name-only"]).stdout).into_owned();
    assert!(staged.is_empty(), "{staged}");
}

/// A `git` first on PATH that answers `commit` (after any leading options such
/// as `--literal-pathspecs`) with success and moves nothing, and hands every
/// other subcommand to the real one.
#[cfg(unix)]
fn lying_git_path(r: &Repo) -> std::ffi::OsString {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let real = std::env::split_paths(&path)
        .map(|directory| directory.join("git"))
        .find(|candidate| candidate.is_file())
        .expect("git on PATH");
    let bin = r.path("lying-bin");
    std::fs::create_dir_all(&bin).unwrap();
    let body = format!(
        "#!/bin/sh\nfor a in \"$@\"; do\n  case \"$a\" in\n    commit) exit 0 ;;\n    -*) ;;\n    *) break ;;\n  esac\ndone\nexec '{}' \"$@\"\n",
        real.to_str().expect("utf8")
    );
    crate::common::fixture_exec(&bin.join("git"), &body);
    std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&path))).expect("PATH")
}

#[test]
#[cfg(unix)]
fn a_git_that_succeeds_without_moving_head_exits_12_and_reports_no_success() {
    let r = seeded();
    r.write("a.txt", "a\n");
    let before = head(&r);
    let mut cmd = crate::common::amont_cmd();
    cmd.args(["commit", "a.txt", "-m", "feat: add a"])
        .current_dir(r.path("."))
        .stdin(std::process::Stdio::null())
        .env("GIT_CONFIG_GLOBAL", r.path("fake-gitconfig"))
        .env("PATH", lying_git_path(&r));
    let out = cmd.output().expect("run greengate commit");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(12), "{text}");
    assert!(text.contains("HEAD did not advance"), "{text}");
    assert!(!text.contains(&before[..9]), "{text}");
    assert!(!text.contains("a.txt |"), "{text}");
    assert_eq!(head(&r), before);
}
