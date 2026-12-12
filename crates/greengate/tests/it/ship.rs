//! `greengate ship` end to end: the built binary against a fake `gh` and a
//! fake `curl` placed first on PATH. The fakes answer from files in a state
//! directory and append every call to `calls.log`, so a test reads what was
//! asked of the forge, in order. `GREENGATE_SHIP_TIME_UNIT_MS` shrinks the
//! poll interval and the `--wait` seconds so the suite runs in seconds.

use crate::common;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const MOVED: &str = "fedcba9876543210fedcba9876543210fedcba98";
const TOKEN: &str = "s3cr3t-token-value-9f8e7d";
/// One "second" of the binary's clock, in milliseconds.
const UNIT_MS: &str = "20";

const FAKE_GH: &str = r#"#!/bin/sh
D="$(dirname "$0")/state"
echo "gh $*" >> "$D/calls.log"
case "$1 $2" in
"pr view")
  n=$(cat "$D/views" 2>/dev/null || echo 0); n=$((n+1)); echo $n > "$D/views"
  if [ -e "$D/merged" ]; then f="$D/view.merged"
  elif [ -f "$D/view.$n" ]; then f="$D/view.$n"
  else f="$D/view.last"; fi
  cat "$f" ;;
"api repos/"*) cat "$D/checks" ;;
"api --method") touch "$D/merged"; echo '{"merged":true}' ;;
*) echo "unexpected gh call" >&2; exit 9 ;;
esac
"#;

const FAKE_CURL: &str = r#"#!/bin/sh
D="$(dirname "$0")/state"
echo "curl $*" >> "$D/calls.log"
case "$*" in
*/merge)
  body=$(cat); echo "body $body" >> "$D/calls.log"; touch "$D/merged"; exit 0 ;;
