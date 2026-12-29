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

/// The judged head: a real commit of the forge repository every fixture makes
/// (see [`Fixture::make_forge`]), published there as `refs/pull/7/head`. The
/// fixed identity and dates make its id the same on every run.
const HEAD: &str = "38153b07241a3d041af54edc1e58dc9e0218d06f";
const MOVED: &str = "fedcba9876543210fedcba9876543210fedcba98";
const TOKEN: &str = "s3cr3t-token-value-9f8e7d";
/// One "second" of the binary's clock, in milliseconds.
const UNIT_MS: &str = "20";

const FAKE_GH: &str = r#"#!/bin/sh
state_dir="$(dirname "$0")/state"
echo "gh $*" >> "$state_dir/calls.log"
case "$1 $2" in
"pr view")
  if [ -f "$state_dir/view.fail" ]; then cat "$state_dir/view.fail" >&2; exit 1; fi
  view_count=$(cat "$state_dir/views" 2>/dev/null || echo 0); view_count=$((view_count+1)); echo $view_count > "$state_dir/views"
  if [ -e "$state_dir/merged" ]; then view_file="$state_dir/view.merged"
  elif [ -f "$state_dir/view.$view_count" ]; then view_file="$state_dir/view.$view_count"
  else view_file="$state_dir/view.last"; fi
  cat "$view_file" ;;
"api repos/"*)
  if [ -e "$state_dir/hang" ]; then sleep 300 & echo $! > "$state_dir/child.pid"; wait; fi
  cat "$state_dir/checks" ;;
"api --method")
  if [ -f "$state_dir/merge.fail" ]; then cat "$state_dir/merge.fail" >&2; exit 1; fi
  touch "$state_dir/merged"; echo '{"merged":true}' ;;
*) echo "unexpected gh call" >&2; exit 9 ;;
esac
"#;

/// Stands in for `git` only to say where `fetch origin` reads from, as the
/// fixture's forge URL is not reachable; every call reaches the real git. The
/// base check's fetches (`fetch -q`) read the forge repository in the state
/// directory. The live checkout's fetch reads the repository named in
/// `state/origin`, when there is one.
const FAKE_GIT: &str = r#"#!/bin/sh
state_dir="$(dirname "$0")/state"
case " $* " in
*refs/merge-turn/*)
  echo "git $*" >> "$state_dir/calls.log"
  case " $* " in
  *" push "*)
    if [ -e "$state_dir/turn.refuse" ] && [ -e "$state_dir/merged" ]; then
      echo "remote: refused by the test" >&2; exit 1
    fi
    if [ -e "$state_dir/turn.hang" ]; then
      trap '' TERM
      rm "$state_dir/turn.hang"
      sleep "$(cat "$state_dir/turn.sleep")" &
      echo $! > "$state_dir/sleep.pid"
      echo $$ > "$state_dir/push.pid"
      wait
    fi ;;
  esac
  exec "__REAL_GIT__" -c "url.$state_dir/forge.git.insteadOf=__URL__" "$@" ;;
*" fetch -q origin "*)
  echo "git $*" >> "$state_dir/calls.log"
  exec "__REAL_GIT__" -c "url.$state_dir/forge.git.insteadOf=__URL__" "$@" ;;
esac
if [ "$1" = "-C" ] && [ "$3" = "fetch" ] && [ -f "$state_dir/origin" ]; then
  exec "__REAL_GIT__" -C "$2" fetch --quiet "$(cat "$state_dir/origin")" '+refs/heads/*:refs/remotes/origin/*'
fi
exec "__REAL_GIT__" "$@"
"#;

const FAKE_CURL: &str = r#"#!/bin/sh
state_dir="$(dirname "$0")/state"
echo "curl $*" >> "$state_dir/calls.log"
case "$*" in
*/merge|*/merge\ *)
  body=$(cat); echo "body $body" >> "$state_dir/calls.log"
  if [ -f "$state_dir/merge.race" ]; then
    rm "$state_dir/merge.race"
    echo '{"message":"PushRejected with remote message: incorrect old value provided"}'
    echo "curl: (22) The requested URL returned error: 409" >&2; exit 22
  fi
  if [ -f "$state_dir/merge.slow" ]; then sleep "$(cat "$state_dir/merge.slow")"; fi
  touch "$state_dir/merged"; exit 0 ;;
*/status\?*)
  page=$(echo "$*" | sed -n 's/.*[?&]page=\([0-9]*\).*/\1/p')
  if [ -f "$state_dir/checks.endless" ] && [ "$page" -gt 1 ]; then
    echo "{\"statuses\":[{\"context\":\"c$page\",\"status\":\"success\",\"updated_at\":\"2026-12-12T10:00:00Z\"}]}"
  elif [ "$page" = 1 ] || [ -z "$page" ]; then cat "$state_dir/checks"
  elif [ -f "$state_dir/checks.$page" ]; then cat "$state_dir/checks.$page"
  else echo '{"state":"pending","statuses":[]}'; fi ;;
*/pulls\?*)
  page=$(echo "$*" | sed -n 's/.*[?&]page=\([0-9]*\).*/\1/p')
  if [ -f "$state_dir/pulls.slow" ]; then sleep "$(cat "$state_dir/pulls.slow")"; fi
  if [ -f "$state_dir/pulls.fail" ]; then cat "$state_dir/pulls.fail" >&2; exit 60; fi
  if [ -f "$state_dir/pulls.raw" ]; then cat "$state_dir/pulls.raw"; exit 0; fi
  body="$state_dir/pulls"
  if [ "$page" != 1 ] && [ ! -f "$state_dir/pulls.endless" ]; then body="$state_dir/pulls.$page"; fi
  if [ ! -f "$body" ]; then echo "curl: (22) The requested URL returned error: 500" >&2; exit 22; fi
  printf 'HTTP/2 200 \r\ncontent-type: application/json\r\n'
  if [ -f "$state_dir/pulls.link.$page" ]; then printf 'link: %s\r\n' "$(cat "$state_dir/pulls.link.$page")"
  elif [ -f "$state_dir/pulls.endless" ]; then printf 'link: <https://forge.example.test/next>; rel="next"\r\n'; fi
  printf '\r\n'
  cat "$body" ;;
