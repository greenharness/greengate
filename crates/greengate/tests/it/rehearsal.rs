//! Background rehearsal: the push gate runs on a snapshot of HEAD, off the
//! commit path and off the wire, and the push that follows finds the stamp.
//!
//! Same fixture shape as `push_stamps.rs` — a declared pre-push gate that
//! appends to a log — except the log lives at an ABSOLUTE path baked into the
//! script: the gate runs inside a throwaway worktree, and a relative log
//! would be written there and vanish with it.
//!
//! A rehearsal on the person's path (`--wait` on a snapshot, one that fails,
//! one with nothing to run) is a step of `flows/push.rs`. What stays here is
//! the background worker and its clocks, and the snapshot's preparation.

// The detached worker is Unix-only (see `rehearsal::spawn_detached`); the
// tests that watch it run are too, and the helpers only they use go quiet.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

use crate::common;
use common::{missing, Repo};

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Drive the pre-push DISPATCHER over one ref line, capturing output.
fn push_out(r: &Repo, from: &str, to: &str) -> (i32, String) {
    let line = format!("refs/heads/feat/x {to} refs/heads/feat/x {from}\n");
    let mut child = crate::common::amont_cmd()
        .arg("--hooks-dir")
        .arg(r.path(".git/hooks"))
        .arg("pre-push")
        .current_dir(&r.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(line.as_bytes())
        .unwrap();
    let out = child.wait_with_output().expect("wait");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// `amont rehearse …` from the repo, the way a person or the agent types it.
fn rehearse(r: &Repo, flags: &[&str]) -> (i32, String) {
    let mut cmd = crate::common::amont_cmd();
    cmd.arg("rehearse")
        .args(flags)
        .current_dir(&r.dir)
        .stdin(Stdio::null());
    Repo::strip_git_env_impl(&mut cmd);
    cmd.env("GIT_CONFIG_GLOBAL", r.dir.join("fake-gitconfig"));
    let out = cmd.output().expect("run amont rehearse");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn head(r: &Repo) -> String {
    String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string()
}

fn trust_and_install(r: &Repo) {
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

fn runs(r: &Repo) -> usize {
    std::fs::read_to_string(r.dir.join("gate.log"))
        .map(|s| s.len())
        .unwrap_or(0)
}

fn note(r: &Repo, rev: &str) -> String {
    String::from_utf8_lossy(
        &r.git(&["notes", "--ref", "greengate-gate", "show", rev])
            .stdout,
    )
    .to_string()
}

fn state(r: &Repo) -> String {
    std::fs::read_to_string(r.dir.join(".git/greengate-rehearsal")).unwrap_or_default()
}

fn log(r: &Repo) -> String {
    std::fs::read_to_string(r.dir.join(".git/greengate-rehearsal.log")).unwrap_or_default()
}

/// Wait for the state file to satisfy `pred`, or fail loudly.
fn wait_state(r: &Repo, what: &str, pred: impl Fn(&str) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if pred(&state(r)) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "waited 30s for {what}\nstate:\n{}\nlog:\n{}",
            state(r),
            log(r)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Registered worktrees — the primary plus any snapshot left behind.
fn worktrees(r: &Repo) -> usize {
    String::from_utf8_lossy(&r.git(&["worktree", "list", "--porcelain"]).stdout)
        .lines()
        .filter(|l| l.starts_with("worktree "))
        .count()
}

/// A gate script that appends one byte to the repo's `gate.log` — at its
/// absolute path — after `body` has run.
fn gate_js(r: &Repo, body: &str) -> String {
    let log = r.dir.join("gate.log").display().to_string();
    format!("const fs=require('fs');\n{body}\nfs.appendFileSync({log:?},'x');\n")
}

/// A repo on `feat/x` with ONE declared pre-push gate (no commit-time twin),
/// `origin/main` at the base, and one committed `.txt` in the gate's scope.
/// The gate FAILS when `a.txt` — in its own cwd — says `broken`, which is
/// how the tests tell a snapshot run from a working-tree run — and when it
/// inherits `GREENGATE_REHEARSAL`: a suite must never learn it is a rehearsal,
/// or a suite that itself drives git hooks (amont's own does) skips checks.
fn gated_repo(body: &str) -> (Repo, String) {
    let r = Repo::new();
    let script = gate_js(
        &r,
        &format!(
            "if (fs.readFileSync('a.txt','utf8').includes('broken')) process.exit(1);\n\
             if (process.env.GREENGATE_REHEARSAL !== undefined) process.exit(1);\n{body}"
        ),
    );
    r.stage("gate.js", &script);
    r.stage("a.txt", "seed\n");
    r.commit("chore: base");
    let base = head(&r);
    r.stage(
        "amont.conf",
        "pre-push    suite  *.txt  block  node gate.js\n",
    );
    r.commit("chore: the gate");
    trust_and_install(&r);
    // `--no-track`: a global `branch.autoSetupMerge=always` would otherwise
    // make the branch track the local `main`.
    r.git(&["checkout", "-q", "--no-track", "-b", "feat/x"]);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    r.stage("a.txt", "hello\n");
    r.commit("feat: something to push");
    (r, base)
}

const SKIP: &str = "passed on this exact tree earlier — not repeating it here";

/// `greengate.rehearseOnCommit`: the commit itself starts the worker, git does
/// not wait for it, and the gate ends up run exactly once.
#[test]
#[cfg(unix)]
fn a_commit_starts_the_rehearsal_when_asked() {
    if missing("node") {
        return;
    }
    let (r, base) = gated_repo("");
    // Without the opt-in a commit starts nothing.
    r.stage("a.txt", "quiet\n");
    let out = r.git(&["commit", "-q", "-m", "feat: nothing happens"]);
    assert!(out.status.success());
    let (_, status) = rehearse(&r, &["--status"]);
    assert!(status.contains("no rehearsal recorded"), "{status}");

    r.git(&["config", "greengate.rehearseOnCommit", "true"]);
    r.stage("a.txt", "rehearsed\n");
    let out = r.git(&["commit", "-q", "-m", "feat: rehearsed"]);
    assert!(out.status.success());
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains("rehearsing the push gate in the background"),
        "{said}"
    );
    wait_state(&r, "the background rehearsal to pass", |s| {
        s.contains("phase=passed")
    });
    assert_eq!(runs(&r), 1, "log:\n{}", log(&r));
    assert!(note(&r, "HEAD").contains("pre-push-suite"));

    let (code, out) = push_out(&r, &base, &head(&r));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(SKIP), "{out}");
    assert_eq!(runs(&r), 1);
    assert_eq!(worktrees(&r), 1);
}

/// A rebase rewrites every commit it replays, so no stamp vouches for the
/// branch any more. With `greengate.rehearseOnCommit`, the FINISHED rebase
/// (post-rewrite) rehearses the new tip — once, not once per replayed
/// commit — and the push that follows skips the suite.
#[test]
#[cfg(unix)]
fn a_rebase_starts_the_rehearsal_of_the_new_tip() {
    if missing("node") {
        return;
    }
    let (r, base) = gated_repo("");
    r.stage("a.txt", "second\n");
    r.commit("feat: a second commit");
    let before = head(&r);

    // Upstream moved: a new commit under the two feature commits, so the
    // replay gives each a new id. (`--force-rebase` in place is not enough:
    // within the same second it reproduces the very same ids.)
    r.git(&["checkout", "-q", "--no-track", "-b", "upstream", "HEAD~2"]);
    r.stage("upstream.md", "moved\n");
    r.commit("docs: upstream moved");
    r.git(&["checkout", "-q", "feat/x"]);
    // Opted in only now. Earlier, the "upstream moved" commit above ran
    // post-commit and started a rehearsal of its own; the rebase's rehearsal
    // cancelled it, but whether its suite had already run (and was counted in
    // `runs`) depended on timing, so the test failed about one run in twelve.
    r.git(&["config", "greengate.rehearseOnCommit", "true"]);
    let out = r.git(&["rebase", "-q", "upstream"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let after = head(&r);
    assert_ne!(before, after, "the rebase rewrote the tip");

    wait_state(&r, "the rehearsal of the rebased tip to pass", |s| {
        s.contains(&format!("commit={after}")) && s.contains("phase=passed")
    });
    assert_eq!(runs(&r), 1, "one rehearsal, of the tip: {}", log(&r));
    assert!(note(&r, "HEAD").contains("pre-push-suite"));

    let (code, out) = push_out(&r, &base, &after);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(SKIP), "{out}");
    assert_eq!(runs(&r), 1, "the push repeated nothing");
    assert_eq!(worktrees(&r), 1);
}

/// Without the opt-in a rebase starts nothing.
#[test]
fn a_rebase_rehearses_nothing_unless_asked() {
    if missing("node") {
        return;
    }
    let (r, _base) = gated_repo("");
    r.git(&["checkout", "-q", "--no-track", "-b", "upstream", "HEAD~1"]);
    r.stage("upstream.md", "moved\n");
    r.commit("docs: upstream moved");
    r.git(&["checkout", "-q", "feat/x"]);
    let out = r.git(&["rebase", "-q", "upstream"]);
    assert!(out.status.success());
    let (_, status) = rehearse(&r, &["--status"]);
    assert!(status.contains("no rehearsal recorded"), "{status}");
}

/// Latest wins: a rehearsal of a tree nobody will push is cancelled, suite
/// and snapshot included, the moment a newer commit exists.
#[test]
#[cfg(unix)]
fn a_newer_commit_cancels_the_running_rehearsal() {
    if missing("node") {
        return;
    }
    // The gate takes three seconds — slept in JavaScript, since `sleep` is
    // not a command on Windows — so a cancelled run never reaches its log line.
    let (r, _base) =
        gated_repo("Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 3000);");
    let older = head(&r);
    let (code, out) = rehearse(&r, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("in the background"), "{out}");
    wait_state(&r, "the first worker to start", |s| {
        s.contains(&format!("commit={older}")) && s.contains("phase=running")
    });
    let first_snapshot = state(&r)
        .lines()
        .find_map(|l| l.strip_prefix("snapshot="))
        .map(PathBuf::from)
        .expect("snapshot path recorded");
    assert!(
        first_snapshot.exists(),
        "the snapshot is there while it runs"
    );

    r.stage("a.txt", "newer\n");
    r.commit("feat: newer");
    let newer = head(&r);
    let (code, out) = rehearse(&r, &[]);
    assert_eq!(code, 0, "{out}");
    wait_state(&r, "the second worker to take over", |s| {
        s.contains(&format!("commit={newer}"))
    });
    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 0, "{out}\nlog:\n{}", log(&r));
    assert_eq!(runs(&r), 1, "only the newer tree's gate reached the log");
    assert!(
        !first_snapshot.exists(),
        "the cancelled worker's snapshot was removed"
    );
    assert_eq!(worktrees(&r), 1);
    assert!(note(&r, &newer).contains("pre-push-suite"));
    assert!(
        !note(&r, &older).contains("pre-push-suite"),
        "the cancelled tree earned nothing"
    );
    assert!(
        log(&r).contains("cancelling the rehearsal of"),
        "{}",
        log(&r)
    );
}

/// A push that arrives mid-rehearsal waits for the verdict instead of
/// starting the suite over, then finds the stamp.
#[test]
#[cfg(unix)]
fn a_push_waits_for_a_running_rehearsal_rather_than_repeating_it() {
    if missing("node") {
        return;
    }
    let (r, base) =
        gated_repo("Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 3000);");
    // ADR-0018: waiting for a running rehearsal is the inline path; a
    // refusing push never waits.
    r.git(&["config", "greengate.pushGates", "inline"]);
    let (code, out) = rehearse(&r, &[]);
    assert_eq!(code, 0, "{out}");
    wait_state(&r, "the worker to start", |s| s.contains("phase=running"));

    let (code, out) = push_out(&r, &base, &head(&r));
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("is still running — waiting up to"),
        "the wait is announced, and announced as bounded: {out}"
    );
    assert!(out.contains("rather than starting the suite over"), "{out}");
    assert!(out.contains("rehearsal passed"), "{out}");
    assert!(out.contains(SKIP), "{out}");
    assert_eq!(runs(&r), 1, "the push repeated nothing");
}

/// The same preparation, COMMITTED. `testPushedTree` was settable from
/// amont.conf and this was not, so a repository could ask for a snapshot and
/// not say how to make it runnable — useless for the workspace case that
/// needs it. A `set` value also has to survive being a whole command, which
/// nothing before it exercised: every other settable key takes one word.
#[test]
fn a_committed_snapshot_prepare_reaches_the_snapshot() {
    if missing("node") {
        return;
    }
    let (r, _base) = gated_repo("fs.readFileSync('prepared.txt');");
    // No preparation anywhere: the gate cannot start.
    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(runs(&r), 0);

    // Declared in the manifest rather than by `git config` — and the value
    // carries spaces, which is the parse this depends on.
    r.stage(
        "amont.conf",
        "pre-push    suite  *.txt  block  node gate.js
         set snapshotPrepare echo ready > prepared.txt
",
    );
    r.commit("chore: declare how to prepare a snapshot");
    trust_and_install(&r);

    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("preparing the snapshot"), "{out}");
    assert!(
        !r.dir.join("prepared.txt").exists(),
        "preparation happened in the snapshot, not the working tree"
    );
    assert!(note(&r, "HEAD").contains("pre-push-suite"));
}

/// `greengate.snapshotPrepare` makes the checkout a workspace — in the snapshot,
/// never in the developer's tree — and its failure is the snapshot's.
#[test]
fn snapshot_prepare_runs_in_the_snapshot_only() {
    if missing("node") {
        return;
    }
    let (r, _base) = gated_repo("fs.readFileSync('prepared.txt');");
    // Without preparation the gate cannot even start.
    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(runs(&r), 0);

    r.git(&[
        "config",
        "greengate.snapshotPrepare",
        "echo ready > prepared.txt",
    ]);
    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("preparing the snapshot"), "{out}");
    assert_eq!(runs(&r), 1);
    assert!(
        !r.dir.join("prepared.txt").exists(),
        "preparation happened in the snapshot, not the working tree"
    );
    assert!(note(&r, "HEAD").contains("pre-push-suite"));

    // A preparation that fails tests nothing and stamps nothing.
    r.stage("a.txt", "again\n");
    r.commit("feat: again");
    r.git(&["config", "greengate.snapshotPrepare", "exit 3"]);
    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("could not prepare the snapshot"), "{out}");
    // Recorded, so a push finding this tree hears why rather than nothing.
    assert!(state(&r).contains("phase=failed"), "{}", state(&r));
    assert!(!state(&r).contains("step="), "{}", state(&r));
    assert!(
        state(&r).contains("reason=could not prepare the snapshot"),
        "{}",
        state(&r)
    );
    let (_, status) = rehearse(&r, &["--status"]);
    assert!(
        status.contains("could not prepare the snapshot"),
        "{status}"
    );
    assert_eq!(runs(&r), 1);
    assert!(!note(&r, "HEAD").contains("pre-push-suite"));
    assert_eq!(worktrees(&r), 1);
}