*/status) cat "$D/checks" ;;
*/pulls/*)
  if [ -e "$D/merged" ]; then cat "$D/view.merged"; else cat "$D/view.last"; fi ;;
*) exit 9 ;;
esac
"#;

struct Fx {
    dir: PathBuf,
    repo: PathBuf,
}

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

fn gh_view(state: &str, sha: &str) -> String {
    format!("{{\"state\":\"{state}\",\"headRefOid\":\"{sha}\",\"mergeable\":\"MERGEABLE\"}}")
}

/// Check runs as the GitHub check-runs API answers, from a short bucket word.
fn gh_checks(buckets: &[(&str, &str)]) -> String {
    let items: Vec<String> = buckets
        .iter()
        .map(|(name, bucket)| {
            let (status, conclusion) = match *bucket {
                "pass" => ("completed", "\"success\""),
                "fail" => ("completed", "\"failure\""),
                "skipping" => ("completed", "\"skipped\""),
                _ => ("in_progress", "null"),
            };
            format!(
                "{{\"name\":\"{name}\",\"status\":\"{status}\",\"conclusion\":{conclusion},\
                 \"started_at\":\"2026-12-12T10:00:00Z\",\"completed_at\":\"2026-12-12T10:01:00Z\"}}"
            )
        })
        .collect();
    format!(
        "{{\"total_count\":{},\"check_runs\":[{}]}}",
        items.len(),
        items.join(",")
    )
}

fn next_id() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.fetch_add(1, Ordering::SeqCst)
}

impl Fx {
    /// A temp repo whose origin is `url`, with a proxy that refuses at once so
    /// the post-merge fetch never reaches a network.
    fn new(url: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "greengate-ship-{}-{}",
            std::process::id(),
            next_id()
        ));
        let _ = std::fs::remove_dir_all(&dir); // best-effort: a stale scratch dir may not exist
        let repo = dir.join("repo");
        std::fs::create_dir_all(dir.join("bin/state")).expect("mkdir");
        std::fs::create_dir_all(&repo).expect("mkdir repo");
        let fx = Fx { dir, repo };
        for args in [
            vec!["init", "--quiet"],
            vec!["remote", "add", "origin", url],
            vec!["config", "http.proxy", "http://127.0.0.1:1"],
        ] {
            let out = fx.git(&args);
            assert!(out.status.success(), "git {args:?}");
        }
        common::fixture_exec(&fx.bin().join("gh"), FAKE_GH);
        common::fixture_exec(&fx.bin().join("curl"), FAKE_CURL);
        fx
    }

    fn git(&self, args: &[&str]) -> std::process::Output {
        let mut cmd = Command::new("git");
        cmd.args(args).current_dir(&self.repo);
        common::Repo::strip_git_env_impl(&mut cmd);
        common::sandbox_env(&mut cmd);
        cmd.output().expect("git")
    }

    fn bin(&self) -> PathBuf {
        self.dir.join("bin")
    }

    fn state(&self, name: &str, text: &str) {
        std::fs::write(self.bin().join("state").join(name), text).expect("state");
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.bin().join("state/calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn merge_calls(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|c| c.contains("/merge") || c.starts_with("gh pr merge"))
            .collect()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = common::amont_cmd();
        cmd.arg("ship")
            .args(args)
            .current_dir(&self.repo)
            .stdin(Stdio::null())
            .env("GREENGATE_SHIP_TIME_UNIT_MS", UNIT_MS);
        common::sandbox_env(&mut cmd);
        let rest = std::env::var_os("PATH").unwrap_or_default();
        let path =
            std::env::join_paths(std::iter::once(self.bin()).chain(std::env::split_paths(&rest)))
                .expect("PATH");
        cmd.env("PATH", path);
        cmd
    }

    fn ship(&self, args: &[&str]) -> Ran {
        let out = self.command(args).output().expect("run greengate ship");
        Ran {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// GitHub, with the given check buckets; the view is open at HEAD until a
    /// merge, then merged at HEAD.
    fn github(buckets: &[(&str, &str)]) -> Self {
        let fx = Fx::new("https://github.com/o/r.git");
        fx.state("view.last", &gh_view("OPEN", HEAD));
        fx.state("view.merged", &gh_view("MERGED", HEAD));
        fx.state("checks", &gh_checks(buckets));
        fx
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir); // best-effort cleanup of a scratch dir
    }
}

fn stdout_is_one_line(ran: &Ran) {
    assert_eq!(ran.stdout.lines().count(), 1, "stdout: {:?}", ran.stdout);
    assert!(ran.stdout.ends_with('\n'));
    assert!(ran.stdout.len() <= 80, "stdout: {:?}", ran.stdout);
}

#[test]
fn green_checks_merge_with_a_pinned_put_and_never_gh_pr_merge() {
    let fx = Fx::github(&[("build", "pass"), ("lint", "skipping")]);
    let ran = fx.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    stdout_is_one_line(&ran);
    assert!(
        ran.stdout.starts_with("merged #7 0123456"),
        "{}",
        ran.stdout
    );
    let merges = fx.merge_calls();
    assert_eq!(merges.len(), 1, "{merges:?}");
    assert!(merges[0].starts_with("gh api --method PUT"), "{merges:?}");
    assert!(merges[0].contains(&format!("sha={HEAD}")), "{merges:?}");
    assert!(merges[0].contains("merge_method=merge"), "{merges:?}");
    assert!(!fx.calls().iter().any(|c| c.starts_with("gh pr merge")));
}

#[test]
fn a_red_check_exits_10_naming_it_and_merges_nothing() {
    let fx = Fx::github(&[("build", "fail"), ("lint", "pass")]);
    let ran = fx.ship(&["7"]);
    assert_eq!(ran.code, 10, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert!(ran.stderr.contains("build"), "{}", ran.stderr);
    assert!(fx.merge_calls().is_empty());
}

#[test]
fn a_pending_check_at_wait_5_exits_11_with_a_next_line_naming_wait() {
    let fx = Fx::github(&[("build", "pending")]);
    let ran = fx.ship(&["7", "--wait", "5"]);
    assert_eq!(ran.code, 11, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    let next = ran
        .stderr
        .lines()
        .find(|l| l.contains("next:") && l.contains("--wait"));
    assert!(next.is_some(), "stderr: {}", ran.stderr);
    assert!(ran.stderr.contains("build"));
    assert!(fx.merge_calls().is_empty());
}

#[test]
fn wait_0_reads_once_and_exits_11_when_pending() {
    let fx = Fx::github(&[("build", "pending")]);
    let ran = fx.ship(&["7", "--wait", "0"]);
    assert_eq!(ran.code, 11, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty());
    let reads = fx
        .calls()
        .iter()
        .filter(|c| c.starts_with("gh api repos/"))
        .count();
    assert_eq!(reads, 1, "{:?}", fx.calls());
    assert!(fx.merge_calls().is_empty());
}

#[test]
fn a_moved_head_exits_12_without_a_merge() {
    let fx = Fx::github(&[("build", "pass")]);
    // The first read judges HEAD; the re-read before the merge sees another.
    fx.state("view.1", &gh_view("OPEN", HEAD));
    fx.state("view.last", &gh_view("OPEN", MOVED));
    let ran = fx.ship(&["7"]);
    assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert!(fx.merge_calls().is_empty());
}

#[test]
fn an_already_merged_pr_exits_0_without_a_second_merge() {
    let fx = Fx::github(&[("build", "pass")]);
    fx.state("view.last", &gh_view("MERGED", HEAD));
    let ran = fx.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    stdout_is_one_line(&ran);
    assert!(
        ran.stdout.starts_with("already merged #7"),
        "{}",
        ran.stdout
    );
    assert!(fx.merge_calls().is_empty());
}

#[test]
fn the_netrc_token_never_reaches_argv_stdout_or_stderr() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new("https://forge.example.test/o/r.git");
    let forgejo_view = |merged: bool| {
        format!(
            "{{\"state\":\"open\",\"merged\":{merged},\"mergeable\":true,\"head\":{{\"sha\":\"{HEAD}\"}}}}"
        )
    };
    fx.state("view.last", &forgejo_view(false));
    fx.state("view.merged", &forgejo_view(true));
    fx.state(
        "checks",
        "{\"state\":\"success\",\"statuses\":[{\"context\":\"ci\",\"status\":\"success\",\"updated_at\":\"2026-12-12T10:00:00Z\"}]}",
    );
    let home = fx.dir.join("home");
    std::fs::create_dir_all(&home).expect("home");
    let netrc = home.join(".netrc");
    std::fs::write(
        &netrc,
        format!("machine forge.example.test login bot password {TOKEN}\n"),
    )
    .expect("netrc");
    std::fs::set_permissions(&netrc, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    let enabled = fx.git(&["config", "greengate.ship.forgejo-merge", "on"]);
    assert!(enabled.status.success());
    let mut cmd = fx.command(&["7"]);
    cmd.env("HOME", &home);
    let out = cmd.output().expect("run");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    let calls = fx.calls().join("\n");
    assert!(
        calls.contains(&format!("\"head_commit_id\":\"{HEAD}\"")),
        "{calls}"
    );
    assert!(calls.contains("netrc"), "{calls}");
    for (what, text) in [("argv", &calls), ("stdout", &stdout), ("stderr", &stderr)] {
        assert!(!text.contains(TOKEN), "token in {what}");
    }
}

fn wait_for(path: &Path, needle: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if std::fs::read_to_string(path).is_ok_and(|t| t.contains(needle)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{needle} never appeared in {}", path.display());
}

fn wait_exit(child: &mut Child) -> Option<i32> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().expect("try_wait") {
            return status.code();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill(); // the child may already have exited; nothing is left to stop
    None
}

#[test]
fn sigterm_during_a_poll_exits_143_and_records_no_merge() {
    let fx = Fx::github(&[("build", "pending")]);
    let mut child = fx
        .command(&["7", "--wait", "100000"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    wait_for(&fx.bin().join("state/calls.log"), "gh api repos/");
    let sent = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
    let code = wait_exit(&mut child);
    assert_eq!(code, Some(143));
    assert!(fx.merge_calls().is_empty(), "{:?}", fx.calls());
}
