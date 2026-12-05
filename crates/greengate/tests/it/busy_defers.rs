//! A busy host defers a Heavy gate to CI (ADR-0013, `hooks.busy-policy`).
//!
//! Every fixture here runs UNPINNED: `.cargo/config.toml` sets slots off
//! (`GREENGATE_HOST_SLOTS=0`) for the whole test process, and a check with
//! slots off never queues, so it never defers. Each run removes it and
//! points `GREENHARNESS_SLOT_DIR` at a directory of its own with one slot,
//! which a `perl` child holds when the host is to look busy.

use crate::common;
use common::{clock_scale, missing, secs, Repo};

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// One slot file held by another process until dropped: the busy host.
pub(crate) struct Holder(Child);

impl Holder {
    pub(crate) fn hold(slot: &Path) -> Holder {
        let mut child = Command::new("perl")
            .args([
                "-MFcntl=:flock",
                "-e",
                "$|=1; open(F, '>', $ARGV[0]) or die; flock(F, LOCK_EX) or die; \
                 print \"locked\\n\"; sleep 120",
            ])
            .arg(slot)
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn perl");
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.as_mut().unwrap())
            .read_line(&mut line)
            .expect("read perl");
        assert_eq!(line.trim(), "locked", "the holder did not take the slot");
        Holder(child)
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.0.kill(); // best-effort: it may have exited already
        let _ = self.0.wait(); // best-effort: reap, nothing to report
    }
}