/// The preparation is told which working tree the snapshot came from, in
/// `$GREENGATE_SOURCE_WORKTREE` — so it can reuse what is already installed
/// there (a copy-on-write `node_modules`, a local `.env`) instead of
/// installing from scratch.
#[test]
#[cfg(unix)]
fn snapshot_prepare_is_told_the_source_worktree() {
    if missing("node") {
        return;
    }
    let (r, _base) = gated_repo("fs.readFileSync('prepared.txt');");
    // Untracked, so only the source tree has it.
    r.write("local.env", "secret\n");
    r.git(&[
        "config",
        "greengate.snapshotPrepare",
        "cp \"$GREENGATE_SOURCE_WORKTREE/local.env\" prepared.txt",
    ]);
    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(runs(&r), 1, "{out}");
    assert!(note(&r, "HEAD").contains("pre-push-suite"));
}

/// A push rehearsal started from a worktree reached through a symlink
/// journals the source worktree's canonical path as `repo`, not the
/// snapshot's: one checkout is one repository in the journal.
#[test]
#[cfg(unix)]
fn a_rehearsal_journals_the_source_worktrees_canonical_path() {
    use std::os::unix::fs::PermissionsExt;
    if missing("node") {
        return;
    }
    let r = Repo::new();
    // The gate runs under the held slot: it reads `slots --json` from there,
    // so the holder's `repo` is observed while the slot is held.
    r.stage(
        "gate.js",
        "const { spawnSync } = require('child_process');\n\
         const o = spawnSync(process.env.PROBE_AMONT, ['slots', '--json'], { encoding: 'utf8' });\n\
         require('fs').writeFileSync(process.env.PROBE_OUT, o.stdout || String(o.error || o.stderr));\n\
         process.exit(0);\n",
    );
    r.stage("a.txt", "seed\n");
    r.commit("chore: base");
    let base = head(&r);
    r.stage(
        "amont.conf",
        "pre-push    suite  *.txt  block  heavy node gate.js\n",
    );
    r.commit("chore: the gate");
    trust_and_install(&r);
    r.git(&["checkout", "-q", "--no-track", "-b", "feat/x"]);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    r.stage("a.txt", "hello\n");
    r.commit("feat: something to push");

    let scratch =
        std::env::temp_dir().join(format!("greengate-rehearsal-repo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch); // a stale scratch directory is replaced
    let slots = scratch.join("slots");
    std::fs::create_dir_all(&slots).unwrap();
    std::fs::set_permissions(&slots, std::fs::Permissions::from_mode(0o700)).unwrap();
    let link = scratch.join("link");
    std::os::unix::fs::symlink(&r.dir, &link).unwrap();
    let held_view = scratch.join("slots-while-held.json");

    let mut cmd = crate::common::amont_cmd();
    cmd.arg("rehearse")
        .arg("--wait")
        .current_dir(&link)
        .stdin(Stdio::null());
    Repo::strip_git_env_impl(&mut cmd);
    cmd.env("GIT_CONFIG_GLOBAL", r.dir.join("fake-gitconfig"))
        .env("GREENHARNESS_SLOT_DIR", &slots)
        .env("GREENGATE_HOST_SLOTS", "1")
        .env("PROBE_AMONT", env!("CARGO_BIN_EXE_greengate"))
        .env("PROBE_OUT", &held_view);
    let out = cmd.output().expect("run amont rehearse");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{said}");

    let journal = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    let want = format!(
        "\"repo\":\"{}\"",
        std::fs::canonicalize(&r.dir).unwrap().display()
    );
    let rows: Vec<&str> = journal
        .lines()
        .filter(|l| l.contains("\"rehearsal\":true"))
        .collect();
    assert!(!rows.is_empty(), "no rehearsal row in:\n{journal}\n{said}");
    for row in rows {
        assert!(row.contains(&want), "want {want} in {row}");
    }

    // While the slot was held, `slots --json` named the same canonical path
    // as the holder's `repo`, not the symlink the rehearsal was started from.
    let held = std::fs::read_to_string(&held_view).unwrap_or_default();
    assert!(
        held.contains("\"held\":1"),
        "the gate saw a held slot: {held}"
    );
    assert!(held.contains(&want), "want {want} in the held view: {held}");
    assert!(
        !held.contains(&link.display().to_string()),
        "the symlink path is not the holder's repo: {held}"
    );
    let _ = std::fs::remove_dir_all(&scratch); // best-effort: scratch under the temp dir
}

/// A release commit bumps `Cargo.toml` and `Cargo.lock` and no `.rs` file.
/// `cargo test` runs for it, so the rehearsal must run it too, and the push
/// must then skip it on the stamp. Before, the built-in declared `.rs` only:
/// the rehearsal said "nothing to rehearse", the push ran the suite anyway,
/// and the pass was never stamped (relais 0.22.0, 2026-10-15).
#[test]
#[cfg(unix)]
fn a_manifest_only_commit_is_rehearsed_and_the_push_skips_cargo_test() {
    if missing("cargo") {
        return;
    }
    let r = Repo::new();
    let manifest =
        |v: &str| format!("[package]\nname = \"redloop\"\nversion = \"{v}\"\nedition = \"2021\"\n");
    r.write(".gitignore", "target\n");
    r.write("Cargo.toml", &manifest("0.1.0"));
    r.write("src/lib.rs", "#[test]\nfn t() {}\n");
    r.git(&["add", "-A"]);
    r.commit("chore: base");
    let base = head(&r);
    trust_and_install(&r);
    r.git(&["checkout", "-q", "--no-track", "-b", "feat/x"]);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    r.stage("Cargo.toml", &manifest("0.2.0"));
    r.commit("chore(release): v0.2.0");

    let (code, out) = rehearse(&r, &["--wait"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("nothing to rehearse"), "{out}");
    assert!(
        note(&r, "HEAD").contains("pre-push-cargo-test"),
        "HEAD is stamped: {out}\nlog:\n{}",
        log(&r)
    );

    let (code, out) = push_out(&r, &base, &head(&r));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(SKIP), "{out}");
}

/// `--stop` ends the worker and takes the snapshot with it.
#[test]
#[cfg(unix)]
fn stop_cancels_the_worker_and_removes_its_snapshot() {
    if missing("node") {
        return;
    }
    // The gate waits on a release file, not a fixed time: under load a fixed
    // wait can pass between `phase=running` and `--stop`, so the worker has
    // already finished. The 120 s cap only bounds a leaked process.
    let release =
        std::env::temp_dir().join(format!("greengate-stop-release-{}", std::process::id()));
    let _ = std::fs::remove_file(&release); // a missing stale file is the normal case
                                            // Releases the gate and removes the file when the test ends, panic
                                            // included, so a failed assertion leaks no waiting process.
    struct Release(PathBuf);
    impl Drop for Release {
        fn drop(&mut self) {
            // Already released on the pass path: nothing to wait for.
            if !self.0.exists() {
                let _ = std::fs::write(&self.0, "go"); // the gate's 120 s cap bounds it if this fails
                std::thread::sleep(Duration::from_millis(200));
            }
            let _ = std::fs::remove_file(&self.0); // a leftover temp file is harmless: the next run removes it first
        }
    }
    let _guard = Release(release.clone());
    let hold = format!(
        "const release={:?};\nconst until=Date.now()+120000;\n\
         while(!fs.existsSync(release)&&Date.now()<until)\
         Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,50);",
        release.display().to_string()
    );
    let (r, _base) = gated_repo(&hold);
    let (code, out) = rehearse(&r, &[]);
    assert_eq!(code, 0, "{out}");
    wait_state(&r, "the worker to start", |s| s.contains("phase=running"));
    let (code, out) = rehearse(&r, &["--stop"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("stopped the rehearsal"), "{out}");
    assert_eq!(worktrees(&r), 1, "the snapshot went with the worker");
    let (_, status) = rehearse(&r, &["--status"]);
    assert!(status.contains("no rehearsal recorded"), "{status}");
    // Release the gate: a suite that survived the stop sees the file within
    // its 50 ms poll and logs; give it well past that.
    std::fs::write(&release, "go").unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(runs(&r), 0, "the killed suite never reached its log line");
}

/// A push may not wait forever for a rehearsal.
///
/// `await_for` runs inside `pre-push` — after git has opened its connection to
/// the remote and while that connection sits idle, which is the exact window
/// this whole feature exists to shorten. The wait was bounded only by the
/// worker's own deadline, `greengate.timeout`: an hour by default, and unbounded
/// where somebody has set it to `0`. So the mechanism built to stop a
/// four-minute suite killing a push could hold the same connection open for
/// far longer than the suite would have.
///
/// The state file here names a process that really is alive and never
/// finishes, which is the shape of a wedged worker.
#[cfg(unix)]
#[test]
fn a_push_gives_up_waiting_and_runs_the_gate_itself() {
    if missing("node") {
        return;
    }
    let (r, base) = gated_repo("");
    let tip = head(&r);
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    r.git(&["config", "greengate.pushGates", "inline"]);
    let tree = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();

    // A live pid that will not finish on its own.
    let mut stuck = Command::new("sleep")
        .arg("120")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn a stand-in worker");
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    std::fs::write(
        r.dir.join(".git/greengate-rehearsal"),
        format!(
            "greengate-rehearsal-v1\npid={}\ncommit={tip}\ntree={tree}\nstarted={started}\n\
             snapshot={}\nphase=running\n",
            stuck.id(),
            r.dir.join("nowhere").display()
        ),
    )
    .expect("write the state file");
    r.git(&["config", "greengate.rehearsalWait", "2"]);

    let began = Instant::now();
    let (code, out) = push_out(&r, &base, &tip);
    let took = began.elapsed();
    let _ = stuck.kill();
    let _ = stuck.wait();

    assert_eq!(code, 0, "{out}");
    assert!(
        took < Duration::from_secs(60),
        "the push waited {took:?} on a worker that never finishes"
    );
    assert!(
        out.contains("still running after"),
        "it must say why it stopped waiting:\n{out}"
    );
    assert!(
        out.contains("waiting up to"),
        "and say up front that the wait is bounded:\n{out}"
    );
    assert_eq!(
        runs(&r),
        1,
        "having given up, it must run the gate itself:\n{out}"
    );
}

/// The rehearsal shape of `pytest_gate::the_pushed_trees_src_wins_over_an_editable_install`,
/// the one that failed on 2026-11-19: the snapshot's pre-push resolves the
/// MAIN worktree's `.venv` (the snapshot is a linked worktree with none),
/// whose `.pth` names the main checkout's `src`. The snapshot's own `src`
/// must win, or a branch-only symbol fails the rehearsal.
#[test]
#[cfg(unix)]
fn a_rehearsal_imports_the_snapshots_src_not_the_editable_install() {
    if missing("python3") {
        return;
    }
    let r = Repo::new();
    r.stage("conftest.py", "# pytest setup\n");
    r.stage("src/pkg/__init__.py", "OLD = 1\n");
    r.stage(".gitignore", ".venv/\n");
    r.commit("chore: base");
    let base = head(&r);
    trust_and_install(&r);
    r.git(&["checkout", "-q", "--no-track", "-b", "feat/x"]);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    r.stage("src/pkg/__init__.py", "OLD = 1\nNEW = 1\n");
    r.stage("tests/test_new.py", "from pkg import NEW\n");
    r.commit("feat: a new symbol");
    // The working tree is behind the commit being rehearsed.
    r.write("src/pkg/__init__.py", "OLD = 1\n");
    crate::pytest_gate::editable_venv(&r);

    let mut cmd = crate::common::amont_cmd();
    cmd.args(["rehearse", "--wait"])
        .current_dir(&r.dir)
        .stdin(Stdio::null());
    Repo::strip_git_env_impl(&mut cmd);
    // No `uv`: the `.venv` branch of the resolver answers on every machine.
    cmd.env("PATH", "/usr/bin:/bin")
        .env_remove("VIRTUAL_ENV")
        .env_remove("PYTHONPATH")
        .env("GIT_CONFIG_GLOBAL", r.dir.join("fake-gitconfig"));
    let out = cmd.output().expect("run amont rehearse");
    let out = format!(
        "{}{}\nlog:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
        log(&r)
    );
    assert!(
        note(&r, "HEAD").contains("pre-push-pytest"),
        "the rehearsal ran pytest and stamped HEAD: {out}"
    );
    assert!(!out.contains("has no attribute 'NEW'"), "{out}");
}