*/pulls/*)
  if [ -f "$state_dir/view.1" ]; then
    cat "$state_dir/view.1"; rm "$state_dir/view.1"
    [ ! -f "$state_dir/view.2" ] || mv "$state_dir/view.2" "$state_dir/view.1"
  elif [ -e "$state_dir/merged" ]; then cat "$state_dir/view.merged"; else cat "$state_dir/view.last"; fi ;;
*) exit 9 ;;
esac
"#;

struct Fixture {
    dir: PathBuf,
    repo: PathBuf,
}

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

fn gh_view(state: &str, sha: &str) -> String {
    format!(
        "{{\"state\":\"{state}\",\"headRefOid\":\"{sha}\",\"baseRefName\":\"main\",\"mergeable\":\"MERGEABLE\"}}"
    )
}

/// Check runs as the GitHub check-runs API answers, from a short bucket word.
fn gh_checks(buckets: &[(&str, &str)]) -> String {
    let check_runs: Vec<String> = buckets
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
        check_runs.len(),
        check_runs.join(",")
    )
}

fn next_id() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    NEXT.fetch_add(1, Ordering::SeqCst)
}

impl Fixture {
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
        std::fs::create_dir_all(dir.join("home")).expect("mkdir home");
        let fixture = Fixture { dir, repo };
        for args in [
            vec!["init", "--quiet"],
            vec!["remote", "add", "origin", url],
            vec!["config", "http.proxy", "http://127.0.0.1:1"],
        ] {
            let output = fixture.git(&args);
            assert!(output.status.success(), "git {args:?}");
        }
        common::fixture_exec(&fixture.bin().join("gh"), FAKE_GH);
        common::fixture_exec(&fixture.bin().join("curl"), FAKE_CURL);
        fixture.make_forge();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let real = std::env::split_paths(&path)
            .map(|directory| directory.join("git"))
            .find(|candidate| candidate.is_file())
            .expect("git on PATH");
        let body = FAKE_GIT
            .replace("__REAL_GIT__", real.to_str().expect("utf8"))
            .replace("__URL__", url);
        common::fixture_exec(&fixture.bin().join("git"), &body);
        fixture
    }

    /// The bare repository the base check reads: `main` at one commit, and
    /// [`HEAD`] on top of it as `refs/pull/7/head`.
    fn make_forge(&self) {
        let forge = self.forge();
        std::fs::create_dir_all(&forge).expect("mkdir forge");
        git_at(&forge, &["init", "-q", "--bare", "-b", "main"]);
        let base = commit_at(&forge, None, "base");
        let head = commit_at(&forge, Some(&base), "head");
        assert_eq!(head, HEAD, "the fixture's head commit changed");
        git_at(&forge, &["update-ref", "refs/heads/main", &base]);
        git_at(&forge, &["update-ref", "refs/pull/7/head", &head]);
    }

    fn forge(&self) -> PathBuf {
        self.bin().join("state/forge.git")
    }

    /// Move the forge's `main` past the commit [`HEAD`] was made from.
    fn advance_base(&self) {
        let forge = self.forge();
        let base = git_at(&forge, &["rev-parse", "refs/heads/main"]);
        let next = commit_at(&forge, Some(&base), "sibling");
        git_at(&forge, &["update-ref", "refs/heads/main", &next]);
    }

    fn git(&self, args: &[&str]) -> std::process::Output {
        let mut command = Command::new("git");
        command.args(args).current_dir(&self.repo);
        common::Repo::strip_git_env_impl(&mut command);
        common::sandbox_env(&mut command);
        command.output().expect("git")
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
            // The merge line is `refs/merge-turn/`, which git alone names.
            .filter(|c| !c.starts_with("git "))
            .filter(|c| c.contains("/merge") || c.starts_with("gh pr merge"))
            .collect()
    }

    fn command(&self, args: &[&str]) -> Command {
        self.verb(&["ship"], args)
    }

    fn verb(&self, verb: &[&str], args: &[&str]) -> Command {
        let mut command = common::amont_cmd();
        command
            .args(verb)
            .args(args)
            .current_dir(&self.repo)
            .stdin(Stdio::null())
            .env("GREENGATE_SHIP_TIME_UNIT_MS", UNIT_MS)
            // No test reads the host's installed merge_turn.py.
            .env("HOME", self.dir.join("home"))
            // The host's certificate would add `--cert` to every curl call.
            .env_remove("SSL_CLIENT_CERT");
        common::sandbox_env(&mut command);
        let rest = std::env::var_os("PATH").unwrap_or_default();
        let path =
            std::env::join_paths(std::iter::once(self.bin()).chain(std::env::split_paths(&rest)))
                .expect("PATH");
        command.env("PATH", path);
        command
    }

    fn ship(&self, args: &[&str]) -> Ran {
        let output = self.command(args).output().expect("run greengate ship");
        Ran {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    /// A local origin one commit ahead of this repository, which the fake git
    /// answers the live checkout's fetch from. The commit adds `tip_file`. Returns the origin's tip.
    fn with_origin(&self, tip_file: &str) -> String {
        let origin = self.dir.join("origin");
        std::fs::create_dir_all(&origin).expect("mkdir origin");
        let commit = |file: &str| {
            std::fs::write(origin.join(file), file).expect("write");
            git_at(&origin, &["add", file]);
            git_at(
                &origin,
                &[
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "commit",
                    "-q",
                    "-m",
                    file,
                ],
            );
        };
        git_at(&origin, &["init", "-q", "-b", "main"]);
        commit("base.txt");
        let spec = "+refs/heads/*:refs/remotes/origin/*";
        git_at(
            &self.repo,
            &["fetch", "-q", origin.to_str().expect("utf8"), spec],
        );
        git_at(&self.repo, &["checkout", "-q", "-B", "main", "origin/main"]);
        git_at(
            &self.repo,
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/main",
            ],
        );
        commit(tip_file);
        let tip = git_at(&origin, &["rev-parse", "HEAD"]);
        self.state("origin", origin.to_str().expect("utf8"));
        tip
    }

    /// GitHub, with the given check buckets; the view is open at HEAD until a
    /// merge, then merged at HEAD.
    fn github(buckets: &[(&str, &str)]) -> Self {
        let fixture = Fixture::new("https://github.com/o/r.git");
        fixture.state("view.last", &gh_view("OPEN", HEAD));
        fixture.state("view.merged", &gh_view("MERGED", HEAD));
        fixture.state("checks", &gh_checks(buckets));
        fixture
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir); // best-effort cleanup of a scratch dir
    }
}

fn git_at(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    command.args(args).current_dir(dir);
    common::Repo::strip_git_env_impl(&mut command);
    common::sandbox_env(&mut command);
    let output = command.output().expect("git");
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// A commit of the empty tree in `dir`, with a fixed identity and date.
fn commit_at(dir: &Path, parent: Option<&str>, message: &str) -> String {
    let mut command = Command::new("git");
    command
        .args(["commit-tree", "-m", message])
        .current_dir(dir);
    if let Some(parent) = parent {
        command.args(["-p", parent]);
    }
    command.arg("4b825dc642cb6eb9a060e54bf8d69288fbee4904");
    common::Repo::strip_git_env_impl(&mut command);
    common::sandbox_env(&mut command);
    for role in ["AUTHOR", "COMMITTER"] {
        command
            .env(format!("GIT_{role}_NAME"), "t")
            .env(format!("GIT_{role}_EMAIL"), "t@t")
            .env(format!("GIT_{role}_DATE"), "1765533600 +0000");
    }
    let output = command.output().expect("git");
    assert!(output.status.success(), "git commit-tree: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn stdout_is_one_line(ran: &Ran) {
    assert_eq!(ran.stdout.lines().count(), 1, "stdout: {:?}", ran.stdout);
    assert!(ran.stdout.ends_with('\n'));
    assert!(ran.stdout.len() <= 80, "stdout: {:?}", ran.stdout);
}

#[test]
fn green_checks_merge_with_a_pinned_put_and_never_gh_pr_merge() {
    let fixture = Fixture::github(&[("build", "pass"), ("lint", "skipping")]);
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    stdout_is_one_line(&ran);
    assert!(
        ran.stdout.starts_with("merged #7 38153b0"),
        "{}",
        ran.stdout
    );
    let merges = fixture.merge_calls();
    assert_eq!(merges.len(), 1, "{merges:?}");
    assert!(merges[0].starts_with("gh api --method PUT"), "{merges:?}");
    let calls = fixture.calls();
    let asked = calls.iter().position(|c| c.starts_with("git "));
    let merged = calls.iter().position(|c| *c == merges[0]);
    assert!(asked.is_some() && asked < merged, "{calls:?}");
    assert!(merges[0].contains(&format!("sha={HEAD}")), "{merges:?}");
    assert!(merges[0].contains("merge_method=merge"), "{merges:?}");
    assert!(!fixture.calls().iter().any(|c| c.starts_with("gh pr merge")));
}

#[test]
fn a_red_check_exits_10_naming_it_and_merges_nothing() {
    let fixture = Fixture::github(&[("build", "fail"), ("lint", "pass")]);
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 10, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert!(ran.stderr.contains("build"), "{}", ran.stderr);
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn a_pending_check_at_wait_5_exits_75_and_ends_on_the_rerun_line() {
    let fixture = Fixture::github(&[("build", "pending")]);
    let ran = fixture.ship(&["7", "--wait", "5"]);
    assert_eq!(ran.code, 75, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert_eq!(
        ran.stderr.lines().last(),
        Some("rerun: greengate ship 7 --wait 5"),
        "stderr: {}",
        ran.stderr
    );
    assert!(!ran.stderr.contains("<seconds>"), "{}", ran.stderr);
    assert!(ran.stderr.contains("build"));
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn the_default_cap_leaves_the_wait_flag_out_of_the_rerun_line() {
    let fixture = Fixture::github(&[("build", "pending")]);
    let ran = fixture.ship(&["7", "--wait", "540", "--json"]);
    // 540 s of the shrunken test unit is a fraction of a second.
    assert_eq!(ran.code, 75, "stderr: {}", ran.stderr);
    assert_eq!(ran.stderr.lines().last(), Some("rerun: greengate ship 7"));
    let object = ran.stdout.clone();
    assert!(object.contains("\"verb\":\"greengate ship\""), "{object}");
    assert!(object.contains("\"state\":\"pending\""), "{object}");
    assert!(object.contains("\"cap_s\":540"), "{object}");
    assert!(
        object.contains("\"rerun\":\"greengate ship 7\""),
        "{object}"
    );
    assert!(object.contains("\"status\":\"pending\""), "{object}");
}

#[test]
fn a_cap_above_570_is_a_usage_error() {
    let fixture = Fixture::github(&[("build", "pending")]);
    let ran = fixture.ship(&["7", "--wait", "571"]);
    assert_eq!(ran.code, 2, "stderr: {}", ran.stderr);
    assert!(ran.stderr.contains("570"), "{}", ran.stderr);
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn wait_0_reads_once_and_exits_75_when_pending() {
    let fixture = Fixture::github(&[("build", "pending")]);
    let ran = fixture.ship(&["7", "--wait", "0"]);
    assert_eq!(ran.code, 75, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty());
    let reads = fixture
        .calls()
        .iter()
        .filter(|c| c.starts_with("gh api repos/"))
        .count();
    assert_eq!(reads, 1, "{:?}", fixture.calls());
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn a_moved_head_exits_12_without_a_merge() {
    let fixture = Fixture::github(&[("build", "pass")]);
    // The first read judges HEAD; the re-read before the merge sees another.
    fixture.state("view.1", &gh_view("OPEN", HEAD));
    fixture.state("view.last", &gh_view("OPEN", MOVED));
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn a_head_behind_its_base_exits_12_behind_without_a_merge_request() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.advance_base();
    let ran = fixture.ship(&["7", "--json"]);
    assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
    assert!(
        ran.stdout.contains("\"status\":\"behind\""),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stderr.contains("does not contain origin/main"),
        "{}",
        ran.stderr
    );
    assert!(
        ran.stderr.contains("git rebase origin/main"),
        "{}",
        ran.stderr
    );
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
}

#[test]
fn an_already_merged_pr_exits_0_without_a_second_merge() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.state("view.last", &gh_view("MERGED", HEAD));
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    stdout_is_one_line(&ran);
    assert!(
        ran.stdout.starts_with("already merged #7"),
        "{}",
        ran.stdout
    );
    assert!(fixture.merge_calls().is_empty());
}

/// A Forgejo remote whose PR 7 is open at HEAD with one passing status, and a
/// `HOME` with a private netrc holding [`TOKEN`].
fn forgejo() -> (Fixture, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new("https://forge.example.test/o/r.git");
    let forgejo_view = |merged: bool| {
        format!(
            "{{\"state\":\"open\",\"merged\":{merged},\"mergeable\":true,\"head\":{{\"sha\":\"{HEAD}\"}},\"base\":{{\"ref\":\"main\"}}}}"
        )
    };
    fixture.state("view.last", &forgejo_view(false));
    fixture.state("view.merged", &forgejo_view(true));
    fixture.state(
        "checks",
        "{\"state\":\"success\",\"statuses\":[{\"context\":\"ci\",\"status\":\"success\",\"updated_at\":\"2026-12-12T10:00:00Z\"}]}",
    );
    let home = fixture.dir.join("home");
    let netrc = home.join(".netrc");
    std::fs::write(
        &netrc,
        format!("machine forge.example.test login bot password {TOKEN}\n"),
    )
    .expect("netrc");
    std::fs::set_permissions(&netrc, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    (fixture, home)
}

#[test]
fn the_netrc_token_never_reaches_argv_stdout_or_stderr() {
    let (fixture, home) = forgejo();
    let enabled = fixture.git(&["config", "greengate.ship.forgejo-merge", "on"]);
    assert!(enabled.status.success());
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    let calls = fixture.calls().join("\n");
    assert!(
        calls.contains(&format!("\"head_commit_id\":\"{HEAD}\"")),
        "{calls}"
    );
    assert!(calls.contains("netrc"), "{calls}");
    for (what, text) in [("argv", &calls), ("stdout", &stdout), ("stderr", &stderr)] {
        assert!(!text.contains(TOKEN), "token in {what}");
    }
}

#[test]
fn a_forgejo_green_pr_with_the_gate_on_merges_once_through_curl_pinned_to_the_judged_sha() {
    let (fixture, home) = forgejo();
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(stdout.starts_with("merged #7 38153b0"), "{stdout}");
    let calls = fixture.calls();
    let merges = fixture.merge_calls();
    assert_eq!(merges.len(), 1, "{calls:?}");
    assert!(merges[0].starts_with("curl"), "{merges:?}");
    assert!(!calls.iter().any(|c| c.starts_with("gh ")), "{calls:?}");
    let body = format!("body {{\"Do\":\"merge\",\"head_commit_id\":\"{HEAD}\"}}");
    assert!(calls.contains(&body), "{calls:?}");
    assert!(!calls.join("\n").contains(TOKEN));
}

/// The fake merge outlasts a plain call's deadline (2 s, the floor, in 20 ms
/// units) and not the merge's (6.1 s). A real wait: the deadline under test
/// kills a process.
#[test]
fn a_slow_forgejo_merge_is_not_hung_up_on() {
    let (fixture, home) = forgejo();
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    fixture.state("merge.slow", "3");
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let merges = fixture.merge_calls();
    assert_eq!(merges.len(), 1, "{merges:?}");
    assert!(merges[0].contains("--max-time 300"), "{merges:?}");
}

#[test]
fn a_forgejo_pr_still_being_re_tested_at_the_first_read_merges_with_no_push() {
    let (fixture, home) = forgejo();
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    let re_testing = format!(
        "{{\"state\":\"open\",\"merged\":false,\"mergeable\":false,\"head\":{{\"sha\":\"{HEAD}\"}},\"base\":{{\"ref\":\"main\"}}}}"
    );
    // The opening read and the first re-read; every later read is mergeable.
    fixture.state("view.1", &re_testing);
    fixture.state("view.2", &re_testing);
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stdout.starts_with("merged #7 38153b0"), "{stdout}");
    assert!(
        stderr.contains("not mergeable (2/3), forge may be re-testing; retrying in"),
        "{stderr}"
    );
    assert_eq!(fixture.merge_calls().len(), 1, "{:?}", fixture.calls());
    let body = format!("body {{\"Do\":\"merge\",\"head_commit_id\":\"{HEAD}\"}}");
    assert!(fixture.calls().contains(&body), "{:?}", fixture.calls());
}

#[test]
fn a_forgejo_merge_that_lost_a_race_is_asked_again_and_merges_with_no_push() {
    let (fixture, home) = forgejo();
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    fixture.state("merge.race", "");
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stdout.starts_with("merged #7 38153b0"), "{stdout}");
    assert!(
        stderr.contains("merge lost a race with another merge (1/3); retrying in"),
        "{stderr}"
    );
    let merges = fixture.merge_calls();
    assert_eq!(merges.len(), 2, "{:?}", fixture.calls());
    let body = format!("body {{\"Do\":\"merge\",\"head_commit_id\":\"{HEAD}\"}}");
    assert_eq!(
        fixture.calls().iter().filter(|c| **c == body).count(),
        2,
        "both requests pinned to the judged head"
    );
}

#[test]
fn a_forgejo_remote_with_the_gate_unset_reads_the_checks_then_refuses_only_the_merge() {
    let (fixture, home) = forgejo();
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty());
    let next = stderr
        .lines()
        .find(|l| l.contains("next:") && l.contains("greengate.ship.forgejo-merge"));
    assert!(next.is_some(), "{stderr}");
    assert!(
        stderr.contains("why: merging on Forgejo is off"),
        "{stderr}"
    );
    let calls = fixture.calls();
    assert!(calls.iter().any(|c| c.contains("/status?")), "{calls:?}");
    assert!(fixture.merge_calls().is_empty(), "{calls:?}");
}

#[test]
fn a_forgejo_red_pr_with_the_gate_unset_exits_10_not_1() {
    let (fixture, home) = forgejo();
    fixture.state(
        "checks",
        "{\"state\":\"failure\",\"statuses\":[{\"context\":\"ci\",\"status\":\"failure\",\"updated_at\":\"2026-12-12T10:00:00Z\"}]}",
    );
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(10), "{stderr}");
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn a_hostile_netrc_never_puts_the_token_in_argv_stdout_or_stderr() {
    use std::os::unix::fs::PermissionsExt;
    let (fixture, home) = forgejo();
    let hostile = format!(
        "# machine forge.example.test login bot password {TOKEN}\n\
         machine other.example.test login eve password {TOKEN}-other\n\
         machine forge.example.test\n  login bot\n  password \"{TOKEN} with 'spaces' and quotes\"\n"
    );
    let netrc = home.join(".netrc");
    std::fs::write(&netrc, hostile).expect("netrc");
    std::fs::set_permissions(&netrc, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    let mut command = fixture.command(&["7"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    let calls = fixture.calls().join("\n");
    assert!(calls.contains("netrc"), "{calls}");
    for (what, text) in [("argv", &calls), ("stdout", &stdout), ("stderr", &stderr)] {
        assert!(!text.contains(TOKEN), "token in {what}");
        assert!(!text.contains("with 'spaces'"), "password in {what}");
    }
}

fn wait_for(path: &Path, needle: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if std::fs::read_to_string(path).is_ok_and(|text| text.contains(needle)) {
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

/// The last line a finished child wrote to its piped standard error.
fn last_stderr_line(child: &mut Child) -> String {
    use std::io::Read;
    let mut text = String::new();
    child
        .stderr
        .take()
        .expect("piped stderr")
        .read_to_string(&mut text)
        .expect("read stderr");
    text.lines().last().unwrap_or_default().to_string()
}

#[test]
fn sigterm_during_a_poll_exits_143_and_records_no_merge() {
    let fixture = Fixture::github(&[("build", "pending")]);
    let mut child = fixture
        .command(&["7", "--wait", "570"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    wait_for(&fixture.bin().join("state/calls.log"), "gh api repos/");
    let sent = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
    let code = wait_exit(&mut child);
    assert_eq!(code, Some(143));
    assert_eq!(
        last_stderr_line(&mut child),
        "rerun: greengate ship 7 --wait 570"
    );
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
}

#[test]
fn sigint_during_a_poll_exits_130_and_records_no_merge() {
    let fixture = Fixture::github(&[("build", "pending")]);
    let mut child = fixture
        .command(&["7", "--wait", "570"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    wait_for(&fixture.bin().join("state/calls.log"), "gh api repos/");
    let sent = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
    assert_eq!(wait_exit(&mut child), Some(130));
    assert_eq!(
        last_stderr_line(&mut child),
        "rerun: greengate ship 7 --wait 570"
    );
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
}

#[test]
fn sigterm_while_reading_the_forgejo_list_exits_143_and_asks_no_next_page() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", "[]");
    fixture.state("pulls.endless", "");
    fixture.state("pulls.slow", "1");
    let mut child = fixture
        .command(&[])
        .env("HOME", &home)
        .env("GREENGATE_SHIP_TIME_UNIT_MS", "1000")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    wait_for(&fixture.bin().join("state/calls.log"), "pulls?state=open");
    let sent = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
    assert_eq!(wait_exit(&mut child), Some(143));
    let listed = fixture
        .calls()
        .iter()
        .filter(|call| call.contains("pulls?state=open"))
        .count();
    assert_eq!(listed, 1, "{:?}", fixture.calls());
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn a_hanging_gh_ends_in_1_within_its_bound_and_leaves_no_child() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.state("hang", "");
    let started = Instant::now();
    let ran = fixture.ship(&["7", "--wait", "1"]);
    assert_eq!(ran.code, 1, "stderr: {}", ran.stderr);
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "{:?}",
        started.elapsed()
    );
    assert!(ran.stdout.is_empty());
    assert!(fixture.merge_calls().is_empty());
    let pid = std::fs::read_to_string(fixture.bin().join("state/child.pid")).expect("child pid");
    let pid = pid.trim();
    let deadline = Instant::now() + Duration::from_secs(5);
    while alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(pid), "fake child {pid} survived");
}

#[test]
fn a_fake_gh_printing_over_64_kb_of_valid_json_is_parsed_not_a_hang() {
    let fixture = Fixture::github(&[("build", "pass")]);
    let padded = gh_checks(&[("build", "pass")]).replacen(
        "\"name\":\"build\"",
        &format!(
            "\"name\":\"build\",\"output\":\"{}\"",
            "x".repeat(100 * 1024)
        ),
        1,
    );
    assert!(padded.len() > 64 * 1024);
    fixture.state("checks", &padded);
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert!(ran.stdout.starts_with("merged #7"), "{}", ran.stdout);
    assert_eq!(fixture.merge_calls().len(), 1);
}

#[test]
fn a_foreign_merge_at_another_head_exits_12() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.state("view.merged", &gh_view("MERGED", MOVED));
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert!(ran.stderr.contains("another head"), "{}", ran.stderr);
}

#[test]
fn a_merge_rejected_with_a_4xx_exits_12_and_is_not_retried() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.state(
        "merge.fail",
        "gh: Merge queue required for this branch (HTTP 405)\n",
    );
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert_eq!(fixture.merge_calls().len(), 1, "{:?}", fixture.calls());
}

#[test]
fn zero_checks_on_a_dirty_pull_request_exit_12() {
    let fixture = Fixture::github(&[]);
    fixture.state(
        "view.last",
        &format!(
            "{{\"state\":\"OPEN\",\"headRefOid\":\"{HEAD}\",\"baseRefName\":\"main\",\"mergeable\":\"MERGEABLE\",\"mergeStateStatus\":\"DIRTY\"}}"
        ),
    );
    // A round at the cap makes one forge call and skips the conflict read, so the
    // cap must outlast the first round (60 units = 1.2 s) on a loaded host.
    let ran = fixture.ship(&["7", "--wait", "60"]);
    assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty());
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn a_closed_stdout_on_a_green_pr_still_merges_and_fast_forwards() {
    let fixture = Fixture::github(&[("build", "pass")]);
    let tip = fixture.with_origin("next.txt");
    let mut child = fixture
        .command(&["7"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    drop(child.stdout.take());
    assert_eq!(wait_exit(&mut child), Some(0));
    assert_eq!(fixture.merge_calls().len(), 1, "{:?}", fixture.calls());
    assert_eq!(git_at(&fixture.repo, &["rev-parse", "HEAD"]), tip);
}

#[test]
fn a_stale_untracked_agents_md_is_moved_aside_and_the_checkout_fast_forwarded() {
    let fixture = Fixture::github(&[("build", "pass")]);
    let tip = fixture.with_origin("AGENTS.md");
    std::fs::write(fixture.repo.join("AGENTS.md"), "stale local copy").expect("write");
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert!(ran.stdout.contains("fast-forwarded"), "{}", ran.stdout);
    assert_eq!(git_at(&fixture.repo, &["rev-parse", "HEAD"]), tip);
    assert_eq!(
        std::fs::read_to_string(fixture.repo.join("AGENTS.md")).expect("read"),
        "AGENTS.md"
    );
    assert!(!fixture.repo.join("AGENTS.md.greengate-bak").exists());
}

#[test]
fn a_merged_pull_request_says_what_the_live_checkout_was_fast_forwarded_to() {
    let fixture = Fixture::github(&[("build", "pass")]);
    let tip = fixture.with_origin("next.txt");
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    let short = git_at(&fixture.repo, &["rev-parse", "--short", &tip]);
    assert_eq!(
        ran.stdout,
        format!("merged #7 38153b0; live: fast-forwarded to {short}\n")
    );
}

#[test]
fn a_dirty_live_checkout_is_left_alone_with_the_command_to_run() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.with_origin("next.txt");
    std::fs::write(fixture.repo.join("base.txt"), "edited").expect("write");
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert_eq!(
        ran.stdout,
        "merged #7 38153b0; live: left alone (tracked files have uncommitted changes)\n"
    );
    let live = std::fs::canonicalize(&fixture.repo).expect("canonicalize");
    let expected = format!(
        "greengate: ship: live: left alone (tracked files have uncommitted changes); run: git -C '{}' pull --ff-only",
        live.display()
    );
    assert!(
        ran.stderr.lines().any(|line| line == expected),
        "want {expected:?} in {}",
        ran.stderr
    );
}

#[test]
fn a_branch_with_no_pull_request_exits_3_on_github() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.state("view.fail", "no pull requests found for branch \"x\"\n");
    let ran = fixture.ship(&[]);
    assert_eq!(ran.code, 3, "stderr: {}", ran.stderr);
    assert!(ran.stdout.is_empty(), "stdout: {:?}", ran.stdout);
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn a_failed_branch_lookup_on_github_stays_exit_1() {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.state("view.fail", "gh: authentication required\n");
    let ran = fixture.ship(&[]);
    assert_eq!(ran.code, 1, "stderr: {}", ran.stderr);
}

#[test]
fn a_branch_with_no_open_pull_request_exits_3_on_forgejo() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", "[]");
    let mut command = fixture.command(&[]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn an_unreadable_branch_list_on_forgejo_stays_exit_1() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", "not json");
    let mut command = fixture.command(&[]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("not a JSON array"), "{stderr}");
}

#[test]
fn a_detached_head_with_no_pr_argument_stays_exit_1() {
    let fixture = Fixture::github(&[("build", "pass")]);
    let committed = fixture.git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.test",
        "commit",
        "--allow-empty",
        "-qm",
        "x",
    ]);
    assert!(committed.status.success());
    assert!(fixture
        .git(&["checkout", "--detach", "-q"])
        .status
        .success());
    let ran = fixture.ship(&[]);
    assert_eq!(ran.code, 1, "stderr: {}", ran.stderr);
    assert!(fixture.merge_calls().is_empty());
}

#[test]
fn a_matching_forgejo_pull_request_without_a_number_stays_exit_1() {
    let (fixture, home) = forgejo();
    let branch = fixture.git(&["symbolic-ref", "--short", "HEAD"]);
    let branch = String::from_utf8_lossy(&branch.stdout).trim().to_string();
    fixture.state("pulls", &format!("[{{\"head\":{{\"ref\":\"{branch}\"}}}}]"));
    let mut command = fixture.command(&[]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("has no number"), "{stderr}");
}

const NEXT_LINK: &str =
    "<https://forge.example.test/api/v1/repos/o/r/pulls?page=2>; rel=\"next\",<https://forge.example.test/last>; rel=\"last\"";

/// A list page of `count` pull requests of other branches.
fn other_pulls(count: usize) -> String {
    let entry = "{\"number\":1,\"head\":{\"ref\":\"other\"}}";
    format!("[{}]", vec![entry; count].join(","))
}

/// A list page holding pull request 7 of the fixture's current branch.
fn branch_pulls(fixture: &Fixture) -> String {
    let branch = fixture.git(&["symbolic-ref", "--short", "HEAD"]);
    let branch = String::from_utf8_lossy(&branch.stdout).trim().to_string();
    format!("[{{\"number\":7,\"head\":{{\"ref\":\"{branch}\"}}}}]")
}

/// `ship` with no pull request named, with `time_unit_ms` as the binary's unit.
fn ship_the_branch(fixture: &Fixture, home: &Path, time_unit_ms: &str) -> Ran {
    let mut command = fixture.command(&[]);
    command
        .env("HOME", home)
        .env("GREENGATE_SHIP_TIME_UNIT_MS", time_unit_ms);
    let output = command.output().expect("run");
    Ran {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn list_calls(fixture: &Fixture) -> Vec<String> {
    fixture
        .calls()
        .into_iter()
        .filter(|call| call.contains("/pulls?state=open"))
        .collect()
}

fn enable_forgejo_merge(fixture: &Fixture) {
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
}

#[test]
fn a_forgejo_branch_found_on_page_two_is_merged_after_two_list_calls() {
    let (fixture, home) = forgejo();
    enable_forgejo_merge(&fixture);
    fixture.state("pulls", &other_pulls(50));
    fixture.state("pulls.link.1", NEXT_LINK);
    fixture.state("pulls.2", &branch_pulls(&fixture));
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert!(ran.stdout.starts_with("merged #7"), "{}", ran.stdout);
    let lists = list_calls(&fixture);
    assert_eq!(lists.len(), 2, "{lists:?}");
    assert!(lists[0].contains("&page=1"), "{lists:?}");
    assert!(lists[1].contains("&page=2"), "{lists:?}");
    assert!(
        lists[0].contains("--include --suppress-connect-headers"),
        "{lists:?}"
    );
}

#[test]
fn a_forgejo_match_on_page_one_stops_the_paging() {
    let (fixture, home) = forgejo();
    enable_forgejo_merge(&fixture);
    fixture.state("pulls", &branch_pulls(&fixture));
    fixture.state("pulls.link.1", NEXT_LINK);
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(list_calls(&fixture).len(), 1, "{:?}", fixture.calls());
}

#[test]
fn a_forgejo_branch_on_neither_of_two_pages_exits_3_asking_only_the_configured_host() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", &other_pulls(1));
    fixture.state(
        "pulls.link.1",
        "<https://elsewhere.example.test/pulls?page=9>; rel=\"next\"",
    );
    fixture.state("pulls.2", &other_pulls(1));
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 3, "{}", ran.stderr);
    assert!(
        ran.stderr.contains("no open pull request found for branch"),
        "{}",
        ran.stderr
    );
    let calls = fixture.calls();
    assert_eq!(list_calls(&fixture).len(), 2, "{calls:?}");
    assert!(!calls.iter().any(|c| c.contains("elsewhere")), "{calls:?}");
}

#[test]
fn a_full_forgejo_page_without_a_link_exits_3() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", &other_pulls(50));
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 3, "{}", ran.stderr);
}

#[test]
fn a_failing_second_forgejo_page_exits_1_naming_it() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", &other_pulls(1));
    fixture.state("pulls.link.1", NEXT_LINK);
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert!(
        ran.stderr.contains("(page 2): curl: (22)"),
        "{}",
        ran.stderr
    );
}

#[test]
fn an_endless_forgejo_list_exits_1_at_the_page_cap() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", &other_pulls(1));
    fixture.state("pulls.endless", "");
    // A long unit, so the deadline cannot fire before the cap.
    let ran = ship_the_branch(&fixture, &home, "4000");
    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert!(ran.stderr.contains("in 40 pages"), "{}", ran.stderr);
    assert_eq!(list_calls(&fixture).len(), 40);
}

/// A real wait: the deadline under test (2 s, the floor) kills a process.
#[test]
fn slow_forgejo_pages_past_the_deadline_exit_1_naming_the_time() {
    let (fixture, home) = forgejo();
    fixture.state("pulls", &other_pulls(1));
    fixture.state("pulls.endless", "");
    fixture.state("pulls.slow", "1.2");
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert!(ran.stderr.contains("in time"), "{}", ran.stderr);
}

#[test]
fn an_unreadable_head_ref_on_forgejo_exits_1_naming_the_page() {
    for entry in ["{\"number\":1}", "{\"number\":1,\"head\":{\"ref\":null}}"] {
        let (fixture, home) = forgejo();
        fixture.state("pulls", &format!("[{entry}]"));
        let ran = ship_the_branch(&fixture, &home, UNIT_MS);
        assert_eq!(ran.code, 1, "{entry}: {}", ran.stderr);
        assert!(ran.stderr.contains("(page 1)"), "{}", ran.stderr);
        assert!(ran.stderr.contains("head.ref"), "{}", ran.stderr);
    }
}

#[test]
fn a_forgejo_list_response_with_no_header_block_exits_1() {
    let (fixture, home) = forgejo();
    fixture.state("pulls.raw", "[]");
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert!(ran.stderr.contains("header block"), "{}", ran.stderr);
}

#[test]
fn a_tls_failure_of_the_forgejo_list_carries_the_certificate_hint() {
    let (fixture, home) = forgejo();
    fixture.state("pulls.fail", "curl: (60) SSL certificate problem\n");
    let ran = ship_the_branch(&fixture, &home, UNIT_MS);
    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert!(
        ran.stderr.contains("greengate.ship.client-cert"),
        "{}",
        ran.stderr
    );
}

#[test]
fn a_failed_branch_list_call_on_forgejo_stays_exit_1() {
    // No `pulls` state file: the fake curl's `cat` fails, so the call fails.
    let (fixture, home) = forgejo();
    let mut command = fixture.command(&[]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
}

#[test]
fn a_forgejo_aggregate_on_a_later_status_page_holds_the_merge_while_pending() {
    let (fixture, home) = forgejo();
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    fixture.state(
        "checks.2",
        "{\"state\":\"pending\",\"statuses\":[{\"context\":\"PR Validation / CI green (pull_request)\",\"status\":\"pending\",\"updated_at\":\"2026-12-12T10:00:00Z\"}]}",
    );
    let mut command = fixture.command(&["7", "--wait", "0"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(75), "{stderr}");
    assert!(
        stderr.contains("PR Validation / CI green (pull_request)"),
        "{stderr}"
    );
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
    let calls = fixture.calls();
    assert!(calls.iter().any(|c| c.contains("page=2")), "{calls:?}");
}

#[test]
fn a_forgejo_head_whose_status_pages_never_end_is_unreadable_and_never_merges() {
    let (fixture, home) = forgejo();
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    fixture.state("checks.endless", "");
    let mut command = fixture.command(&["7", "--wait", "0"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("read failed"), "{stderr}");
    assert!(
        fixture.calls().iter().any(|c| c.contains("page=2")),
        "{:?}",
        fixture.calls()
    );
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
}

/// What Forgejo answers past the last status page: `null`, never `[]`.
const NULL_STATUS_PAGE: &str = "{\"state\":\"success\",\"statuses\":null}";

#[test]
fn a_null_forgejo_status_page_ends_the_list_and_ship_merges_on_page_one() {
    let (fixture, home) = forgejo();
    assert!(fixture
        .git(&["config", "greengate.ship.forgejo-merge", "on"])
        .status
        .success());
    fixture.state("checks.2", NULL_STATUS_PAGE);
    let mut command = fixture.command(&["7", "--wait", "0"]);
    command.env("HOME", &home);
    let output = command.output().expect("run");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(fixture.merge_calls().len(), 1, "{:?}", fixture.calls());
    let calls = fixture.calls();
    assert!(calls.iter().any(|c| c.contains("page=2")), "{calls:?}");
}

#[test]
fn a_null_forgejo_status_page_ends_the_list_and_ci_wait_judges_page_one() {
    for (status, code) in [("success", 0), ("failure", 10)] {
        let (fixture, home) = forgejo();
        fixture.state(
            "checks",
            &format!("{{\"state\":\"{status}\",\"statuses\":[{{\"context\":\"ci\",\"status\":\"{status}\",\"updated_at\":\"2026-12-12T10:00:00Z\"}}]}}"),
        );
        fixture.state("checks.2", NULL_STATUS_PAGE);
        let mut command = fixture.verb(&["ci", "wait"], &["--pr", "7", "--wait", "0"]);
        command.env("HOME", &home);
        let output = command.output().expect("run");
        assert_eq!(output.status.code(), Some(code), "{status}: {output:?}");
        let calls = fixture.calls();
        assert!(calls.iter().any(|c| c.contains("page=2")), "{calls:?}");
    }
}

// The merge line: the real merge_turn.py against the fixture's bare forge.

const MERGE_TURN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/merge_turn.py");
const LINE_REF: &str = "refs/merge-turn/main";

impl Fixture {
    /// Put the script where the merge-when-green skill installs it.
    fn install_merge_turn(&self) {
        let dir = self.dir.join("home/.claude/skills/merge-when-green");
        std::fs::create_dir_all(&dir).expect("mkdir skill");
        std::fs::copy(MERGE_TURN, dir.join("merge_turn.py")).expect("copy merge_turn.py");
    }

    /// Another clone of the forge, so another owner of a place.
    fn other_worktree(&self) -> PathBuf {
        let other = self.dir.join("other");
        if !other.exists() {
            std::fs::create_dir_all(&other).expect("mkdir other");
            git_at(&other, &["init", "-q"]);
            let forge = self.forge();
            git_at(
                &other,
                &["remote", "add", "origin", forge.to_str().expect("utf8")],
            );
        }
        other
    }

    /// `merge_turn.py <verb>` from `repo`, as a session would run it.
    fn merge_turn(&self, repo: &Path, verb: &str, pr: &str) {
        let mut command = Command::new("python3");
        command
            .arg(MERGE_TURN)
            .args([verb, "--repo", ".", "--base", "main", "--pr", pr])
            .current_dir(repo);
        common::Repo::strip_git_env_impl(&mut command);
        common::sandbox_env(&mut command);
        let rest = std::env::var_os("PATH").unwrap_or_default();
        let path =
            std::env::join_paths(std::iter::once(self.bin()).chain(std::env::split_paths(&rest)))
                .expect("PATH");
        let output = command.env("PATH", path).output().expect("merge_turn.py");
        assert!(output.status.success(), "{verb} {pr}: {output:?}");
    }

    /// #5 takes the turn from another worktree; what that asked is forgotten.
    fn five_holds_the_turn(&self) {
        self.merge_turn(&self.other_worktree(), "take", "5");
        let _ = std::fs::remove_file(self.bin().join("state/calls.log")); // absent when nothing was logged
    }

    fn five_leaves(&self) {
        self.merge_turn(&self.other_worktree(), "leave", "5");
    }

    /// Point the line's ref at a commit with this message.
    fn set_line(&self, message: &str) {
        let forge = self.forge();
        let commit = commit_at(&forge, None, message);
        git_at(&forge, &["update-ref", LINE_REF, &commit]);
    }

    fn line_sha(&self) -> String {
        git_at(
            &self.forge(),
            &["for-each-ref", "--format=%(objectname)", LINE_REF],
        )
    }

    /// The line as the ref holds it; empty when there is no ref.
    fn line(&self) -> String {
        if self.line_sha().is_empty() {
            return String::new();
        }
        git_at(&self.forge(), &["cat-file", "commit", LINE_REF])
    }

    fn in_line(&self, pr: u32) -> bool {
        self.line().contains(&format!("\"pr\":{pr},"))
    }

    fn asked_the_line(&self) -> bool {
        self.calls().iter().any(|c| c.contains("refs/merge-turn/"))
    }

    /// Start `ship` with a "second" of `unit_ms`, its output piped.
    fn spawn_ship(&self, args: &[&str], unit_ms: &str) -> Child {
        self.command(args)
            .env("GREENGATE_SHIP_TIME_UNIT_MS", unit_ms)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn")
    }

    fn wait_until_in_line(&self, pr: u32) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !self.in_line(pr) {
            assert!(Instant::now() < deadline, "#{pr} never joined the line");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A GitHub PR 7 with a green check and the script installed.
fn green_with_merge_turn() -> Fixture {
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.install_merge_turn();
    fixture
}

fn finished(child: Child) -> Ran {
    let output = child.wait_with_output().expect("wait for greengate ship");
    Ran {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn signal_term(child: &Child) {
    let sent = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill");
    assert!(sent.success());
}

#[test]
fn another_pull_requests_turn_holds_the_merge_until_it_passes() {
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let waiting = fixture.ship(&["7", "--wait", "0"]);
    assert_eq!(waiting.code, 75, "stderr: {}", waiting.stderr);
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
    let line = fixture.line();
    assert!(
        line.find("\"pr\":5,").is_some() && line.find("\"pr\":5,") < line.find("\"pr\":7,"),
        "{line}"
    );
    assert!(
        waiting
            .stderr
            .contains("waiting: #5 holds the turn on main")
            && waiting.stderr.contains("within 30 minutes keeps the place"),
        "{}",
        waiting.stderr
    );
    assert_eq!(
        waiting.stderr.lines().last(),
        Some("rerun: greengate ship 7 --wait 0")
    );

    fixture.five_leaves();
    let merged = fixture.ship(&["7"]);
    assert_eq!(merged.code, 0, "stderr: {}", merged.stderr);
    assert_eq!(fixture.merge_calls().len(), 1, "{:?}", fixture.calls());
    assert!(!fixture.in_line(7), "{}", fixture.line());
}

#[test]
fn a_waiting_ship_merges_in_the_same_run_once_the_turn_passes() {
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let child = fixture.spawn_ship(&["7"], "50");
    fixture.wait_until_in_line(7);
    assert!(fixture.merge_calls().is_empty());
    fixture.five_leaves();
    let ran = finished(child);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert_eq!(fixture.merge_calls().len(), 1, "{:?}", fixture.calls());
    assert!(!fixture.in_line(7), "{}", fixture.line());
}

#[test]
fn with_no_ref_on_the_remote_ship_merges_and_creates_none() {
    let fixture = green_with_merge_turn();
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert_eq!(fixture.merge_calls().len(), 1);
    assert_eq!(fixture.line_sha(), "");
}

#[test]
fn a_ref_that_is_not_a_line_is_tried_three_times_then_passed_over() {
    let fixture = green_with_merge_turn();
    fixture.set_line("not a line");
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert!(ran.stderr.contains("(3/3)"), "{}", ran.stderr);
    assert!(
        ran.stderr.contains("going on without the merge line"),
        "{}",
        ran.stderr
    );
    assert!(!ran.stderr.contains("--delete"), "{}", ran.stderr);
    assert_eq!(fixture.merge_calls().len(), 1);
}

#[test]
fn merge_turn_off_merges_without_asking_the_remote() {
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let set = fixture.git(&["config", "greengate.ship.merge-turn", "off"]);
    assert!(set.status.success());
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert!(!fixture.asked_the_line(), "{:?}", fixture.calls());
}

#[test]
fn the_script_is_the_default_path_the_configured_one_or_none() {
    // Nothing installed under the test HOME: no line, whatever the ref says.
    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.five_holds_the_turn();
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert!(!fixture.asked_the_line(), "{:?}", fixture.calls());

    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.five_holds_the_turn();
    let set = fixture.git(&[
        "config",
        "greengate.ship.merge-turn",
        "/no/such/merge_turn.py",
    ]);
    assert!(set.status.success());
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    assert!(
        ran.stderr.contains("names no file: /no/such/merge_turn.py"),
        "{}",
        ran.stderr
    );

    let fixture = Fixture::github(&[("build", "pass")]);
    fixture.five_holds_the_turn();
    let set = fixture.git(&["config", "greengate.ship.merge-turn", MERGE_TURN]);
    assert!(set.status.success());
    let ran = fixture.ship(&["7", "--wait", "0"]);
    assert_eq!(ran.code, 75, "stderr: {}", ran.stderr);

    // `~/` is the HOME of the run.
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let home = fixture.dir.join("home");
    std::fs::rename(
        home.join(".claude/skills/merge-when-green/merge_turn.py"),
        home.join("turn.py"),
    )
    .expect("move the script");
    let set = fixture.git(&["config", "greengate.ship.merge-turn", "~/turn.py"]);
    assert!(set.status.success());
    let ran = fixture.ship(&["7", "--wait", "0"]);
    assert_eq!(ran.code, 75, "stderr: {}", ran.stderr);
}

#[test]
fn a_place_held_by_another_worktree_exits_11_and_is_left_alone() {
    let fixture = green_with_merge_turn();
    fixture.merge_turn(&fixture.other_worktree(), "take", "7");
    let before = fixture.line_sha();
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 11, "stderr: {}", ran.stderr);
    assert!(
        ran.stderr.contains("held by another worktree"),
        "{}",
        ran.stderr
    );
    assert!(
        ran.stderr
            .contains("next: wait for the expiry above, then run `greengate ship 7`"),
        "{}",
        ran.stderr
    );
    assert!(fixture.merge_calls().is_empty());
    assert_eq!(fixture.line_sha(), before);
}

#[test]
fn a_head_behind_with_the_turn_keeps_the_place_only_where_it_is_checked_out() {
    for checked_out in [true, false] {
        let fixture = green_with_merge_turn();
        fixture.set_line("[]");
        fixture.advance_base();
        if checked_out {
            let forge = fixture.forge();
            git_at(
                &fixture.repo,
                &[
                    "fetch",
                    "-q",
                    forge.to_str().expect("utf8"),
                    "refs/pull/7/head",
                ],
            );
            git_at(&fixture.repo, &["checkout", "-q", "--detach", HEAD]);
        }
        let ran = fixture.ship(&["7"]);
        assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
        assert!(fixture.merge_calls().is_empty());
        assert_eq!(fixture.in_line(7), checked_out, "{}", fixture.line());
        assert_eq!(
            ran.stderr.contains("is kept for 30 minutes"),
            checked_out,
            "{}",
            ran.stderr
        );
    }
}

#[test]
fn sigterm_while_waiting_leaves_the_line_and_exits_143() {
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let child = fixture.spawn_ship(&["7"], "100");
    fixture.wait_until_in_line(7);
    signal_term(&child);
    let ran = finished(child);
    assert_eq!(ran.code, 143, "stderr: {}", ran.stderr);
    assert!(fixture.merge_calls().is_empty());
    assert!(!fixture.in_line(7), "{}", fixture.line());
    assert!(ran.stderr.contains("leaving the line"), "{}", ran.stderr);
    assert!(ran.stderr.contains("joins at the back"), "{}", ran.stderr);
    assert_eq!(ran.stderr.lines().last(), Some("rerun: greengate ship 7"));
}

#[test]
fn json_while_waiting_is_one_object_on_stdout() {
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let ran = fixture.ship(&["7", "--wait", "0", "--json"]);
    assert_eq!(ran.code, 75, "stderr: {}", ran.stderr);
    assert_eq!(ran.stdout.lines().count(), 1, "{}", ran.stdout);
    assert!(
        ran.stdout.starts_with('{') && ran.stdout.trim_end().ends_with('}'),
        "{}",
        ran.stdout
    );
}

#[test]
fn a_pull_request_retargeted_while_it_waits_is_not_merged() {
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let child = fixture.spawn_ship(&["7"], "50");
    fixture.wait_until_in_line(7);
    let retargeted = gh_view("OPEN", HEAD).replace("\"main\"", "\"release\"");
    fixture.state("view.last", &retargeted);
    fixture.five_leaves();
    let ran = finished(child);
    assert_eq!(ran.code, 12, "stderr: {}", ran.stderr);
    assert!(
        ran.stderr.contains("base release, was main"),
        "{}",
        ran.stderr
    );
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
    assert!(!fixture.in_line(7), "{}", fixture.line());
}

#[test]
fn a_line_that_turns_unreadable_after_a_wait_ends_75() {
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let child = fixture.spawn_ship(&["7"], "50");
    fixture.wait_until_in_line(7);
    fixture.set_line("not a line");
    let ran = finished(child);
    assert_eq!(ran.code, 75, "stderr: {}", ran.stderr);
    assert!(fixture.merge_calls().is_empty(), "{:?}", fixture.calls());
}

#[test]
fn a_refused_leave_after_the_merge_is_one_line_and_exit_0() {
    let fixture = green_with_merge_turn();
    fixture.set_line("[]");
    fixture.state("turn.refuse", "");
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 0, "stderr: {}", ran.stderr);
    let said = ran
        .stderr
        .lines()
        .filter(|line| line.contains("expires within 30 minutes"))
        .count();
    assert_eq!(said, 1, "{}", ran.stderr);
}

#[test]
fn a_kept_place_is_left_when_a_check_is_red() {
    let fixture = Fixture::github(&[("build", "fail")]);
    fixture.install_merge_turn();
    fixture.merge_turn(&fixture.repo, "take", "7");
    assert!(fixture.in_line(7));
    let ran = fixture.ship(&["7"]);
    assert_eq!(ran.code, 10, "stderr: {}", ran.stderr);
    assert!(!fixture.in_line(7), "{}", fixture.line());
}

/// The take's push ignores SIGTERM and outlasts the cut-off. The script needs
/// about 2 s to kill it, which a 200 ms grace would not give. Real waits: the
/// thing under test is what a process group does when it is cut off.
#[test]
fn a_take_cut_off_during_its_push_leaves_no_git_and_the_ref_unchanged() {
    const SLEEP_S: u64 = 18;
    let fixture = green_with_merge_turn();
    fixture.five_holds_the_turn();
    let before = fixture.line_sha();
    fixture.state("turn.hang", "");
    fixture.state("turn.sleep", &SLEEP_S.to_string());
    let child = fixture
        .command(&["7"])
        .env("GREENGATE_SHIP_TURN_CUT_OFF_MS", "8000")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let pid_file = fixture.bin().join("state/push.pid");
    wait_for(&pid_file, "\n");
    let pushing = Instant::now();
    // A signal waits for the call in flight, so there is no second take.
    signal_term(&child);
    let ran = finished(child);
    assert_eq!(ran.code, 143, "stderr: {}", ran.stderr);
    for name in ["push.pid", "sleep.pid"] {
        let pid = std::fs::read_to_string(fixture.bin().join("state").join(name)).expect(name);
        assert!(!alive(pid.trim()), "{name} survived: {}", ran.stderr);
    }
    let sleep_end = Duration::from_secs(SLEEP_S + 1);
    std::thread::sleep(sleep_end.saturating_sub(pushing.elapsed()));
    assert_eq!(fixture.line_sha(), before, "{}", fixture.line());
}