/// A private slot directory with mode 0700, as amont requires.
pub(crate) fn slot_dir(tag: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("greengate-busy-{}-{tag}-{seq}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

/// Run a hook with `args` and the host knobs this file controls, feeding
/// `stdin`.
fn hook(
    repo: &Repo,
    name: &str,
    args: &[&str],
    slots: &Path,
    stdin: &str,
    env: &[(&str, &str)],
) -> (i32, String) {
    let mut child = hook_command(repo, name, args, slots, env)
        .spawn()
        .expect("spawn amont");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().expect("wait amont");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// The command [`hook`] runs, every stream piped, not yet started.
fn hook_command(
    repo: &Repo,
    name: &str,
    args: &[&str],
    slots: &Path,
    env: &[(&str, &str)],
) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_greengate"));
    crate::common::sandbox_env(&mut cmd);
    cmd.arg("--hooks-dir")
        .arg(repo.path(".git/hooks"))
        .arg(name)
        .args(args)
        .current_dir(&repo.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Repo::strip_git_env_impl(&mut cmd);
    cmd.env_remove("GREENHARNESS_HOST_SLOT")
        .env_remove("GREENGATE_ON_BUSY")
        .env("GREENGATE_IDLE_LOAD_SCALE", "1")
        .env("GREENHARNESS_SLOT_DIR", slots)
        .env("GREENGATE_HOST_SLOTS", "1");
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd
}

fn trust(repo: &Repo) {
    let out = crate::common::sandbox_env(&mut Command::new(env!("CARGO_BIN_EXE_greengate")))
        .arg("trust")
        .current_dir(&repo.dir)
        .stdin(Stdio::null())
        .output()
        .expect("amont trust");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn head(repo: &Repo) -> String {
    rev(repo, "HEAD")
}

fn rev(repo: &Repo, what: &str) -> String {
    String::from_utf8_lossy(&repo.git(&["rev-parse", what]).stdout)
        .trim()
        .to_string()
}

/// How many times a gate's command ran, from the log it appends to.
fn runs(repo: &Repo, log: &str) -> usize {
    std::fs::read_to_string(repo.dir.join(log))
        .map(|text| text.len())
        .unwrap_or(0)
}

/// The local gate note on `key` (a commit or a tree), empty when none.
fn gate_note(repo: &Repo, key: &str) -> String {
    String::from_utf8_lossy(
        &repo
            .git(&["notes", "--ref", "greengate-gate", "show", key])
            .stdout,
    )
    .into_owned()
}

/// One push ref line, `from..to` on a feature branch.
fn push_line(branch: &str, from: &str, to: &str) -> String {
    format!("refs/heads/{branch} {to} refs/heads/{branch} {from}\n")
}

/// A gate declared at both stages, Heavy, logging each run, plus a Light
/// push gate (so a push always has something to attest); `defer` on with a
/// one-second wait.
fn paired_repo() -> (Repo, String) {
    let repo = Repo::new();
    repo.stage("gate.sh", "printf x >> gate.log\n");
    repo.stage(
        "amont.conf",
        "set onBusy defer\nset slotWait 1\n\
         pre-commit  gate   *.txt  block  heavy sh gate.sh\n\
         pre-push    gate   *.txt  block  heavy sh gate.sh\n\
         pre-push    light  *.txt  block  true\n",
    );
    repo.commit("chore: base");
    trust(&repo);
    let base = head(&repo);
    (repo, base)
}

/// A pre-commit run on a busy host: the gate defers. Asserts the deferral
/// was said and nothing ran.
fn commit_deferred(repo: &Repo, slots: &Path, file: &str, msg: &str) {
    repo.stage(file, &format!("{file}\n"));
    let before = runs(repo, "gate.log");
    let (code, out) = hook(repo, "pre-commit", &[], slots, "", &[]);
    assert_eq!(code, 0, "a deferred block gate must not block: {out}");
    assert!(out.contains("deferred to CI"), "{out}");
    assert_eq!(runs(repo, "gate.log"), before, "deferred, not run: {out}");
    repo.commit(msg);
}

/// The busy host at commit: the gate defers instead of running, a `block`
/// gate does not block, nothing is stamped, and the push twin defers too
/// rather than run the suite with the remote's connection open.
/// `GREENGATE_ON_BUSY=wait` brings the twin back once the host is free.
#[test]
fn a_busy_commit_defers_and_its_push_twin_defers_too() {
    let (repo, base) = paired_repo();
    let slots = slot_dir("pair");
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    let holder = Holder::hold(&slots.join("slot-0"));

    repo.stage("a.txt", "one\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "a deferred block gate must not block: {out}");
    assert!(out.contains("deferred to CI"), "{out}");
    assert!(
        out.contains(&format!(
            "GREENGATE_ON_BUSY=wait {} run",
            greengate_runtime::names::BIN
        )),
        "{out}"
    );
    assert_eq!(
        runs(&repo, "gate.log"),
        0,
        "a deferred gate must not run: {out}"
    );
    let marker = std::fs::read_to_string(repo.path(".git/greengate-gate")).unwrap_or_default();
    assert!(
        !marker.lines().any(|token| token.starts_with("gate@")),
        "a deferred gate earns no stamp: {marker:?}"
    );
    repo.commit("feat: a");
    let tip = head(&repo);
    let line = push_line("feat/x", &base, &tip);

    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("deferred to CI at commit"), "{out}");
    assert!(
        !out.contains("gated at commit instead"),
        "never Gated: {out}"
    );
    assert_eq!(runs(&repo, "gate.log"), 0, "the twin must not run: {out}");
    let note = gate_note(&repo, &rev(&repo, "HEAD^{tree}"));
    let tokens = note.lines().next().unwrap_or_default();
    assert!(
        !tokens.contains("pre-push-gate"),
        "a deferred twin earns no push stamp: {note}"
    );

    drop(holder);
    let (code, out) = hook(
        &repo,
        "pre-push",
        &[],
        &slots,
        &line,
        &[("GREENGATE_ON_BUSY", "wait")],
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(runs(&repo, "gate.log"), 1, "wait runs the twin: {out}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// Quiet mode rolls passes up into a count; a deferral is still said, or a
/// gate skipped without a word would look exactly like a pass.
#[test]
fn quiet_mode_still_says_a_check_was_deferred() {
    let (repo, _) = paired_repo();
    repo.git(&["config", "greengate.quiet", "always"]);
    let slots = slot_dir("quiet");
    let _holder = Holder::hold(&slots.join("slot-0"));
    repo.stage("a.txt", "one\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[("NO_COLOR", "1")]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("check(s) passed"),
        "quiet mode is on (passes rolled up into a count): {out}"
    );
    assert!(
        out.contains("check(s) deferred to CI, the host was busy: pre-commit-gate"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A deferred code commit followed by a commit the gate's scope never sees
/// (documentation): the twin still defers on the one commit that counts.
#[test]
fn a_documentation_commit_after_a_deferred_one_keeps_the_deferral() {
    let (repo, base) = paired_repo();
    let slots = slot_dir("docs");
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    let holder = Holder::hold(&slots.join("slot-0"));
    commit_deferred(&repo, &slots, "a.txt", "feat: a");
    let (code, out) = hook(&repo, "post-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    drop(holder);
    // The hooks run on the documentation commit too, on a free host: a
    // commit made with `--no-verify` alone never earned a stamp, which is
    // how this test once missed a gate with nothing in scope stamping
    // itself `Passed`.
    repo.stage("notes.md", "words\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    repo.commit("docs: notes");
    let (code, out) = hook(&repo, "post-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    let line = push_line("feat/x", &base, &head(&repo));
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("deferred to CI at commit on 1 pushed commit"),
        "{out}"
    );
    assert_eq!(runs(&repo, "gate.log"), 0, "{out}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A plan-only commit after a deferred one (t07 of the programme "one
/// verdict per tree"): the canonical fingerprint ignores the content of
/// `docs/plans/`, so the two commits share a canonical key, and a gate that
/// judged nothing used to stamp itself `Passed` there — the deferred commit
/// inherited the token and the push attested a suite that ran nowhere. A
/// gate with nothing in scope is `Inert`: no stamp, the twin defers, and
/// the signed `gates` line leaves it out.
#[test]
fn a_plan_commit_after_a_deferred_one_is_never_gated() {
    let (repo, _) = paired_repo();
    repo.stage("docs/plans/p.md", "plan\n");
    repo.commit("docs(plan): p");
    let base = head(&repo);
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    let slots = slot_dir("plan");
    let holder = Holder::hold(&slots.join("slot-0"));
    commit_deferred(&repo, &slots, "a.txt", "feat: a");
    let (code, out) = hook(&repo, "post-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    drop(holder);

    repo.stage("docs/plans/p.md", "plan, edited\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    repo.commit("docs(plan): p, done");
    let (code, out) = hook(&repo, "post-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    let tip = head(&repo);
    let tree = rev(&repo, "HEAD^{tree}");
    for key in [&tip, &tree] {
        let note = gate_note(&repo, key);
        assert!(
            !note.split_whitespace().any(|t| t.starts_with("gate@")),
            "a gate that judged nothing is never stamped: {note}"
        );
    }

    let line = push_line("feat/x", &base, &tip);
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("deferred to CI at commit on 1 pushed commit"),
        "{out}"
    );
    assert!(
        !out.contains("gated at commit instead"),
        "never Gated: {out}"
    );
    assert_eq!(runs(&repo, "gate.log"), 0, "the gate ran nowhere: {out}");
    if let Some(gates) = attested(&repo, &slots, &line) {
        assert!(
            !gates.split_whitespace().any(|gate| gate == "pre-push-gate"),
            "a deferred twin is never attested: {gates}"
        );
    }
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// Two refs in one push: one deferred at commit, one made without the hooks.
/// The unchecked commit carries no record at all, so the twin runs, as it
/// always did: a deferral on one branch never excuses another.
#[test]
fn a_deferred_branch_does_not_excuse_an_unchecked_one() {
    let (repo, base) = paired_repo();
    let slots = slot_dir("refs");
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    let holder = Holder::hold(&slots.join("slot-0"));
    repo.git(&["checkout", "-q", "--no-track", "-b", "feat/x"]);
    commit_deferred(&repo, &slots, "a.txt", "feat: a");
    let deferred_tip = head(&repo);
    drop(holder);
    repo.git(&["checkout", "-q", "--no-track", "-b", "feat/y", &base]);
    repo.stage("b.txt", "unchecked\n");
    repo.commit("feat: b");
    let unchecked_tip = head(&repo);
    let lines = format!(
        "{}{}",
        push_line("feat/x", &base, &deferred_tip),
        push_line("feat/y", &base, &unchecked_tip)
    );
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &lines, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("deferred to CI at commit"), "{out}");
    assert!(out.contains("running it here"), "{out}");
    // Once per pushed ref, as a declared push gate always runs (manifest.rs,
    // `Stage::PrePush`): the twin ran, and was not deferred, on both.
    assert_eq!(runs(&repo, "gate.log"), 2, "the twin runs: {out}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// Signing on, a bare `origin`: what the remote's attestation names.
fn attested(repo: &Repo, slots: &Path, line: &str) -> Option<String> {
    if missing("ssh-keygen") {
        return None;
    }
    let key = repo.path(".git/attest-key");
    if !key.exists() {
        let made = Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "t@example.org", "-f"])
            .arg(&key)
            .status()
            .expect("ssh-keygen")
            .success();
        assert!(made, "ssh-keygen");
        let remote = repo.path(".git/origin.git");
        repo.git(&["init", "-q", "--bare", &remote.display().to_string()]);
        repo.git(&["remote", "add", "origin", &remote.display().to_string()]);
        repo.git(&["config", "greengate.attest", "true"]);
        repo.git(&["config", "greengate.attestKey", &key.display().to_string()]);
    }
    let remote = repo.path(".git/origin.git");
    let url = remote.display().to_string();
    let (code, out) = hook(repo, "pre-push", &["origin", &url], slots, line, &[]);
    assert_eq!(code, 0, "{out}");
    let tip = line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_string();
    let note = Command::new("git")
        .args(["notes", "--ref", "greensummit", "show", &tip])
        .current_dir(&remote)
        .output()
        .expect("git notes on the remote");
    let body = String::from_utf8_lossy(&note.stdout).into_owned();
    let gates = body
        .lines()
        .find(|l| l.starts_with("gates "))
        .unwrap_or_default()
        .to_string();
    assert!(
        gates
            .split_whitespace()
            .any(|gate| gate == "pre-push-light"),
        "the push attested its passing gate: {body}\n{out}"
    );
    Some(gates)
}

/// A push of one commit stamped at commit and one deferred, signing on: the
/// twin defers, is never `Gated`, and the signed `gates` line leaves it out,
/// so CI runs it.
#[test]
fn a_push_mixing_a_stamped_and_a_deferred_commit_defers_and_is_not_attested() {
    let (repo, base) = paired_repo();
    let slots = slot_dir("mixed");
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    repo.stage("a.txt", "one\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        runs(&repo, "gate.log"),
        1,
        "a free host runs the gate: {out}"
    );
    repo.commit("feat: a");
    let (code, out) = hook(&repo, "post-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");

    let holder = Holder::hold(&slots.join("slot-0"));
    commit_deferred(&repo, &slots, "b.txt", "feat: b");
    let line = push_line("feat/x", &base, &head(&repo));
    // The push half first, signing off: it holds wherever ssh-keygen is
    // missing and `attested` returns early.
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("deferred to CI at commit on 1 pushed commit"),
        "{out}"
    );
    assert!(
        !out.contains("gated at commit instead"),
        "never Gated: {out}"
    );
    let Some(gates) = attested(&repo, &slots, &line) else {
        return;
    };
    assert!(
        !gates.split_whitespace().any(|gate| gate == "pre-push-gate"),
        "a deferred twin is never attested: {gates}"
    );
    assert_eq!(runs(&repo, "gate.log"), 1, "the twin did not run");
    drop(holder);
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A forged `deferred` line on a commit nothing checked: it moves the twin to
/// CI and can never make it pass — the signed `gates` line leaves it out.
#[test]
fn a_forged_deferral_only_moves_the_gate_to_ci() {
    let (repo, base) = paired_repo();
    let slots = slot_dir("forged");
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    repo.stage("a.txt", "one\n");
    repo.commit("feat: a");
    let tree = rev(&repo, "HEAD^{tree}");
    repo.git(&[
        "notes",
        "--ref",
        "greengate-gate",
        "add",
        "-f",
        "-m",
        "greengate-gate-v1 \ndeferred gate",
        &tree,
    ]);
    let line = push_line("feat/x", &base, &head(&repo));
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("deferred to CI at commit"), "{out}");
    let Some(gates) = attested(&repo, &slots, &line) else {
        return;
    };
    assert!(
        !gates.split_whitespace().any(|gate| gate == "pre-push-gate"),
        "a forged deferral never attests the twin: {gates}"
    );
    assert_eq!(runs(&repo, "gate.log"), 0, "moved to CI, not run here");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// The `slotWait` (seconds) the one-wait test writes into its `amont.conf`.
const SLOT_WAIT_S: u64 = 3;

/// Three Heavy push gates on a busy host: the first waits `slotWait`, the
/// rest defer at once, so the push waits one `slotWait`, not three. A
/// deferred check says nothing about its refused spawn.
#[test]
fn a_busy_push_waits_one_slot_wait_not_one_per_gate() {
    let repo = Repo::new();
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    let conf = format!(
        "set onBusy defer\nset slotWait {SLOT_WAIT_S}\n\
         pre-push  one    *.txt  block  heavy sh -c true\n\
         pre-push  two    *.txt  block  heavy sh -c true\n\
         pre-push  three  *.txt  block  heavy sh -c true\n"
    );
    repo.stage("amont.conf", &conf);
    repo.commit("chore: base");
    trust(&repo);
    let base = head(&repo);
    repo.stage("a.txt", "one\n");
    repo.commit("feat: a");
    let slots = slot_dir("serial");
    let _holder = Holder::hold(&slots.join("slot-0"));
    let line = push_line("feat/x", &base, &head(&repo));
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.matches("deferred to CI,").count(), 3, "{out}");
    assert!(
        !out.contains("could not run"),
        "a refused spawn is not a finding: {out}"
    );
    // Count the waits in the journal, not the seconds: one row per gate,
    // and exactly one of them waited the slot wait (the scaled `slotWait`).
    // The other two defer at once.
    let rows = waits(&slots);
    let outcomes: Vec<&str> = rows
        .iter()
        .map(|row| row["outcome"].as_str().expect("outcome is a string"))
        .collect();
    let waited: Vec<u64> = rows
        .iter()
        .map(|row| row["waited_ms"].as_u64().expect("waited_ms is an integer"))
        .collect();
    // `slotWait` follows the test clock scale; leave 10% for timer rounding.
    let slot_wait_ms = (SLOT_WAIT_S as f64 * 1_000.0 * clock_scale() * 0.9) as u64;
    let queued = waited.iter().filter(|ms| **ms >= slot_wait_ms).count();
    let journal_path = slots.join("waits.jsonl");
    assert_eq!(
        waited.len(),
        3,
        "one journal row per gate; waited_ms {waited:?} in {}\n{out}",
        journal_path.display()
    );
    assert!(
        outcomes.iter().all(|outcome| *outcome == "deferred"),
        "every gate defers; outcomes {outcomes:?} in {}\n{out}",
        journal_path.display()
    );
    assert_eq!(
        queued,
        1,
        "one slot wait, not one per gate; waited_ms {waited:?} in {}\n{out}",
        journal_path.display()
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// One slot, two Heavy checks of the same commit, nobody else on the host:
/// the second waits behind the first instead of deferring behind its own
/// commit's work.
///
/// `slotWait` and `sleep` both ride `GREENGATE_TEST_CLOCK_SCALE` (the
/// binary scales `slotWait`, `secs` scales `sleep`), and `sleep` stays above
/// `slotWait` in the same 5:3 ratio, so the second check's `slotWait` runs
/// out while the first still holds the slot: that is the sibling extension
/// under test. `slotWait` is 6 s, 1.5 s at the pinned scale of 0.25, not 1 s:
/// the test failed once under load at an effective 1 s, and the likely cause
/// (unconfirmed) is a first check not yet granted when the second's
/// `slotWait` ran out, so nothing was held and the second deferred. 1.5 s
/// widens that allowance; it is a mitigation.
/// holds-until: the first check is granted within `slotWait` (1.5 s at scale
/// 0.25) of the hook's start under host load; ends when the 2026-12-04 inbox
/// follow-up on this deferral explains it.
#[test]
fn a_commit_never_defers_behind_its_own_checks() {
    let repo = Repo::new();
    repo.stage(
        "slow.sh",
        &format!("sleep {}; printf x >> \"$1\"\n", secs(10.0)),
    );
    repo.stage(
        "amont.conf",
        "set onBusy defer\nset slotWait 6\n\
         pre-commit  one  *.txt  block  heavy sh slow.sh one.log\n\
         pre-commit  two  *.txt  block  heavy sh slow.sh two.log\n",
    );
    repo.commit("chore: base");
    trust(&repo);
    let slots = slot_dir("siblings");
    repo.stage("a.txt", "one\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("deferred"), "{out}");
    assert_eq!(
        (runs(&repo, "one.log"), runs(&repo, "two.log")),
        (1, 1),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A Heavy check whose scope the commit does not touch never runs, so it
/// never asks for the slot: a busy host neither delays nor defers it. (The
/// in-scope case — a built-in that finds nothing to do before its first
/// spawn — is ADR-0009's lazy slot, unchanged here.)
#[test]
fn a_heavy_check_out_of_scope_never_waits() {
    let (repo, _) = paired_repo();
    let slots = slot_dir("idle");
    let _holder = Holder::hold(&slots.join("slot-0"));
    repo.stage("notes.md", "words\n");
    let started = std::time::Instant::now();
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("deferred"), "{out}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(30),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A heavy hook check runs at its share of the cores: with the slot free it
/// is held, and on a busy host under `GREENGATE_ON_BUSY=now` it runs
/// unqueued at once (ADR-0022: a wait that ends never runs it). Both get
/// `CARGO_BUILD_JOBS` = cores / 1 slot, and every width key, because the
/// busiest moment is exactly when an unbounded run hurts.
#[test]
fn a_heavy_hook_check_is_bounded_held_or_unqueued() {
    let repo = Repo::new();
    repo.stage(
        "gate.sh",
        "printf '%s %s %s\\n' \"$CARGO_BUILD_JOBS\" \"$RUST_TEST_THREADS\" \"$MAKEFLAGS\" >> width.log\n",
    );
    repo.stage(
        "amont.conf",
        "set onBusy wait\nset timeout 3\n\
         pre-commit  gate  *.txt  block  heavy sh gate.sh\n",
    );
    repo.commit("chore: base");
    trust(&repo);
    // The core count is pinned, so the expected width does not depend on
    // the host's physical cores.
    let cores = 6;
    let expected = format!("{cores} {cores} -j{cores}");
    let clear: [(&str, &str); 4] = [
        ("CARGO_BUILD_JOBS", ""),
        ("RUST_TEST_THREADS", ""),
        ("MAKEFLAGS", ""),
        ("GREENGATE_HOST_CORES", "6"),
    ];

    let slots = slot_dir("width-held");
    repo.stage("a.txt", "one\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &clear);
    assert_eq!(code, 0, "{out}");
    let log = std::fs::read_to_string(repo.dir.join("width.log")).unwrap_or_default();
    assert_eq!(log.lines().last(), Some(expected.as_str()), "held: {out}");
    repo.commit("feat: a");

    let busy = slot_dir("width-busy");
    let _holder = Holder::hold(&busy.join("slot-0"));
    repo.stage("b.txt", "two\n");
    let now: Vec<(&str, &str)> = clear
        .iter()
        .copied()
        .chain([("GREENGATE_ON_BUSY", "now")])
        .collect();
    let (code, out) = hook(&repo, "pre-commit", &[], &busy, "", &now);
    assert_eq!(code, 0, "{out}");
    let log = std::fs::read_to_string(repo.dir.join("width.log")).unwrap_or_default();
    assert_eq!(
        log.lines().count(),
        2,
        "the busy run did not run unqueued: {out}"
    );
    assert_eq!(
        log.lines().last(),
        Some(expected.as_str()),
        "unqueued: {out}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
    let _ = std::fs::remove_dir_all(&busy); // best-effort: a scratch dir
}

/// A heavy hook check's tool sees the marker of the lease its check holds,
/// `held:<lease>`, and that lease's holder record is live while it runs
/// (t15 phase 2), so a `greengate slot run` it starts does not queue again.
#[test]
fn a_heavy_hook_checks_child_sees_its_own_lease() {
    let repo = Repo::new();
    repo.stage(
        "gate.sh",
        "printf %s \"$GREENHARNESS_HOST_SLOT\" > marker.txt\n\
         cat \"$GREENHARNESS_SLOT_DIR\"/holders/*.who > who.txt\n",
    );
    repo.stage(
        "amont.conf",
        "set onBusy wait\nset timeout 30\n\
         pre-commit  gate  *.txt  block  heavy sh gate.sh\n",
    );
    repo.commit("chore: base");
    trust(&repo);
    let slots = slot_dir("child-lease");
    repo.stage("a.txt", "one\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    let marker = std::fs::read_to_string(repo.dir.join("marker.txt")).unwrap_or_default();
    let lease = marker
        .strip_prefix("held:")
        .unwrap_or_else(|| panic!("not a held:<lease> marker: {marker:?}: {out}"));
    let who = std::fs::read_to_string(repo.dir.join("who.txt")).unwrap_or_default();
    assert!(
        who.contains(lease),
        "{marker} not in the holder record {who}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A `warn` gate cannot stop a push, so it never queues for a slot: on a
/// busy host it defers at once, even under `onBusy wait`, instead of holding
/// the push and its open connection to the remote for a verdict that blocks
/// nothing. (adr-lint's `cli-probe` held pushes for 30 minutes this way.)
#[test]
fn a_warn_gate_never_waits_for_a_slot() {
    let repo = Repo::new();
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    repo.stage(
        "amont.conf",
        "set onBusy wait\nset timeout 600\n\
         pre-push  probe  *.txt  warn  heavy sh -c true\n",
    );
    repo.commit("chore: base");
    trust(&repo);
    let base = head(&repo);
    repo.stage("a.txt", "one\n");
    repo.commit("feat: a");
    let slots = slot_dir("warn");
    let _holder = Holder::hold(&slots.join("slot-0"));
    let line = push_line("feat/x", &base, &head(&repo));
    let started = std::time::Instant::now();
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    let took = started.elapsed();
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("deferred to CI"), "{out}");
    assert!(
        took < std::time::Duration::from_secs(20),
        "a warn gate must not wait for the slot: took {took:?}\n{out}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// The repository the warn-gate tests share: a `warn heavy` pre-push gate
/// that leaves `marker` (the manifest splits a command on whitespace, so
/// the gate is `touch` itself, not `sh -c '…'`), a commit to push, and the push line for it.
fn warn_gate_repo(marker: &Path, busy_policy: &str) -> (Repo, String) {
    let repo = Repo::new();
    repo.git(&["config", "greengate.pushGates", "inline"]);
    repo.stage(
        "amont.conf",
        &format!(
            "{busy_policy}\nset timeout 600\n\
             pre-push  probe  *.txt  warn  heavy touch {}\n",
            marker.display()
        ),
    );
    repo.commit("chore: base");
    trust(&repo);
    let base = head(&repo);
    repo.git(&["update-ref", "refs/remotes/origin/main", &base]);
    repo.stage("a.txt", "one\n");
    repo.commit("feat: a");
    let line = push_line("feat/x", &base, &head(&repo));
    (repo, line)
}

/// Drop `holder` from another thread once `tickets` waiters are queued in
/// `slots` (contention observed, so the run under test really is behind
/// something), then three seconds later: the host frees up. The wait for the
/// queue is bounded at a minute; past it the holder is dropped anyway and the
/// test's own assertions report what happened.
pub(crate) fn release_after(
    holder: Holder,
    slots: &Path,
    tickets: usize,
) -> std::thread::JoinHandle<()> {
    let queue = slots.join("queue");
    std::thread::spawn(move || {
        let give_up = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while std::time::Instant::now() < give_up {
            let queued = std::fs::read_dir(&queue)
                .map(|entries| {
                    entries
                        .flatten()
                        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
                        .count()
                })
                .unwrap_or(0);
            if queued >= tickets {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
        drop(holder);
    })
}

/// What a rehearsal asks of the pre-push it spawns: it is a snapshot, and
/// every gate waits.
const REHEARSAL: [(&str, &str); 2] = [("GREENGATE_REHEARSAL", "1"), ("GREENGATE_ON_BUSY", "wait")];

fn assert_snapshot_gate_waited_and_ran(
    code: i32,
    out: &str,
    took: std::time::Duration,
    marker: &Path,
) {
    assert_eq!(code, 0, "{out}");
    assert!(
        took >= std::time::Duration::from_secs(3),
        "the gate did not wait for the slot: took {took:?}\n{out}"
    );
    assert!(
        took < std::time::Duration::from_secs(60),
        "the gate did not run when the slot freed: took {took:?}\n{out}"
    );
    assert!(out.contains("waited "), "took {took:?}: {out}");
    assert!(out.contains("for a host slot"), "{out}");
    assert!(!out.contains("deferred to CI"), "{out}");
    assert!(marker.exists(), "the gate left no trace: {out}");
}

/// Inside a rehearsal snapshot no push connection is open and no commit
/// waits, so a `warn` gate waits for a slot like any other and leaves its
/// evidence (amont #431).
#[test]
fn a_warn_gate_waits_for_a_slot_in_a_rehearsal() {
    let slots = slot_dir("warn-rehearsal");
    let marker = slots.join("gate-ran");
    let (repo, line) = warn_gate_repo(&marker, "set onBusy wait");
    let releaser = release_after(Holder::hold(&slots.join("slot-0")), &slots, 1);
    let started = std::time::Instant::now();
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &REHEARSAL);
    let took = started.elapsed();
    releaser.join().unwrap();
    assert_snapshot_gate_waited_and_ran(code, &out, took, &marker);
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// The same with the slot free but another process queued ahead for it: the
/// snapshot gate waits its turn instead of deferring.
#[test]
fn a_warn_gate_waits_behind_a_queued_waiter_in_a_rehearsal() {
    let slots = slot_dir("warn-queued");
    let marker = slots.join("gate-ran");
    let (repo, line) = warn_gate_repo(&marker, "set onBusy wait");
    std::fs::create_dir_all(slots.join("queue")).unwrap();
    let waiter = Holder::hold(&slots.join("queue/000000000000000000000001-1-0"));
    let releaser = release_after(waiter, &slots, 2);
    let started = std::time::Instant::now();
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &REHEARSAL);
    let took = started.elapsed();
    releaser.join().unwrap();
    assert_snapshot_gate_waited_and_ran(code, &out, took, &marker);
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A `block` push gate behind a held slot, `onBusy wait`, nothing else on
/// the host: it queues until the holder lets go, then touches `marker`.
/// `timeout 120` (not 600) bounds the whole run should the slot never free,
/// so a regression fails the test within two minutes instead of ten.
fn queued_gate_repo(marker: &Path) -> (Repo, String) {
    let repo = Repo::new();
    repo.git(&["config", "greengate.pushGates", "inline"]);
    repo.stage(
        "amont.conf",
        &format!(
            "set onBusy wait\nset timeout 120\n\
             pre-push  probe  *.txt  block  heavy touch {}\n",
            marker.display()
        ),
    );
    repo.commit("chore: base");
    trust(&repo);
    let base = head(&repo);
    repo.git(&["update-ref", "refs/remotes/origin/main", &base]);
    repo.stage("a.txt", "one\n");
    repo.commit("feat: a");
    let line = push_line("feat/x", &base, &head(&repo));
    (repo, line)
}

/// What a queued pre-push left: its exit, its stderr, whether its gate ran.
struct Queued {
    code: i32,
    err: String,
    ran: bool,
}

impl Queued {
    /// The queued heartbeat line, after asserting the run passed, ran its
    /// gate once the slot freed and did not defer.
    fn beat(&self) -> &str {
        let err = &self.err;
        assert_eq!(self.code, 0, "stderr was:\n{err}");
        assert!(
            self.ran,
            "the gate did not run once the slot freed; stderr was:\n{err}"
        );
        assert!(!err.contains("deferred to CI"), "stderr was:\n{err}");
        let beat = err
            .lines()
            .find(|line| line.contains("still running:") && line.contains("for a host slot"))
            .unwrap_or_else(|| panic!("no queued heartbeat; stderr was:\n{err}"));
        assert!(
            beat.contains("for a host slot (greengate.hostSlots 1), defers to CI in at most "),
            "stderr was:\n{err}"
        );
        beat
    }
}

/// Run the pre-push of [`queued_gate_repo`] behind a held slot. The slot is
/// let go once the heartbeat has said the gate is queued (its line read off
/// the hook's own stderr), or at a deadline of a scaled 160 s: the first beat
/// comes at a scaled minute, and without the scaled cadence at a real one,
/// past the deadline. The hook then has a scaled 120 s to finish, or is
/// killed; its stderr a scaled 30 s more to close.
fn queued_heartbeat(tag: &str, env: &[(&str, &str)]) -> Queued {
    use std::sync::mpsc;
    let first_beat = common::scaled(std::time::Duration::from_secs(60));
    assert!(
        first_beat <= std::time::Duration::from_secs(30),
        "GREENGATE_TEST_CLOCK_SCALE is unset or above 0.5: the first beat \
         would take {first_beat:?}"
    );
    let slots = slot_dir(tag);
    let marker = slots.join("gate-ran");
    let (repo, line) = queued_gate_repo(&marker);
    let holder = Holder::hold(&slots.join("slot-0"));
    let mut child = hook_command(&repo, "pre-push", &[], &slots, env)
        .spawn()
        .expect("spawn amont");
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(line.as_bytes()).unwrap();
    drop(stdin);
    let stderr = child.stderr.take().unwrap();
    let (beat_tx, beat_rx) = mpsc::channel();
    let (all_tx, all_rx) = mpsc::channel();
    // Reads to EOF, whatever it sees, so the hook never blocks on a full
    // pipe; says once when the queued beat has gone by, and hands over the
    // whole text at EOF (over a channel, so the wait for it is bounded).
    std::thread::spawn(move || {
        let mut all = String::new();
        for line in std::io::BufReader::new(stderr).lines() {
            let Ok(line) = line else { break };
            if line.contains("still running:") && line.contains("for a host slot") {
                let _ = beat_tx.send(()); // the receiver may have given up
            }
            all.push_str(&line);
            all.push('\n');
        }
        let _ = all_tx.send(all); // the test may have given up waiting
    });
    let beat_by = common::scaled(std::time::Duration::from_secs(160));
    let _ = beat_rx.recv_timeout(beat_by); // timed out or reader gone: `Queued::beat` fails on a missing beat
    drop(holder);
    let finish_by = std::time::Instant::now() + common::scaled(std::time::Duration::from_secs(120));
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait amont") {
            break Some(status);
        }
        if std::time::Instant::now() >= finish_by {
            let _ = child.kill(); // best-effort: it may have just exited
            let _ = child.wait(); // reap, so the reader sees EOF
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let err = all_rx
        .recv_timeout(common::scaled(std::time::Duration::from_secs(30)))
        .unwrap_or_else(|_| "(stderr still open: a child of the hook holds it)".into());
    let ran = marker.exists();
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
    let Some(status) = status else {
        panic!("the hook did not finish once the slot freed; stderr was:\n{err}")
    };
    Queued {
        code: status.code().unwrap_or(-1),
        err,
        ran,
    }
}

/// The queued heartbeat of a hook run outside a rehearsal names the slots,
/// where the wait ends, and the way out last (t20).
#[test]
fn a_queued_hook_check_beats_with_the_way_out() {
    let run = queued_heartbeat("beat-offered", &[]);
    assert!(
        run.beat()
            .ends_with("; skip the queue: rerun with GREENGATE_ON_BUSY=now"),
        "stderr was:\n{}",
        run.err
    );
}

/// Inside a land rehearsal the snapshot waits whatever the variable says,
/// so its queued heartbeat names the wait's end but no way out (t20).
#[test]
fn a_queued_rehearsal_check_beats_without_the_way_out() {
    let run = queued_heartbeat("beat-withheld", &REHEARSAL);
    run.beat();
    assert!(
        !run.err.contains("skip the queue"),
        "stderr was:\n{}",
        run.err
    );
}

/// The `wait for a slot` command printed for a deferred `warn` gate waits for the
/// held slot and runs the gate, and no `stop deferring` hint is printed
/// (`set onBusy wait` cannot stop a warn gate deferring on a push).
#[test]
fn the_run_now_advice_for_a_deferred_warn_gate_waits() {
    let slots = slot_dir("warn-advice");
    let marker = slots.join("gate-ran");
    let (repo, line) = warn_gate_repo(&marker, "set onBusy defer\nset slotWait 1");
    let holder = Holder::hold(&slots.join("slot-0"));
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[("NO_COLOR", "1")]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("deferred to CI"), "{out}");
    assert!(!out.contains("stop deferring"), "{out}");
    assert!(!marker.exists(), "{out}");
    // The label stands on its own line and the command alone on the next, so
    // it copies whole and no line outgrows an 80-column terminal.
    let label = out
        .lines()
        .position(|text| text.trim() == "wait for a slot, up to 10m00s (greengate.timeout):")
        .unwrap_or_else(|| panic!("no wait-for-a-slot label: {out}"));
    assert!(!out.contains("run now:"), "{out}");
    let advice_lines: Vec<&str> = out.lines().skip(label).take(4).collect();
    assert!(
        advice_lines.iter().all(|text| text.chars().count() <= 80),
        "a roll-up line past 80 columns: {advice_lines:?}"
    );
    let advice = out
        .lines()
        .nth(label + 1)
        .unwrap_or_else(|| panic!("no command under the label: {out}"))
        .trim()
        .to_string();
    let mut words = advice.split_whitespace();
    let (key, value) = words
        .next()
        .and_then(|w| w.split_once('='))
        .unwrap_or_else(|| panic!("advice starts with no VAR=value: {advice}"));
    assert_eq!(
        words.next(),
        Some(greengate_runtime::names::BIN),
        "{advice}"
    );
    let releaser = release_after(holder, &slots, 1);
    let started = std::time::Instant::now();
    let mut advised = crate::common::amont_cmd();
    advised.args(words);
    let ran = advised
        .current_dir(&repo.dir)
        .env(key, value)
        .env_remove("GREENHARNESS_HOST_SLOT")
        .env("GREENGATE_IDLE_LOAD_SCALE", "1")
        .env("GREENHARNESS_SLOT_DIR", &slots)
        .env("GREENGATE_HOST_SLOTS", "1")
        .stdin(Stdio::null())
        .output()
        .expect("run the advice");
    let took = started.elapsed();
    releaser.join().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(ran.status.success(), "{advice}: {text}");
    assert!(
        took >= std::time::Duration::from_secs(3),
        "the advised command did not wait: took {took:?}\n{text}"
    );
    assert!(
        marker.exists(),
        "the advised command did not run the gate: {text}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A deferred built-in says nothing about its refused spawn: clippy's
/// "Clippy warnings" line is a finding it never made.
#[test]
fn a_deferred_clippy_reports_no_warnings() {
    if missing("cargo") {
        return;
    }
    let repo = Repo::new();
    repo.stage(
        "Cargo.toml",
        "[package]\nname = \"t\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    repo.stage("src/lib.rs", "pub fn a() {}\n");
    repo.stage("amont.conf", "set onBusy defer\nset slotWait 1\n");
    repo.commit("chore: base");
    trust(&repo);
    let slots = slot_dir("clippy");
    let _holder = Holder::hold(&slots.join("slot-0"));
    repo.stage("src/lib.rs", "pub fn a() {}\npub fn b() {}\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("deferred to CI"), "{out}");
    assert!(
        !out.contains("Clippy warnings"),
        "a deferred check makes no finding: {out}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A deferred commit below a verified tip: the tip's gate ran on the whole
/// tree, the deferred change included, so its stamp covers the ref and the
/// push is gated, naming the tip, rather than deferring the twin to CI.
#[test]
fn a_stamped_tip_over_a_deferred_commit_is_gated() {
    let (repo, base) = paired_repo();
    let slots = slot_dir("tip");
    // ADR-0018: this test covers the inline path, where the gate runs in the push.
    repo.git(&["config", "greengate.pushGates", "inline"]);
    let holder = Holder::hold(&slots.join("slot-0"));
    commit_deferred(&repo, &slots, "a.txt", "feat: a");
    let (code, out) = hook(&repo, "post-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    drop(holder);

    repo.stage("b.txt", "two\n");
    let (code, out) = hook(&repo, "pre-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        runs(&repo, "gate.log"),
        1,
        "a free host runs the gate: {out}"
    );
    repo.commit("feat: b");
    let (code, out) = hook(&repo, "post-commit", &[], &slots, "", &[]);
    assert_eq!(code, 0, "{out}");

    let tip = head(&repo);
    let line = push_line("feat/x", &base, &tip);
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("gated at commit instead"), "{out}");
    assert!(
        out.contains(&format!("the code at tip {} passed at commit", &tip[..8])),
        "{out}"
    );
    assert!(!out.contains("deferred to CI at commit"), "{out}");
    assert_eq!(runs(&repo, "gate.log"), 1, "the twin must not run: {out}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A repository whose `amont.conf` is `conf`, trusted, with a commit to push
/// on `feat/x`, `gate.sh` beside it, and the push line for it.
fn handoff_repo(conf: &str, gate_script: &str) -> (Repo, String) {
    let repo = Repo::new();
    repo.git(&["config", "greengate.pushGates", "inline"]);
    repo.stage("gate.sh", gate_script);
    repo.stage("amont.conf", conf);
    repo.commit("chore: base");
    trust(&repo);
    let base = head(&repo);
    repo.git(&["update-ref", "refs/remotes/origin/main", &base]);
    repo.stage("a.txt", "one\n");
    repo.commit("feat: a");
    let line = push_line("feat/x", &base, &head(&repo));
    (repo, line)
}

/// The parsed wait lines of `waits.jsonl`, in order: the release lines
/// (no `waited_ms`) left out.
pub(crate) fn waits(slots: &Path) -> Vec<serde_json::Value> {
    journal(slots)
        .into_iter()
        .filter(|line| line.get("waited_ms").is_some())
        .collect()
}

/// Every parsed line of `waits.jsonl`, release lines included.
pub(crate) fn journal(slots: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(slots.join("waits.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).expect("a waits.jsonl line is JSON"))
        .collect()
}

/// The release lines `pid` wrote.
fn releases(slots: &Path, pid: &serde_json::Value) -> Vec<serde_json::Value> {
    journal(slots)
        .into_iter()
        .filter(|line| line["outcome"] == "released" && &line["pid"] == pid)
        .collect()
}

/// `amont slot run` as an outside waiter on `slots`, running `script`.
fn outside_waiter(slots: &Path, script: &str) -> Child {
    crate::common::sandbox_env(&mut Command::new(env!("CARGO_BIN_EXE_greengate")))
        .args(["slot", "run", "--", "sh", "-c", script])
        .current_dir(crate::common::sandbox().join("cwd"))
        .env_remove("GREENHARNESS_HOST_SLOT")
        .env("GREENHARNESS_SLOT_DIR", slots)
        .env("GREENGATE_HOST_SLOTS", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn the outside waiter")
}

fn modified(path: &Path) -> std::time::SystemTime {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn wait_for_file(path: &Path) {
    let give_up = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !path.exists() {
        assert!(
            std::time::Instant::now() < give_up,
            "{} never appeared",
            path.display()
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Inside a rehearsal a pre-push keeps its slot from one heavy gate to the
/// next: one wait per land. The only slot is held 3 s; the first gate then
/// holds it until an outside waiter's ticket is in `slots/queue`, so the
/// second gate can only get the slot by the handoff. Without it the second
/// gate would queue behind the outside waiter, which keeps the slot 10 s.
///
/// The handoff is proved by events, not by the clock: the journal's one
/// `handed` row, for gate `two`, under gate `one`'s pid, and the outside
/// waiter's grant coming no earlier than the second gate's run. A wall-clock
/// bound (6 s, then 9 s) failed under load twice, at host load about 128 the
/// second time, and passed alone (f28).
#[test]
fn a_rehearsal_hands_its_slot_to_the_next_heavy_gate() {
    let slots = slot_dir("handoff");
    let (first, second, grant) = (
        slots.join("first"),
        slots.join("second"),
        slots.join("grant"),
    );
    let script = format!(
        "touch {first}\n\
         tries=0\n\
         while [ -z \"$(ls {queue} 2>/dev/null)\" ] && [ \"$tries\" -lt 600 ]; do\n\
         tries=$((tries + 1)); sleep 0.1; done\n",
        first = first.display(),
        queue = slots.join("queue").display(),
    );
    let (repo, line) = handoff_repo(
        &format!(
            "set onBusy wait\nset timeout 600\n\
             pre-push  one  *.txt  block  heavy sh gate.sh\n\
             pre-push  two  *.txt  block  heavy touch {}\n",
            second.display()
        ),
        &script,
    );
    let releaser = release_after(Holder::hold(&slots.join("slot-0")), &slots, 1);
    let waiter_slots = slots.clone();
    let (waiter_first, waiter_grant) = (first.clone(), grant.clone());
    let waiter = std::thread::spawn(move || {
        wait_for_file(&waiter_first);
        let script = format!("touch {}; sleep 10", waiter_grant.display());
        outside_waiter(&waiter_slots, &script)
    });
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &REHEARSAL);
    releaser.join().unwrap();
    let mut outside = waiter.join().unwrap();
    assert_eq!(code, 0, "{out}");
    assert!(first.exists() && second.exists(), "both gates run: {out}");
    wait_for_file(&grant);
    assert!(
        modified(&grant) >= modified(&second),
        "the outside waiter was granted before the second gate ran: no handoff; journal {:?}",
        waits(&slots)
    );
    let lines = waits(&slots);
    let handed: Vec<_> = lines.iter().filter(|l| l["outcome"] == "handed").collect();
    assert_eq!(handed.len(), 1, "{lines:?}");
    assert_eq!(handed[0]["name"], "two", "{lines:?}");
    assert_eq!(handed[0]["rehearsal"], true, "{lines:?}");
    let admitted = lines
        .iter()
        .find(|l| l["name"] == "one")
        .expect("the first gate's own line");
    assert_eq!(admitted["pid"], handed[0]["pid"], "{lines:?}");
    // The handed line names the sizing the slot was taken under.
    assert!(handed[0]["cap"].is_number(), "{lines:?}");
    assert_eq!(admitted["cap"], handed[0]["cap"], "{lines:?}");
    assert_eq!(admitted["cores"], handed[0]["cores"], "{lines:?}");
    // One lease, handed from gate one to gate two: one release line, held
    // from the first grant, and both wait lines count it.
    let released = releases(&slots, &admitted["pid"]);
    assert_eq!(released.len(), 1, "{:?}", journal(&slots));
    assert_eq!(released[0]["weight"], 1, "{released:?}");
    assert!(released[0]["held_ms"].is_u64(), "{released:?}");
    let granted = released[0]["granted_ms"].as_u64().expect("granted_ms");
    assert!(
        granted <= admitted["at_ms"].as_u64().unwrap(),
        "{released:?}"
    );
    assert!(admitted["holders"].as_u64() >= Some(1), "{lines:?}");
    assert!(handed[0]["holders"].as_u64() >= Some(1), "{lines:?}");
    let _ = outside.kill(); // best-effort: it sleeps for 10 s
    let _ = outside.wait(); // best-effort: reap
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A plain push releases its slot after each gate, as before.
#[test]
fn a_plain_push_does_not_hand_its_slot_over() {
    let slots = slot_dir("no-handoff");
    let (first, second) = (slots.join("first"), slots.join("second"));
    let (repo, line) = handoff_repo(
        &format!(
            "set onBusy wait\nset timeout 600\n\
             pre-push  one  *.txt  block  heavy touch {}\n\
             pre-push  two  *.txt  block  heavy touch {}\n",
            first.display(),
            second.display()
        ),
        "true\n",
    );
    let (code, out) = hook(
        &repo,
        "pre-push",
        &[],
        &slots,
        &line,
        &[("GREENGATE_ON_BUSY", "wait")],
    );
    assert_eq!(code, 0, "{out}");
    assert!(first.exists() && second.exists(), "{out}");
    let lines = waits(&slots);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().all(|l| l["outcome"] != "handed"), "{lines:?}");
    // A lease per gate: a release line for each.
    assert_eq!(
        releases(&slots, &lines[0]["pid"]).len(),
        2,
        "{:?}",
        journal(&slots)
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A gate that fails right after a handoff leaves no slot behind.
#[test]
fn a_failing_gate_after_a_handoff_frees_the_slot() {
    let slots = slot_dir("park-block");
    let first = slots.join("first");
    let (repo, line) = handoff_repo(
        &format!(
            "set onBusy wait\nset timeout 600\n\
             pre-push  one  *.txt  block  heavy touch {}\n\
             pre-push  two  *.txt  block  heavy false\n",
            first.display()
        ),
        "true\n",
    );
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &REHEARSAL);
    assert_ne!(code, 0, "{out}");
    assert!(first.exists(), "{out}");
    let leftovers: Vec<_> = std::fs::read_dir(slots.join("holders"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".who"))
                .collect()
        })
        .unwrap_or_default();
    assert!(leftovers.is_empty(), "a who file stayed: {leftovers:?}");
    let status = crate::common::sandbox_env(&mut Command::new(env!("CARGO_BIN_EXE_greengate")))
        .args(["slots", "--json"])
        .current_dir(crate::common::sandbox().join("cwd"))
        .env_remove("GREENHARNESS_HOST_SLOT")
        .env("GREENHARNESS_SLOT_DIR", &slots)
        .env("GREENGATE_HOST_SLOTS", "1")
        .output()
        .expect("amont slots");
    let json = String::from_utf8_lossy(&status.stdout);
    assert!(json.contains("\"held\":0"), "{json}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A light gate between two heavy ones runs under the parked slot: a child
/// `amont slot run` does not queue for it and inherits the first gate's
/// width, and the last gate still gets the handoff.
#[test]
fn a_nested_slot_run_under_a_parked_slot_does_not_queue() {
    let slots = slot_dir("park-nested");
    let (first_width, nested_width) = (slots.join("first-width"), slots.join("nested-width"));
    let last = slots.join("last");
    let script = format!(
        "case \"$1\" in first) printf '%s\\n' \"$CARGO_BUILD_JOBS\" > {first}; ;; \
         nested) {amont} slot run -- sh -c 'printf \"%s\\n\" \"$CARGO_BUILD_JOBS\" > {nested}' ;; esac\n",
        first = first_width.display(),
        amont = env!("CARGO_BIN_EXE_greengate"),
        nested = nested_width.display(),
    );
    let (repo, line) = handoff_repo(
        &format!(
            "set onBusy wait\nset timeout 600\n\
             pre-push  one     *.txt  block  heavy sh gate.sh first\n\
             pre-push  middle  *.txt  block  sh gate.sh nested\n\
             pre-push  three   *.txt  block  heavy touch {}\n",
            last.display()
        ),
        &script,
    );
    let releaser = release_after(Holder::hold(&slots.join("slot-0")), &slots, 1);
    let clear = [
        ("GREENGATE_REHEARSAL", "1"),
        ("GREENGATE_ON_BUSY", "wait"),
        ("CARGO_BUILD_JOBS", ""),
        ("RUST_TEST_THREADS", ""),
        ("MAKEFLAGS", ""),
    ];
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &clear);
    releaser.join().unwrap();
    assert_eq!(code, 0, "{out}");
    assert!(last.exists(), "{out}");
    let width = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();
    assert!(!width(&first_width).trim().is_empty(), "{out}");
    assert_eq!(width(&nested_width), width(&first_width), "{out}");
    let lines = waits(&slots);
    assert_eq!(lines.len(), 2, "the nested run recorded a wait: {lines:?}");
    assert_eq!(lines[1]["outcome"], "handed", "{lines:?}");
    assert_eq!(lines[1]["name"], "three", "{lines:?}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// Drop `holder` after `secs`, from another thread: a host busy for as long
/// as the test needs.
fn hold_for(holder: Holder, secs: u64) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        drop(holder);
    })
}

/// What land's pre-stage asks of the pre-push it spawns.
const PRESTAGE: [(&str, &str); 2] = [
    ("GREENGATE_REHEARSAL", "prestage;1"),
    ("GREENGATE_ON_BUSY", "wait"),
];

/// In land's pre-stage a warn gate waits at most `greengate.warnSlotWait`, then
/// defers to CI (ADR-0022): it never runs unqueued because its wait ended.
#[test]
fn a_prestage_warn_gate_stops_waiting_at_warn_slot_wait() {
    let slots = slot_dir("ceiling");
    let marker = slots.join("gate-ran");
    let (repo, line) = warn_gate_repo(&marker, "set onBusy wait\nset warnSlotWait 2");
    let holder = hold_for(Holder::hold(&slots.join("slot-0")), 30);
    let started = std::time::Instant::now();
    // The 1 s stall seam must not end a hook wait: only the ceiling does.
    let mut env = PRESTAGE.to_vec();
    env.push(("GREENHARNESS_SLOT_STALL_S", "1"));
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &env);
    let took = started.elapsed();
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("running it anyway"), "{out}");
    assert!(out.contains("deferred to CI"), "{out}");
    assert!(
        took >= std::time::Duration::from_secs(2),
        "the stall seam ended a hook wait: took {took:?}\n{out}"
    );
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(waits.contains("\"end\":\"ceiling\""), "{waits}");
    assert!(!waits.contains("\"end\":\"stalled\""), "{waits}");
    assert!(
        !marker.exists(),
        "a wait that ended never runs the gate: {out}"
    );
    assert!(
        took < std::time::Duration::from_secs(20),
        "took {took:?}\n{out}"
    );
    // f34: the deferral is on record for the pushed tree, where land reads
    // it back to name the gate as `deferred`.
    let tree = String::from_utf8_lossy(&repo.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();
    let note = repo.git(&["notes", "--ref", "greengate-gate", "show", &tree]);
    let body = String::from_utf8_lossy(&note.stdout).into_owned();
    assert!(
        body.lines()
            .any(|l| l.starts_with("run ") && l.contains(" pre-push-probe deferred ")),
        "{body}"
    );
    holder.join().unwrap();
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A rehearsal nobody marked as land's pre-stage keeps waiting for the slot.
#[test]
fn an_unmarked_rehearsal_has_no_ceiling() {
    let slots = slot_dir("no-ceiling");
    let marker = slots.join("gate-ran");
    let (repo, line) = warn_gate_repo(&marker, "set onBusy wait\nset warnSlotWait 2");
    let holder = hold_for(Holder::hold(&slots.join("slot-0")), 30);
    let started = std::time::Instant::now();
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &REHEARSAL);
    let took = started.elapsed();
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("running it anyway"), "{out}");
    assert!(marker.exists(), "{out}");
    assert!(
        took >= std::time::Duration::from_secs(28),
        "took {took:?}\n{out}"
    );
    holder.join().unwrap();
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A `block` gate of land's pre-stage is not cut short: its verdict can stop
/// the push.
#[test]
fn a_prestage_block_gate_has_no_ceiling() {
    let slots = slot_dir("block-ceiling");
    let marker = slots.join("gate-ran");
    let (repo, line) = handoff_repo(
        &format!(
            "set onBusy wait\nset timeout 600\nset warnSlotWait 2\n\
             pre-push  probe  *.txt  block  heavy touch {}\n",
            marker.display()
        ),
        "true\n",
    );
    let holder = hold_for(Holder::hold(&slots.join("slot-0")), 30);
    let started = std::time::Instant::now();
    let (code, out) = hook(&repo, "pre-push", &[], &slots, &line, &PRESTAGE);
    let took = started.elapsed();
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("running it anyway"), "{out}");
    assert!(marker.exists(), "{out}");
    assert!(
        took >= std::time::Duration::from_secs(28),
        "took {took:?}\n{out}"
    );
    holder.join().unwrap();
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// ADR-0022 as amended for the hook path: under the default `onBusy wait` a
/// heavy check has no stall window. Beside a holder that never lets go, with
/// the stall seam at 1 s, it is still waiting after that second and defers
/// to CI at the ceiling (`greengate.timeout`), says why, leaves the `onBusy
/// wait` hint out, and journals `"end":"ceiling"`, never `stalled`.
#[test]
fn a_hook_check_has_no_stall_end_under_onbusy_wait() {
    let repo = Repo::new();
    repo.stage("gate.sh", "printf x >> gate.log\n");
    repo.stage(
        "amont.conf",
        "set timeout 3\npre-commit  gate  *.txt  block  heavy sh gate.sh\n",
    );
    repo.commit("chore: base");
    trust(&repo);
    let slots = slot_dir("stall-wait");
    let _holder = Holder::hold(&slots.join("slot-0"));
    repo.stage("a.txt", "one\n");
    let started = std::time::Instant::now();
    let (code, out) = hook(
        &repo,
        "pre-commit",
        &[],
        &slots,
        "",
        &[("GREENHARNESS_SLOT_STALL_S", "1")],
    );
    let took = started.elapsed();
    assert_eq!(code, 0, "a deferred block gate must not block: {out}");
    assert!(
        took >= std::time::Duration::from_secs(3),
        "the 1 s stall seam must not end a hook wait: took {took:?}\n{out}"
    );
    assert!(out.contains("deferred to CI"), "{out}");
    assert!(
        out.contains("GREENGATE_ON_BUSY=now"),
        "the skip is offered: {out}"
    );
    assert!(
        !out.contains("set onBusy wait"),
        "the hint stops nothing here: {out}"
    );
    assert_eq!(runs(&repo, "gate.log"), 0, "never run unqueued: {out}");
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(
        waits.contains("\"outcome\":\"deferred\",\"end\":\"ceiling\""),
        "{waits}"
    );
    assert!(!waits.contains("\"end\":\"stalled\""), "{waits}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// `GREENGATE_ON_BUSY=now` runs a heavy check at once beside a holder,
/// unqueued, says so, and journals `now`.
#[test]
fn now_runs_a_heavy_check_at_once_and_journals_it() {
    let repo = Repo::new();
    repo.stage("gate.sh", "printf x >> gate.log\n");
    repo.stage(
        "amont.conf",
        "pre-commit  gate  *.txt  block  heavy sh gate.sh\n",
    );
    repo.commit("chore: base");
    trust(&repo);
    let slots = slot_dir("now");
    let _holder = Holder::hold(&slots.join("slot-0"));
    repo.stage("a.txt", "one\n");
    let started = std::time::Instant::now();
    let (code, out) = hook(
        &repo,
        "pre-commit",
        &[],
        &slots,
        "",
        &[("GREENGATE_ON_BUSY", "now")],
    );
    assert_eq!(code, 0, "{out}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(30),
        "now waited: {out}"
    );
    assert_eq!(runs(&repo, "gate.log"), 1, "now runs it: {out}");
    assert!(out.contains("skips the host slot queue"), "{out}");
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(waits.contains("\"outcome\":\"now\""), "{waits}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}
