#![cfg(unix)]
//! Tree gates at commit time (ADR-0024): they run beside the commit's checks,
//! never decide it, and stamp `tree:<name>` on the commit AND its tree only
//! when they proved exactly the tree being committed.

use crate::common;
use common::Repo;

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) fn trust_and_install(r: &Repo) {
    for verb in ["trust", "init"] {
        let out = crate::common::amont_cmd()
            .arg(verb)
            .current_dir(&r.dir)
            .stdin(Stdio::null())
            .output()
            .expect("amont");
        assert!(
            out.status.success(),
            "amont {verb}: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

fn commit(r: &Repo, msg: &str) -> (bool, String) {
    let out = r.git(&["commit", "-q", "-m", msg]);
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The gate-stamp tokens on `rev` (a commit or a tree).
pub(crate) fn stamped(r: &Repo, rev: &str) -> String {
    let out = r.git(&["notes", "--ref", "greengate-gate", "show", rev]);
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// `amont warm`, in the foreground: fills every cold gate's cache. A commit
/// that finds a gate cold starts a background `warm --worker`, which holds the
/// gate's lock; a foreground warm that meets it skips ("another run holds the
/// cache") and returns with the cache unchanged, so a test reading the
/// namespaces next raced the worker (f452, macOS). Retry until no gate was
/// skipped for the lock: the worker's work is then done, or ours is.
pub(crate) fn warm(r: &Repo) -> String {
    warm_with(r, || {})
}

/// [`warm`], calling `on_skip` after each attempt that met the lock.
fn warm_with(r: &Repo, mut on_skip: impl FnMut()) -> String {
    let until = Instant::now() + Duration::from_secs(120);
    loop {
        let out = crate::common::amont_cmd()
            .arg("warm")
            .current_dir(&r.dir)
            .stdin(Stdio::null())
            .output()
            .expect("amont warm");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !text.contains("another run holds the cache") {
            return text;
        }
        on_skip();
        assert!(
            Instant::now() < until,
            "a background warm kept the cache lock for 120 s: {text}"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The namespace directories of `gate` under `$GIT_DIR/greengate-cache`.
pub(crate) fn namespaces(r: &Repo, gate: &str) -> Vec<String> {
    let dir = r.dir.join(".git").join("greengate-cache").join(gate);
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|es| {
            es.filter_map(Result::ok)
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// A workflow with one step per `(name, command)`, each skipped on its gate —
/// what `pre-commit-tree-parity` requires before any tree gate may attest.
pub(crate) fn workflow(gates: &[(&str, &str)]) -> String {
    let mut w = String::from(
        "name: ci\njobs:\n  lint:\n    steps:\n      - id: attest\n        uses: greenharness/greensummit@v2\n",
    );
    for (name, command) in gates {
        w.push_str(&format!(
            "      - if: ${{{{ !contains(fromJSON(steps.attest.outputs.gates || '[]'), 'tree-{name}') }}}}\n        run: '{command}'\n"
        ));
    }
    w
}

/// The verdict must be in before the commit is: for a test whose subject is
/// what a gate says or proves, not the slack. The default slack (2 s, 0.5 s on
/// the test clock) lost to a gate a loaded host started late: the verdict
/// lines the test asserts read "still running when the commit was ready"
/// instead (f306). The slack caps the wait and adds none: `finish` returns
/// once every gate is done, and a hung gate is still cancelled at 15 s
/// real time.
fn verdict_in_before_commit(r: &Repo) {
    r.git(&["config", "greengate.treeLintSlack", "60"]);
}

/// A repository declaring the tree gate `name` running `command` (tool
/// `tool`), with the matching CI step, trusted, hooks on, tree lint on, and
/// `a.txt` staged.
fn repo_with(name: &str, tool: &str, command: &str) -> Repo {
    let r = Repo::new();
    r.stage(
        "greengate.conf",
        &crate::common::maintenance(format!("tree {name} {tool} * attest {command}\n")),
    );
    r.stage(".forgejo/workflows/ci.yaml", &workflow(&[(name, command)]));
    r.commit("chore: tree gates");
    trust_and_install(&r);
    r.git(&["config", "greengate.treeLint", "true"]);
    r.stage("a.txt", "hello\n");
    r
}

/// A check script that waits, bounded at 60 s, until the shell condition
/// `ready` holds. On expiry it says what it waited for and fails, so the
/// commit's output names the cause.
fn await_in_check(ready: &str, what: &str) -> String {
    format!(
        "i=0\nuntil {ready}; do\n  if [ $i -ge 600 ]; then echo 'suite.sh: waited 60 s for {what}'; exit 1; fi\n  sleep 0.1; i=$((i+1))\ndone\n"
    )
}

/// A repository whose `suite` check covers the tree gate `slowish` on *.txt
/// commits: a 1 s slack, a gate of 2 s, a cover of 6 s after the gate (all on
/// the scaled clock), warm.
///
/// The check awaits the gate instead of racing it: `gate.sh` records its pid,
/// and `suite.sh` waits for that process to be gone (amont has reaped it)
/// before its own 6 s, so the slack never starts while the gate still runs.
fn covered_repo() -> Repo {
    let r = Repo::new();
    r.stage(
        "gate.sh",
        &format!("echo $$ > .git/gate.pid\nsleep {}\n", common::secs(2.0)),
    );
    let mut suite = await_in_check(
        "[ -s .git/gate.pid ] && ! kill -0 \"$(cat .git/gate.pid)\" 2>/dev/null",
        "the gate to start and exit (was slowish skipped?)",
    );
    suite.push_str(&format!("rm .git/gate.pid\nsleep {}\n", common::secs(6.0)));
    r.stage("suite.sh", &suite);
    r.stage(
        "amont.conf",
        &crate::common::maintenance(
            "pre-commit  suite  *.txt  block  sh suite.sh\ntree slowish ruff * attest sh gate.sh\n",
        ),
    );
    r.stage(
        ".forgejo/workflows/ci.yaml",
        &workflow(&[("slowish", "sh gate.sh")]),
    );
    r.commit("chore: gates");
    trust_and_install(&r);
    r.git(&["config", "greengate.treeLint", "true"]);
    r.git(&["config", "greengate.treeLintSlack", "1"]);
    warm(&r);
    forget_gate_pid(&r);
    r
}

/// Drop the pid left by a gate run no check awaited (`warm`, a docs commit), so
/// that an earlier run's dead process never ends the next check's wait.
fn forget_gate_pid(r: &Repo) {
    match std::fs::remove_file(r.dir.join(".git/gate.pid")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!("gate.pid: {e}"),
        _ => {}
    }
}

#[test]
fn a_failing_tree_gate_never_blocks_and_never_stamps() {
    let r = repo_with("bad", "ruff", "./bad.sh");
    common::fixture_exec(
        &r.dir.join("bad.sh"),
        "#!/bin/sh\necho '3 problems'\nexit 1\n",
    );
    r.git(&["add", "bad.sh"]);
    r.git(&["update-index", "--chmod=+x", "bad.sh"]);
    // The verdict must be in before the commit is: this test is about what
    // a failing gate says, not about the slack, which has its own test.
    r.git(&["config", "greengate.treeLintSlack", "60"]);
    let warmed = warm(&r);
    let (ok, out) = commit(&r, "feat: a");
    assert!(
        ok,
        "the commit is judged by its checks, not by a tree gate: {out}"
    );
    assert!(
        out.contains("tree lint not proven — CI will lint:\n    bad — 3 problems"),
        "warm said: {warmed}\ncommit said: {out}"
    );
    assert!(!stamped(&r, "HEAD").contains("tree:bad"), "{out}");
}

#[test]
fn an_untracked_file_withholds_the_proof() {
    let r = repo_with("ok", "ruff", "true");
    r.write("stray.py", "import os\n");
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    assert!(
        out.contains("an untracked file is present (stray.py)"),
        "{out}"
    );
    assert!(!stamped(&r, "HEAD").contains("tree:ok"), "{out}");
}

#[test]
fn partial_staging_withholds_the_proof() {
    let r = repo_with("ok", "ruff", "true");
    r.write("a.txt", "hello, but not what is staged\n");
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    assert!(out.contains("unstaged edits"), "{out}");
    assert!(!stamped(&r, "HEAD").contains("tree:ok"), "{out}");
}

#[test]
fn an_ignored_module_outside_the_allow_list_withholds_the_proof() {
    let r = repo_with("ok", "ruff", "true");
    r.stage(".gitignore", "gen/\n");
    r.write("gen/types.py", "X = 1\n");
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    assert!(out.contains("an ignored file outside"), "{out}");
    assert!(!stamped(&r, "HEAD").contains("tree:ok"), "{out}");

    // Declared as a reproducible output, it no longer stands in the way.
    r.git(&["config", "greengate.snapshotPrepareOutputs", "gen/"]);
    verdict_in_before_commit(&r);
    warm(&r);
    r.stage("b.txt", "b\n");
    let (ok, out) = commit(&r, "feat: b");
    assert!(ok, "{out}");
    assert!(stamped(&r, "HEAD").contains("tree:ok"), "{out}");
}

#[test]
fn a_slow_tree_gate_is_cancelled_at_the_slack_and_never_stamps() {
    // Fast while warming, slow at commit: the switch is an ignored file under
    // node_modules/, which the allow-list admits by default. The gate would
    // sleep 300 s; a commit well under that was not made to wait for it. The
    // bound is loose on purpose: a loaded machine slows every hook, and only
    // a commit that waited for the gate can reach 300 s.
    //
    // The slack starts when the commit's checks end, so the `suite` check ends
    // only once slow.sh has written its child's pid: the gate is never
    // cancelled before it has a child, however late a loaded host starts it.
    let r = Repo::new();
    r.stage(
        "greengate.conf",
        &crate::common::maintenance(
            "pre-commit  suite  *.txt  block  sh suite.sh\ntree slow pyright * attest sh slow.sh\n",
        ),
    );
    r.stage(
        ".forgejo/workflows/ci.yaml",
        &workflow(&[("slow", "sh slow.sh")]),
    );
    r.stage(
        "suite.sh",
        &await_in_check(
            "[ -s node_modules/slow.pid ]",
            "the gate to write node_modules/slow.pid",
        ),
    );
    r.stage(
        "slow.sh",
        "#!/bin/sh\nif [ -e node_modules/slow ]; then sleep 300 & echo $! > node_modules/slow.pid; wait; fi\nexit 0\n",
    );
    r.commit("chore: tree gates");
    trust_and_install(&r);
    r.git(&["config", "greengate.treeLint", "true"]);
    r.stage("a.txt", "hello\n");
    r.git(&["config", "greengate.treeLintSlack", "10"]);
    r.stage(".gitignore", "node_modules/\n");
    warm(&r);
    r.write("node_modules/slow", "");
    let started = Instant::now();
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    assert!(
        started.elapsed() < Duration::from_secs(200),
        "the commit waited for the tree gate: {:?}\n{out}",
        started.elapsed()
    );
    assert!(
        out.contains("slow — still running when the commit was ready"),
        "{out}"
    );
    assert!(!stamped(&r, "HEAD").contains("tree:slow"), "{out}");
    // Cancelled means gone: THIS gate's child does not outlive the commit.
    let pid = std::fs::read_to_string(r.dir.join("node_modules/slow.pid"))
        .expect("the gate recorded its child")
        .trim()
        .to_string();
    // Running, not merely listed: the killed child is an orphan, and until
    // init reaps it (late on a loaded host) `kill -0` still answers for the
    // zombie, while the product's group check already reads the group as gone.
    let stat = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid])
        .output()
        .expect("ps");
    // A vanished pid exits non-zero and says nothing: only stderr tells a
    // `ps` that could not answer from one that found nothing.
    assert!(
        stat.stderr.is_empty(),
        "ps: {}",
        String::from_utf8_lossy(&stat.stderr)
    );
    let stat = String::from_utf8_lossy(&stat.stdout).trim().to_string();
    assert!(
        stat.is_empty() || stat.starts_with('Z'),
        "the gate's child {pid} outlived the commit: {stat}"
    );
}

/// A foreground `warm` that meets a background worker holding the gate's lock
/// waits for it, and returns with the cache warm (f452). Without the retry it
/// returned at the first "another run holds the cache" skip, and a test that
/// read the namespaces next saw the old one. The gate holds the lock until the
/// foreground warm has been seen to skip (`on_skip` writes `release`), so the
/// contention does not depend on the host's speed; the gate's own wait is
/// bounded at 60 s.
#[test]
fn a_warm_waits_for_the_worker_that_holds_the_lock() {
    let r = repo_with("slow", "pyright", "sh slow.sh");
    r.stage(
        "slow.sh",
        "#!/bin/sh\ntouch started.marker; i=0\nwhile [ ! -e release ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done\n",
    );
    r.stage(".gitignore", "started.marker\nrelease\n");
    r.commit("chore: a slow gate");
    let mut worker = crate::common::amont_cmd()
        .arg("warm")
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("amont warm");
    let marker = r.dir.join("started.marker");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !marker.exists() {
        assert!(Instant::now() < deadline, "the gate never started");
        assert!(
            worker.try_wait().expect("try_wait").is_none(),
            "the worker exited before the gate started"
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    // The lock is held until the first skip is seen, then released.
    let mut skips = 0;
    let out = warm_with(&r, || {
        skips += 1;
        std::fs::write(r.dir.join("release"), "").expect("release");
    });
    let warmed = namespaces(&r, "slow").iter().any(|ns| {
        r.dir
            .join(".git/greengate-cache/slow")
            .join(ns)
            .join(".complete")
            .exists()
    });
    assert!(warmed, "no namespace was completed");
    let reaped = worker.wait().expect("wait for the worker");
    assert!(reaped.success(), "the worker failed: {reaped:?}");
    assert!(skips >= 1, "the foreground warm never met the lock: {out}");
    // "already warm" when the worker finished first; "warm (" when it released
    // the lock between the foreground's is_warm and try_lock. A skip matches
    // neither, so the test still fails without the retry.
    assert!(
        out.contains(": already warm") || out.contains(": warm ("),
        "{out}"
    );
}

/// amont killed mid-gate takes the gate down with it (amont#302).
///
/// A tree gate runs in its OWN process group, so a signal sent to amont —
/// `kill <pid>`, a tool's timeout, the group of the `git push` that ran it —
/// never reaches it. Fifteen `uv run pyright` groups from killed pushes were
/// found alive 3 hours to 3 days later, re-parented to init. The gate here
/// forks a 300 s sleeper and records its pid; amont alone gets SIGTERM.
#[test]
fn a_killed_amont_leaves_no_gate_running() {
    use std::os::unix::process::ExitStatusExt;

    let r = repo_with("slow", "pyright", "sh slow.sh");
    r.stage(
        "slow.sh",
        "#!/bin/sh\nsleep 300 & echo $! > slow.pid; wait\n",
    );
    r.stage(".gitignore", "slow.pid\n");
    r.commit("chore: a slow gate");
    let mut amont = crate::common::amont_cmd()
        .arg("warm")
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("amont warm");

    let pid_file = r.dir.join("slow.pid");
    let deadline = Instant::now() + Duration::from_secs(30);
    let pid = loop {
        if let Some(p) = std::fs::read_to_string(&pid_file)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        {
            break p;
        }
        assert!(Instant::now() < deadline, "the gate never started");
        assert!(
            amont.try_wait().expect("try_wait").is_none(),
            "amont exited before the gate started"
        );
        std::thread::sleep(Duration::from_millis(20));
    };

    let sent = Command::new("kill")
        .args(["-TERM", &amont.id().to_string()])
        .status()
        .expect("kill -TERM");
    assert!(sent.success());
    let status = amont.wait().expect("wait amont");
    assert_eq!(
        status.signal(),
        Some(15),
        "amont must still die BY the signal: {status:?}"
    );

    // TERM, a grace, then KILL: give the reap a moment, never 300 s.
    let alive = || {
        Command::new("kill")
            .args(["-0", &pid])
            .stderr(Stdio::null())
            .status()
            .expect("kill -0")
            .success()
    };
    let until = Instant::now() + Duration::from_secs(5);
    while alive() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    let survivor = alive();
    if survivor {
        let _ = Command::new("kill").args(["-KILL", &pid]).status();
    }
    assert!(!survivor, "the gate's child {pid} outlived a killed amont");
}

#[test]
fn quiet_still_says_a_gate_is_cold() {
    // `auto` is quiet here: the harness captures output, nobody is watching.
    let r = repo_with("ok", "ruff", "true");
    r.git(&["config", "greengate.quiet", "auto"]);
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    assert!(
        out.contains("tree lint cold: ok — warming ($GIT_DIR/greengate-warm.log)"),
        "{out}"
    );
}

/// A bare remote, a signing key, and `greengate.attest` on. Returns the remote.
fn attesting(r: &Repo) -> std::path::PathBuf {
    let remote = r.dir.join("..").join(format!(
        "{}-remote.git",
        r.dir.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&remote);
    let ok = Command::new("git")
        .args(["init", "-q", "--bare", "--template="])
        .arg(&remote)
        .status()
        .expect("git init")
        .success();
    assert!(ok);
    let key = r.dir.join(".git").join("attest-key");
    let ok = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", "t@example.org", "-f"])
        .arg(&key)
        .status()
        .expect("ssh-keygen")
        .success();
    assert!(ok);
    r.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    r.git(&["config", "greengate.attest", "true"]);
    r.git(&["config", "greengate.attestKey", key.to_str().unwrap()]);
    remote
}

/// Push HEAD to a feature branch; what the hooks said.
fn push(r: &Repo) -> String {
    let out = r.git(&["push", "-q", "origin", "HEAD:refs/heads/feat/tree"]);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn remote_note(remote: &std::path::Path, commit: &str) -> String {
    let out = Command::new("git")
        .arg("--git-dir")
        .arg(remote)
        .args(["notes", "--ref", "greensummit", "show", commit])
        .output()
        .expect("git notes");
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn a_proven_tree_is_attested_on_push() {
    let r = repo_with("ok", "ruff", "true");
    // Proving the tree is what is attested; how long the commit waits for
    // the proof is the slack's own test.
    r.git(&["config", "greengate.treeLintSlack", "60"]);
    let remote = attesting(&r);
    warm(&r);
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    let pushed = push(&r);
    let head = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    let note = remote_note(&remote, &head);
    let gates = note.lines().find(|l| l.starts_with("gates ")).unwrap_or("");
    assert!(
        gates.split_whitespace().any(|g| g == "tree-ok"),
        "note: {note}\npush said: {pushed}"
    );
}

#[test]
fn an_unproven_tree_is_not_attested_and_says_so() {
    let r = repo_with("ok", "ruff", "true");
    let remote = attesting(&r);
    // --no-verify: no hook ran, so no tree gate proved anything.
    let out = r.git(&["commit", "-q", "--no-verify", "-m", "feat: a"]);
    assert!(out.status.success());
    let pushed = push(&r);
    assert!(
        pushed.contains("lint not attested (cold or changed tree): ok — CI will lint"),
        "{pushed}"
    );
    let head = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    assert!(!remote_note(&remote, &head).contains("tree-ok"), "{pushed}");
}

/// `amont rehearse --wait`, as the rehearsal tests run it.
fn rehearse_wait(r: &Repo) -> String {
    let mut cmd = crate::common::amont_cmd();
    cmd.args(["rehearse", "--wait"])
        .current_dir(&r.dir)
        .stdin(Stdio::null());
    Repo::strip_git_env_impl(&mut cmd);
    cmd.env("GIT_CONFIG_GLOBAL", r.dir.join("fake-gitconfig"));
    let out = cmd.output().expect("amont rehearse");
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// A feature branch whose tip carries NO commit-time proof (`--no-verify`),
/// with an upstream the rehearsal can push against.
fn unproven_branch(name: &str, tool: &str, command: &str) -> Repo {
    let r = repo_with(name, tool, command);
    let base = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    r.git(&["checkout", "-q", "--no-track", "-b", "feat/x"]);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    let out = r.git(&["commit", "-q", "--no-verify", "-m", "feat: a"]);
    assert!(out.status.success());
    r
}

#[test]
fn a_rehearsal_proves_a_lint_only_push_on_its_tree() {
    let r = unproven_branch("ok", "ruff", "true");
    assert!(!stamped(&r, "HEAD^{tree}").contains("tree:ok"));
    let out = rehearse_wait(&r);
    assert!(out.contains("tree lint proven: ok"), "{out}");
    assert!(stamped(&r, "HEAD^{tree}").contains("tree:ok"), "{out}");
    // Lint was all there was: the rehearsal is over, passed, with no step.
    let state = std::fs::read_to_string(r.dir.join(".git/greengate-rehearsal")).unwrap_or_default();
    assert!(state.contains("phase=passed"), "{state}");
    assert!(!state.contains("step="), "{state}");
}

#[test]
fn a_prepare_that_writes_an_allowed_output_still_proves() {
    let r = unproven_branch("ok", "ruff", "true");
    r.stage(".gitignore", ".venv/\n");
    let out = r.git(&["commit", "-q", "--no-verify", "-m", "chore: ignore .venv"]);
    assert!(out.status.success());
    r.git(&[
        "config",
        "greengate.snapshotPrepare",
        "mkdir -p .venv && touch .venv/marker",
    ]);
    let out = rehearse_wait(&r);
    assert!(stamped(&r, "HEAD^{tree}").contains("tree:ok"), "{out}");
}

#[test]
fn a_prepare_that_writes_an_ignored_module_cannot_forge_the_tree() {
    let r = unproven_branch("ok", "ruff", "true");
    r.stage(".gitignore", "gen/\n");
    let out = r.git(&["commit", "-q", "--no-verify", "-m", "chore: ignore gen"]);
    assert!(out.status.success());
    r.git(&[
        "config",
        "greengate.snapshotPrepare",
        "mkdir -p gen && touch gen/m.py",
    ]);
    let out = rehearse_wait(&r);
    assert!(
        out.contains("tree lint not proven in the snapshot: an ignored file outside"),
        "{out}"
    );
    assert!(!stamped(&r, "HEAD^{tree}").contains("tree:ok"), "{out}");
}

#[test]
fn a_prepare_that_edits_tracked_content_cannot_forge_the_tree() {
    let r = unproven_branch("ok", "ruff", "true");
    r.git(&[
        "config",
        "greengate.snapshotPrepare",
        "echo changed >> a.txt",
    ]);
    let out = rehearse_wait(&r);
    assert!(
        out.contains("snapshotPrepare changed tracked content"),
        "{out}"
    );
    assert!(!stamped(&r, "HEAD^{tree}").contains("tree:ok"), "{out}");
}

/// The `run` evidence lines for `tree-<gate>` on `rev`'s gate note.
pub(crate) fn evidence(r: &Repo, rev: &str, gate: &str) -> Vec<String> {
    stamped(r, rev)
        .lines()
        .filter(|l| l.starts_with("run ") && l.split_whitespace().nth(2) == Some(gate))
        .map(|l| l.split_whitespace().nth(3).unwrap_or("").to_string())
        .collect()
}

/// Fresh start: the gate's time is known (it outlasts the slack), the
/// covering check's is not. Unknown cover means run — and learn — never skip.
///
/// The gate learns its time on a commit that waits for it, so the recorded
/// time is its full run, above the 1 s slack: cover counted as nothing would
/// skip it. The covering check outlasts the gate by waiting for it, not by a
/// margin a loaded host can eat.
#[test]
fn an_unmeasured_covering_check_counts_as_cover() {
    let r = covered_repo();
    // Teach the gate its time on a docs commit (no cover), letting it finish.
    verdict_in_before_commit(&r);
    r.stage("notes.md", "n\n");
    let (ok, out) = commit(&r, "docs: n");
    assert!(ok, "{out}");
    assert!(stamped(&r, "HEAD").contains("tree:slowish"), "{out}");
    r.git(&["config", "greengate.treeLintSlack", "1"]);
    forget_gate_pid(&r);
    // Now a covered commit, the suite never measured before.
    r.stage("a.txt", "a\n");
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    assert!(stamped(&r, "HEAD").contains("tree:slowish"), "{out}");
}

#[test]
fn a_gate_runs_behind_a_long_check_and_is_skipped_when_nothing_covers_it() {
    // A declared commit check on *.txt — the cover — that lasts until the tree
    // gate is gone and 6 s more, and a gate that takes ~2 s, with a 1 s slack.
    // A fixed cover raced the gate's start: a loaded host starting it late read
    // "still running when the commit was ready", unstamped (f198, f499).
    let r = covered_repo();

    // Covered: the suite runs, the gate hides behind it and is proven.
    r.stage("a.txt", "a\n");
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    assert!(stamped(&r, "HEAD").contains("tree:slowish"), "{out}");
    r.stage("b.txt", "b\n");
    let (ok, out) = commit(&r, "feat: b");
    assert!(ok, "{out}");
    assert!(
        stamped(&r, "HEAD").contains("tree:slowish"),
        "covered again: {out}"
    );

    // Uncovered: a docs-only commit leaves 1 s; the gate needs ~2 s.
    r.stage("notes.md", "n\n");
    let started = Instant::now();
    let (ok, out) = commit(&r, "docs: n");
    assert!(ok, "{out}");
    assert!(out.contains("    slowish — skipped: needs ~"), "{out}");
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "a skipped gate cost time: {:?}",
        started.elapsed()
    );
    assert_eq!(
        evidence(&r, "HEAD^{tree}", "tree-slowish"),
        vec!["slow"],
        "{out}"
    );

    // Regression: the docs commit's instant "pass" of the unscoped suite must
    // not overwrite its real duration — the next covered commit is proven.
    r.stage("c.txt", "c\n");
    let (ok, out) = commit(&r, "feat: c");
    assert!(ok, "{out}");
    assert!(
        stamped(&r, "HEAD").contains("tree:slowish"),
        "still covered: {out}"
    );
}

/// Regression: the version probe ran in the hook's main thread, unbounded,
/// before the commit's checks even started — and pyright's wrapper may reach
/// the network. A probe that hangs must cost the commit nothing.
#[test]
fn a_hanging_version_probe_never_delays_the_commit() {
    let r = repo_with("pr", "pyright", "true");
    r.git(&["config", "greengate.treeLintSlack", "1"]);
    let bin = r.dir.join(".git").join("fake-bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake = bin.join("pyright");
    common::fixture_exec(&fake, "#!/bin/sh\nsleep 301\necho pyright 1.1.400\n");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let started = Instant::now();
    let mut cmd = Command::new("git");
    cmd.args(["commit", "-q", "-m", "feat: a"])
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .env("PATH", &path);
    Repo::strip_git_env_impl(&mut cmd);
    let out = cmd.output().expect("git commit");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{said}");
    assert!(
        started.elapsed() < Duration::from_secs(200),
        "the commit waited for a version probe: {:?}\n{said}",
        started.elapsed()
    );
    assert!(
        said.contains("its tool's version could not be read in time"),
        "{said}"
    );
    assert!(!stamped(&r, "HEAD").contains("tree:pr"), "{said}");
}

/// A reword keeps the tree, so the commit-time proof on the tree note still
/// attests the push.
#[test]
fn a_reword_keeps_the_tree_proof() {
    let r = repo_with("ok", "ruff", "true");
    let remote = attesting(&r);
    verdict_in_before_commit(&r);
    warm(&r);
    let (ok, out) = commit(&r, "feat: a");
    assert!(ok, "{out}");
    let out = r.git(&[
        "commit",
        "-q",
        "--amend",
        "--no-verify",
        "-m",
        "feat: reworded",
    ]);
    assert!(out.status.success());
    assert!(
        !stamped(&r, "HEAD").contains("tree:ok"),
        "the new commit has no note of its own"
    );
    push(&r);
    let head = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string();
    let note = remote_note(&remote, &head);
    let gates = note.lines().find(|l| l.starts_with("gates ")).unwrap_or("");
    assert!(gates.split_whitespace().any(|g| g == "tree-ok"), "{note}");
}

#[test]
fn a_prepare_that_writes_an_untracked_module_cannot_forge_the_tree() {
    let r = unproven_branch("ok", "ruff", "true");
    r.git(&[
        "config",
        "greengate.snapshotPrepare",
        "touch generated_mod.py",
    ]);
    let out = rehearse_wait(&r);
    assert!(
        out.contains("tree lint not proven in the snapshot: an untracked file is present"),
        "{out}"
    );
    assert!(!stamped(&r, "HEAD^{tree}").contains("tree:ok"), "{out}");
}

/// The gates lint the working tree the hold made the index; if it moves
/// while they run, the proof is about another tree.
#[test]
fn a_tree_that_moves_during_the_run_is_withheld() {
    let r = repo_with("mover", "ruff", "sh mover.sh");
    r.stage(
        "mover.sh",
        "#!/bin/sh\n[ -e node_modules/move ] && echo moved >> a.txt\nexit 0\n",
    );
    r.stage(".gitignore", "node_modules/\n");
    verdict_in_before_commit(&r);
    warm(&r);
    r.write("node_modules/move", "");
    r.stage("b.txt", "b\n");
    let (ok, out) = commit(&r, "feat: b");
    assert!(ok, "{out}");
    assert!(out.contains("mover — the tree moved while it ran"), "{out}");
    assert!(!stamped(&r, "HEAD").contains("tree:mover"), "{out}");
}

/// The push waits for a same-tree lint rehearsal at most `greengate.treeLintWait`,
/// ONE deadline from pre-push start, then says lint is not attested.
#[test]
fn the_push_waits_for_a_lint_rehearsal_at_most_tree_lint_wait() {
    let r = unproven_branch("sleepy", "ruff", "sleep 120");
    attesting(&r);
    r.git(&["config", "greengate.treeLintWait", "3"]);
    // Start the rehearsal in the background, and wait until it is linting.
    let mut cmd = crate::common::amont_cmd();
    cmd.arg("rehearse").current_dir(&r.dir).stdin(Stdio::null());
    Repo::strip_git_env_impl(&mut cmd);
    cmd.env("GIT_CONFIG_GLOBAL", r.dir.join("fake-gitconfig"));
    assert!(cmd.output().expect("amont rehearse").status.success());
    let until = Instant::now() + Duration::from_secs(30);
    let linting = || {
        let mut c = crate::common::amont_cmd();
        c.args(["rehearse", "--status"])
            .current_dir(&r.dir)
            .stdin(Stdio::null());
        Repo::strip_git_env_impl(&mut c);
        String::from_utf8_lossy(&c.output().unwrap().stdout).contains("tree lint")
    };
    while !linting() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(linting(), "the rehearsal never reached its tree-lint step");
    let started = Instant::now();
    let pushed = push(&r);
    assert!(
        started.elapsed() < Duration::from_secs(100),
        "the push waited past greengate.treeLintWait: {:?}\n{pushed}",
        started.elapsed()
    );
    // Semantic, not the clock alone: the general test-gate wait never ran.
    assert!(!pushed.contains("waiting up to"), "{pushed}");
    assert!(
        pushed.contains("lint not attested (cold or changed tree): sleepy"),
        "{pushed}"
    );
    // Leave nothing behind: stop the rehearsal and its sleeping gate.
    let mut stop = crate::common::amont_cmd();
    stop.args(["rehearse", "--stop"])
        .current_dir(&r.dir)
        .stdin(Stdio::null());
    Repo::strip_git_env_impl(&mut stop);
    let _ = stop.output();
}

/// `greengate.unstampedPush refuse` governs push CHECKS; tree gates are not
/// push checks, so an unproven one never blocks a push.
#[test]
fn unstamped_push_refuse_never_blocks_on_a_tree_gate() {
    let r = unproven_branch("ok", "ruff", "true");
    attesting(&r);
    r.git(&["config", "greengate.unstampedPush", "refuse"]);
    let pushed = push(&r);
    assert!(
        pushed.contains("lint not attested (cold or changed tree): ok"),
        "{pushed}"
    );
}

/// What the tree gates say fits 80 columns, colours off: the cold line, the
/// header and every per-gate line (with a tool summary far past 80), and the
/// push's line.
#[test]
fn tree_lint_lines_fit_eighty_columns() {
    let r = repo_with("eslint", "ruff", "sh fail.sh");
    r.stage(
        "fail.sh",
        "#!/bin/sh\necho '12 problems (12 errors, 0 warnings) in app/routes/very/long/path/to/a/component/that/goes/on.tsx'\nexit 1\n",
    );
    attesting(&r);
    verdict_in_before_commit(&r);
    let no_color = |args: &[&str]| {
        let mut cmd = Command::new("git");
        cmd.args(args)
            .current_dir(&r.dir)
            .stdin(Stdio::null())
            .env("NO_COLOR", "1");
        Repo::strip_git_env_impl(&mut cmd);
        let out = cmd.output().expect("git");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{said}");
        said
    };
    let mut lines: Vec<String> = Vec::new();
    let mut keep = |said: &str| {
        let mut after_header = false;
        for l in said.lines() {
            if l.contains("tree lint") || l.contains("lint not attested") {
                lines.push(l.to_string());
                after_header = l.ends_with("CI will lint:");
            } else if after_header && l.starts_with("    ") {
                lines.push(l.to_string());
            } else {
                after_header = false;
            }
        }
    };
    // Cold, then warm and failing.
    r.stage("f0.txt", "x\n");
    keep(&no_color(&["commit", "-q", "-m", "feat: cold"]));
    warm(&r);
    r.stage("f1.txt", "x\n");
    keep(&no_color(&["commit", "-q", "-m", "feat: failing"]));
    keep(&no_color(&[
        "push",
        "-q",
        "origin",
        "HEAD:refs/heads/feat/tree",
    ]));
    assert!(
        lines.iter().any(|l| l.contains("tree lint cold")),
        "no cold line: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("    eslint — 12 problems")),
        "no per-gate line: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains("lint not attested")),
        "no push line: {lines:?}"
    );
    for l in &lines {
        assert!(!l.contains('\u{1b}'), "colour with NO_COLOR: {l:?}");
        assert!(
            l.chars().count() <= 80,
            "{} columns: {l}",
            l.chars().count()
        );
    }
}
