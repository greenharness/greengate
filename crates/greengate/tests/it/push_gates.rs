//! ADR-0018: heavy gates run before the push connection.
//!
//! - A bare push whose heavy gates (scoped ones its range touches) carry no
//!   stamp refuses at once under `greengate.pushGates refuse` (the default), runs
//!   none of them, and names `amont land`. `inline` keeps the old behaviour.
//! - The hook of `amont land`'s own push (`GREENGATE_LAND`) refuses with a
//!   sentinel land matches: `remote-moved` only when the range's remote side is
//!   not what the pre-stage saw, `evidence-missing` otherwise.
//! - `amont land` runs the owed gates first, then pushes; a failing gate or
//!   `greengate.pushStamps false` pushes nothing.
//! - An unwalkable range fails closed; a deletion is never refused.
//!
//! Gates are a node script appending to an ABSOLUTE log: inside a rehearsal
//! snapshot the working directory is the snapshot, not the clone.
//!
//! Unix only: the fixtures are trusted and installed through `tree_gates`,
//! which is Unix only, and the audit tool is a `sh` script.
#![cfg(unix)]

use crate::common::{self, missing, Repo};
use std::process::Stdio;

const SKIP: &str = "passed on this exact tree earlier — not repeating it here";

fn head(r: &Repo) -> String {
    String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD"]).stdout)
        .trim()
        .to_string()
}

/// Run the pre-push hook on one ref line, with `env` added. Returns the exit
/// code, stdout and stderr.
fn hook(r: &Repo, line: &str, env: &[(&str, &str)]) -> (i32, String, String) {
    let mut cmd = common::amont_cmd();
    cmd.arg("--hooks-dir")
        .arg(r.path(".git/hooks"))
        .arg("pre-push")
        .current_dir(&r.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("spawn");
    {
        use std::io::Write;
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(line.as_bytes())
            .expect("write");
    }
    let out = child.wait_with_output().expect("wait");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn push_line(from: &str, to: &str) -> String {
    format!("refs/heads/feat/x {to} refs/heads/feat/x {from}\n")
}

fn runs(log: &std::path::Path) -> usize {
    std::fs::read_to_string(log).map(|s| s.len()).unwrap_or(0)
}

/// A repo with one pre-push gate scoped to `*.txt` (severity `sev`, exiting
/// `exit`), logging each run to an absolute path, and one `.txt` commit to
/// push. Returns the repo, the base sha and the log path.
fn gated(sev: &str, exit: i32) -> (Repo, String, std::path::PathBuf) {
    let r = Repo::new();
    let log = r.path(".git/gate.log");
    r.stage(
        "gate.js",
        &format!(
            "require('fs').appendFileSync({:?},'x'); process.exit({exit})\n",
            log.to_str().expect("utf8")
        ),
    );
    r.commit("chore: base");
    let base = head(&r);
    // What a rehearsal or `run --stamp` diffs against when the branch has no
    // upstream: the remote's default branch, here at the base commit.
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    // greengate 4.0's own manifest name; the other fixtures keep the 3.x
    // one, which an unswept repository still commits.
    r.stage(
        "greengate.conf",
        &crate::common::maintenance(format!("pre-push    suite  *.txt  {sev}  node gate.js\n")),
    );
    r.commit("chore: the gate");
    crate::tree_gates::trust_and_install(&r);
    r.stage("a.txt", "hello\n");
    r.commit("feat: something to push");
    (r, base, log)
}

#[test]
fn a_bare_push_refuses_an_unstamped_heavy_gate_and_runs_none() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    let (code, out, err) = hook(&r, &push_line(&base, &head(&r)), &[]);
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0, "no heavy gate starts in a refused push");
    assert!(err.contains("push gate has not run on"), "{err}");
    assert!(err.contains("pre-push-suite"), "{err}");
    assert!(
        err.contains(&format!("{} land", greengate_runtime::names::BIN)),
        "{err}"
    );
    assert!(
        err.contains(&format!(
            "{} rehearse --wait",
            greengate_runtime::names::BIN
        )),
        "{err}"
    );
    for line in err
        .lines()
        .filter(|l| l.contains(&format!("{} land", greengate_runtime::names::BIN)))
    {
        assert!(line.chars().count() <= 80, "{line:?}");
    }
}

#[test]
fn inline_runs_the_gate_in_the_push_as_before() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    r.git(&["config", "greengate.pushGates", "inline"]);
    let (code, out, err) = hook(&r, &push_line(&base, &head(&r)), &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 1);
}

#[test]
fn a_stamped_tree_passes_a_refusing_push_without_running_the_gate() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    // Earn the stamp the way a person would: rehearse.
    let out = common::amont_cmd()
        .args(["run", "--stamp"])
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .output()
        .expect("amont run --stamp");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let before = runs(&log);
    let (code, so, se) = hook(&r, &push_line(&base, &head(&r)), &[]);
    assert_eq!(code, 0, "{so}{se}");
    assert!(so.contains(SKIP) || se.contains(SKIP), "{so}{se}");
    assert_eq!(runs(&log), before, "the stamped gate is not run again");
}

#[test]
fn stamp_reuse_off_names_the_setting_and_never_offers_a_rehearsal() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    r.git(&["config", "greengate.pushStamps", "false"]);
    let (code, out, err) = hook(&r, &push_line(&base, &head(&r)), &[]);
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0);
    assert!(err.contains("greengate.pushStamps"), "{err}");
    assert!(
        !err.contains(&format!(
            "{} rehearse --wait",
            greengate_runtime::names::BIN
        )),
        "{err}"
    );
}

#[test]
fn lands_own_push_with_an_unchanged_range_reports_missing_evidence_not_a_moved_remote() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    let tip = head(&r);
    let land = format!("{tip} {base}");
    let (code, out, err) = hook(&r, &push_line(&base, &tip), &[("GREENGATE_LAND", &land)]);
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0);
    assert!(err.contains("greengate-land: evidence-missing"), "{err}");
    assert!(!err.contains("greengate-land: remote-moved"), "{err}");
}

#[test]
fn lands_own_push_whose_remote_side_moved_says_so() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    let tip = head(&r);
    // The pre-stage saw the branch as new; the push finds `base` there.
    let land = format!("{tip} 0000000000000000000000000000000000000000");
    let (code, out, err) = hook(&r, &push_line(&base, &tip), &[("GREENGATE_LAND", &land)]);
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0);
    assert!(err.contains("greengate-land: remote-moved"), "{err}");
}

#[test]
fn a_malformed_land_variable_refuses_and_is_never_a_moved_remote() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    let tip = head(&r);
    let (code, out, err) = hook(
        &r,
        &push_line(&base, &tip),
        &[("GREENGATE_LAND", "not a sha")],
    );
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0);
    assert!(err.contains("GREENGATE_LAND"), "{err}");
    assert!(!err.contains("greengate-land: remote-moved"), "{err}");
}

#[test]
fn a_deletion_is_never_refused() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    let zeros = "0000000000000000000000000000000000000000";
    let line = format!("(delete) {zeros} refs/heads/feat/x {base}\n");
    let (code, out, err) = hook(&r, &line, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0);
}

/// A parentless empty-tree commit: the record a ticket-id reservation pushes.
fn empty_root(r: &Repo) -> String {
    let out = r.git(&[
        "commit-tree",
        "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
        "-m",
        "reserve follow-ups amber-otter",
    ]);
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn a_ticket_id_reservation_owes_no_push_gate() {
    if missing("node") {
        return;
    }
    let (r, _, log) = gated_any("block", 0);
    let zeros = "0000000000000000000000000000000000000000";
    let root = empty_root(&r);
    let dst = "refs/programmes/ids/follow-ups/amber-otter";
    let line = format!("{root} {root} {dst} {zeros}\n");
    let (code, out, err) = hook(&r, &line, &[]);
    assert_eq!(code, 0, "a reservation is not refused: {out}{err}");
    assert_eq!(runs(&log), 0, "no gate runs for a reservation");
}

#[test]
fn the_same_commit_on_a_branch_or_elsewhere_is_still_gated() {
    if missing("node") {
        return;
    }
    let (r, _, log) = gated_any("block", 0);
    let zeros = "0000000000000000000000000000000000000000";
    let root = empty_root(&r);
    // Outside the namespace, and a non-root commit inside it, are gated.
    let child = String::from_utf8_lossy(
        &r.git(&[
            "commit-tree",
            "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
            "-p",
            "HEAD",
            "-m",
            "child",
        ])
        .stdout,
    )
    .trim()
    .to_string();
    // Each is judged as any push is: its gate is refused or run, never skipped.
    for (src, dst) in [
        (root.as_str(), "refs/heads/feat/y"),
        (root.as_str(), "refs/relais/ids/follow-ups/amber-otter"),
        (child.as_str(), "refs/programmes/ids/follow-ups/amber-otter"),
    ] {
        let before = runs(&log);
        let line = format!("{src} {src} {dst} {zeros}\n");
        let (code, out, err) = hook(&r, &line, &[]);
        let refused = code != 0 && err.contains("push gate has not run on");
        assert!(
            refused || runs(&log) > before,
            "{dst} from {src} is gated: {code} {out}{err}"
        );
    }
}

#[test]
fn a_branch_pushed_beside_a_reservation_is_still_gated() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("block", 0);
    let zeros = "0000000000000000000000000000000000000000";
    let root = empty_root(&r);
    let dst = "refs/programmes/ids/follow-ups/amber-otter";
    let line = format!(
        "{root} {root} {dst} {zeros}\n{}",
        push_line(&base, &head(&r))
    );
    let (code, out, err) = hook(&r, &line, &[]);
    assert_ne!(code, 0, "the branch's gate is owed: {out}{err}");
    assert!(err.contains("push gate has not run on"), "{err}");
    assert_eq!(runs(&log), 0);
}

#[test]
fn a_push_of_the_merge_line_owes_no_push_gate() {
    if missing("node") {
        return;
    }
    let (repo, _, log) = gated_any("block", 0);
    let zeros = "0000000000000000000000000000000000000000";
    let root = empty_root(&repo);
    // The line's first push, then one over another such commit.
    let held = String::from_utf8_lossy(
        &repo
            .git(&[
                "commit-tree",
                "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
                "-m",
                "the line so far",
            ])
            .stdout,
    )
    .trim()
    .to_string();
    assert_ne!(held, root);
    for remote in [zeros, held.as_str()] {
        let line = format!("{root} {root} refs/merge-turn/main {remote}\n");
        let (code, out, err) = hook(&repo, &line, &[]);
        assert_eq!(code, 0, "over {remote}, not refused: {out}{err}");
        assert_eq!(runs(&log), 0, "over {remote}, no gate runs");
    }
}

#[test]
fn any_other_commit_under_the_merge_line_is_still_gated() {
    if missing("node") {
        return;
    }
    let (repo, _, log) = gated_any("block", 0);
    let zeros = "0000000000000000000000000000000000000000";
    let root = empty_root(&repo);
    let child = String::from_utf8_lossy(
        &repo
            .git(&[
                "commit-tree",
                "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
                "-p",
                "HEAD",
                "-m",
                "child",
            ])
            .stdout,
    )
    .trim()
    .to_string();
    // A root commit that carries files: HEAD's tree, no parent.
    let full = String::from_utf8_lossy(
        &repo
            .git(&["commit-tree", "HEAD^{tree}", "-m", "full"])
            .stdout,
    )
    .trim()
    .to_string();
    for (src, dst) in [
        (child.as_str(), "refs/merge-turn/main"),
        (full.as_str(), "refs/merge-turn/main"),
        (root.as_str(), "refs/heads/feat/merge-turn"),
    ] {
        let before = runs(&log);
        let line = format!("{src} {src} {dst} {zeros}\n");
        let (code, out, err) = hook(&repo, &line, &[]);
        let refused = code != 0 && err.contains("push gate has not run on");
        assert!(
            refused || runs(&log) > before,
            "{dst} from {src} is gated: {code} {out}{err}"
        );
    }
}

/// `gated` with the gate scoped to every path, so any tree it is owed on.
fn gated_any(sev: &str, exit: i32) -> (Repo, String, std::path::PathBuf) {
    let r = Repo::new();
    let log = r.path(".git/gate.log");
    r.stage(
        "gate.js",
        &format!(
            "require('fs').appendFileSync({:?},'x'); process.exit({exit})\n",
            log.to_str().expect("utf8")
        ),
    );
    r.commit("chore: base");
    let base = head(&r);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    r.stage(
        "greengate.conf",
        &crate::common::maintenance(format!("pre-push    suite  *  {sev}  node gate.js\n")),
    );
    r.commit("chore: the gate");
    crate::tree_gates::trust_and_install(&r);
    (r, base, log)
}

#[test]
fn an_unwalkable_range_fails_closed_and_refuses() {
    if missing("node") {
        return;
    }
    let (r, _base, log) = gated("block", 0);
    // A remote tip this clone never fetched: the range cannot be walked, and
    // "nothing changed" would skip every gate.
    let ghost = "1234567890123456789012345678901234567890";
    let (code, out, err) = hook(&r, &push_line(ghost, &head(&r)), &[]);
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0);
    assert!(err.contains("pre-push-suite"), "{err}");
}

#[test]
fn a_warning_gate_rehearsed_earlier_is_not_asked_for_again_and_is_not_a_pass() {
    if missing("node") {
        return;
    }
    let (r, base, log) = gated("warn", 1);
    let out = common::amont_cmd()
        .args(["rehearse", "--wait"])
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .output()
        .expect("amont rehearse");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let after_rehearsal = runs(&log);
    assert_eq!(after_rehearsal, 1, "the rehearsal ran the gate once");
    let (code, so, se) = hook(&r, &push_line(&base, &head(&r)), &[]);
    assert_eq!(code, 0, "a gate that completed is not refused: {so}{se}");
    assert_eq!(runs(&log), after_rehearsal, "and not run again");
    // Never a pass: no push stamp names it.
    let tree = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();
    // The note's first line holds the pass tokens; later lines are run
    // evidence, which names every gate that ran, failures included.
    let stamp = r.git(&["notes", "--ref", "greengate-gate", "show", &tree]);
    let body = String::from_utf8_lossy(&stamp.stdout).into_owned();
    let tokens = body.lines().next().unwrap_or("");
    assert!(
        !tokens.contains("pre-push-suite"),
        "a warning is recorded as completed, never stamped as passed: {body}"
    );
    let done = r.git(&["notes", "--ref", "greengate-gate-done", "show", &tree]);
    assert!(
        String::from_utf8_lossy(&done.stdout).contains("pre-push-suite"),
        "the completion is recorded in its own ref"
    );
}

/// f129: a gate that PASSES under `warn` earns no tree stamp (its verdict may
/// read more than the tree), only an hour-long completion, so the push right
/// after its own rehearsal still does not run it twice.
#[test]
fn a_gate_that_passes_under_warn_is_completed_for_an_hour_never_stamped() {
    if missing("node") {
        return;
    }
    let (repo, base, log) = gated("warn", 0);
    let out = common::amont_cmd()
        .args(["rehearse", "--wait"])
        .current_dir(&repo.dir)
        .stdin(Stdio::null())
        .output()
        .expect("amont rehearse");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !stdout.contains("stamped pre-push-suite"),
        "a warn pass is not announced as stamped: {stdout}"
    );
    let after_rehearsal = runs(&log);
    assert_eq!(after_rehearsal, 1, "the rehearsal ran the gate once");
    let (code, so, se) = hook(&repo, &push_line(&base, &head(&repo)), &[]);
    assert_eq!(code, 0, "{so}{se}");
    assert_eq!(
        runs(&log),
        after_rehearsal,
        "the push does not run it again"
    );
    let tree = String::from_utf8_lossy(&repo.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();
    let stamp = repo.git(&["notes", "--ref", "greengate-gate", "show", &tree]);
    let body = String::from_utf8_lossy(&stamp.stdout).into_owned();
    assert!(
        !body.lines().next().unwrap_or("").contains("pre-push-suite"),
        "no stamp for a warn pass: {body}"
    );
    let done = repo.git(&["notes", "--ref", "greengate-gate-done", "show", &tree]);
    let done = String::from_utf8_lossy(&done.stdout).into_owned();
    assert!(
        done.contains("passed-under-warn:") && done.contains("pre-push-suite"),
        "the pass is a completion: {done}"
    );
}

/// f129: a stamp written while the gate blocked does not skip it once it is
/// `warn` (a stamp from an older greengate, or a gate downgraded since).
#[test]
fn a_stamp_written_under_block_does_not_skip_a_gate_now_warn() {
    if missing("node") {
        return;
    }
    let (repo, base, log) = gated("block", 0);
    let out = common::amont_cmd()
        .args(["rehearse", "--wait"])
        .current_dir(&repo.dir)
        .stdin(Stdio::null())
        .output()
        .expect("amont rehearse");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(runs(&log), 1);
    let (code, so, se) = hook(&repo, &push_line(&base, &head(&repo)), &[]);
    assert_eq!(code, 0, "stamped under block: skipped: {so}{se}");
    assert_eq!(runs(&log), 1);
    repo.git(&["config", "greengate.severity.pre-push-suite", "warn"]);
    let (code, so, se) = hook(&repo, &push_line(&base, &head(&repo)), &[]);
    // Under the default `refuse` policy the push does not run the gate: the
    // stamp is no longer honoured, so it owes a rehearsal or land.
    assert_ne!(code, 0, "the old stamp skipped a warn gate: {so}{se}");
    assert_eq!(runs(&log), 1, "{so}{se}");
    assert!(se.contains("push gate has not run on"), "{se}");
    // The rehearsal does not call the old stamp "already stamped": it runs the
    // gate again, and its pass is then a completion the push honours.
    let again = common::amont_cmd()
        .args(["rehearse", "--wait"])
        .current_dir(&repo.dir)
        .stdin(Stdio::null())
        .output()
        .expect("amont rehearse");
    assert!(again.status.success(), "rehearse again");
    assert_eq!(runs(&log), 2, "the rehearsal ran the warn gate again");
    let (code, so, se) = hook(&repo, &push_line(&base, &head(&repo)), &[]);
    assert_eq!(code, 0, "{so}{se}");
    assert_eq!(runs(&log), 2, "{so}{se}");
}

/// A land fixture: a branch whose push owes the `*.txt` gate, hooks installed.
fn land_fixture(exit: i32) -> (crate::land::Fx, std::path::PathBuf) {
    land_fixture_at("block", exit)
}

/// [`land_fixture`] with the gate at severity `sev`.
fn land_fixture_at(sev: &str, exit: i32) -> (crate::land::Fx, std::path::PathBuf) {
    let fx = crate::land::fixture("feat/gated");
    let log = fx.r.path(".git/gate.log");
    fx.r.stage(
        "gate.js",
        &format!(
            "require('fs').appendFileSync({:?},'x'); process.exit({exit})\n",
            log.to_str().expect("utf8")
        ),
    );
    fx.r.stage(
        "greengate.conf",
        &crate::common::maintenance(format!("pre-push    suite  *.txt  {sev}  node gate.js\n")),
    );
    fx.r.commit("chore: the gate");
    crate::tree_gates::trust_and_install(&fx.r);
    (fx, log)
}

#[test]
fn land_runs_the_gate_before_the_push_and_the_push_does_not_repeat_it() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture(0);
    let ran = crate::land::land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(runs(&log), 1, "once, in the pre-stage: {}", ran.stderr);
    assert!(ran.stderr.contains("before git connects"), "{}", ran.stderr);
    assert!(
        ran.stderr.contains(SKIP),
        "the push's hook skips it: {}",
        ran.stderr
    );
    assert_eq!(crate::land::tip(&fx, "feat/gated"), crate::land::head(&fx));
    // stdout is the report alone, one JSON document.
    let doc = ran.stdout.trim();
    assert!(doc.starts_with('{') && doc.ends_with('}'), "{doc}");
    assert!(
        doc.contains(
            "\"gates\":{\"owed\":[\"pre-push-suite\"],\"prestage\":\"ran\",\"unpassed\":[]}"
        ),
        "{doc}"
    );
    // f34: a gate that passed is not named as one that did not.
    assert!(!ran.stderr.contains("did not pass"), "{}", ran.stderr);
}

/// f36: the gate's evidence is lost between the pre-stage's rehearsal and
/// land's read (the `GREENGATE_TEST_LOSE_EVIDENCE` seam). The owed gate reads
/// `unknown`, never `passed`; the push hook then refuses and nothing moves.
#[test]
fn a_lost_note_names_the_owed_gate_unknown() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture(0);
    let ran = crate::land::land_env(
        &fx,
        &["--json"],
        None,
        &[("GREENGATE_TEST_LOSE_EVIDENCE", "1")],
    );
    assert_eq!(ran.code, 1, "refused: {}{}", ran.stdout, ran.stderr);
    assert!(
        ran.stderr
            .contains("test seam GREENGATE_TEST_LOSE_EVIDENCE set"),
        "{}",
        ran.stderr
    );
    assert!(ran.stderr.contains("evidence-missing"), "{}", ran.stderr);
    assert!(
        ran.stdout
            .contains("\"unpassed\":[{\"gate\":\"pre-push-suite\",\"outcome\":\"unknown\"}]"),
        "{}",
        ran.stdout
    );
    assert!(
        !ran.stdout.contains("\"outcome\":\"passed\""),
        "{}",
        ran.stdout
    );
    assert_eq!(
        runs(&log),
        1,
        "the pre-stage ran it once, the hook never: {}",
        ran.stderr
    );
    let pushed = std::process::Command::new("git")
        .arg("-C")
        .arg(&fx.bare)
        .args(["rev-parse", "--verify", "-q", "refs/heads/feat/gated"])
        .output()
        .expect("git");
    assert!(!pushed.status.success(), "nothing was pushed");
}

/// f36 control: the same land without the seam reports no unpassed gate, so
/// the `unknown` above comes from the lost evidence and not the fixture.
#[test]
fn without_the_seam_the_same_land_reports_nothing_unpassed() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture(0);
    let ran = crate::land::land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    assert!(ran.stdout.contains("\"unpassed\":[]"), "{}", ran.stdout);
    assert_eq!(runs(&log), 1, "{}", ran.stderr);
}

/// f34: a `warn` gate that fails in the pre-stage does not stop the land,
/// and the land says so: a line before the verdict, and `gates.unpassed`.
#[test]
fn land_names_a_warn_gate_that_failed_in_the_pre_stage() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture_at("warn", 1);
    let ran = crate::land::land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(runs(&log), 1, "{}", ran.stderr);
    assert!(
        ran.stdout.contains("\"status\":\"landed\""),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stdout
            .contains("\"unpassed\":[{\"gate\":\"pre-push-suite\",\"outcome\":\"failed\"}]"),
        "{}",
        ran.stdout
    );
    let line = "gate pre-push-suite did not pass (failed)";
    let lines: Vec<&str> = ran.stderr.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == line)
        .unwrap_or_else(|| panic!("no {line:?} in {}", ran.stderr));
    assert_eq!(
        at + 2,
        lines.len(),
        "right before the verdict: {}",
        ran.stderr
    );
}

/// f34: a land whose only gate is already stamped (a rehearsal passed it)
/// runs nothing, names nothing, and reports `"unpassed":[]`: the skip is on
/// record as covered, so it is a pass, not an `unknown`.
#[test]
fn an_all_stamped_land_names_no_gate() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture(0);
    let out = common::amont_cmd()
        .args(["rehearse", "--wait"])
        .current_dir(&fx.r.dir)
        .stdin(Stdio::null())
        .output()
        .expect("rehearse");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let after_rehearsal = runs(&log);
    let ran = crate::land::land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(runs(&log), after_rehearsal, "not run again: {}", ran.stderr);
    assert!(ran.stdout.contains("\"unpassed\":[]"), "{}", ran.stdout);
    assert!(!ran.stderr.contains("did not pass"), "{}", ran.stderr);
}

/// f34: a `warn` gate answered from an earlier rehearsal's record is not
/// run again, and still named as not passed (the done-note says why).
#[test]
fn land_names_a_warn_gate_answered_from_an_earlier_rehearsal() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture_at("warn", 1);
    let out = common::amont_cmd()
        .args(["rehearse", "--wait"])
        .current_dir(&fx.r.dir)
        .stdin(Stdio::null())
        .output()
        .expect("rehearse");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let after_rehearsal = runs(&log);
    let ran = crate::land::land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(runs(&log), after_rehearsal, "not run again: {}", ran.stderr);
    assert!(
        ran.stdout
            .contains("\"unpassed\":[{\"gate\":\"pre-push-suite\",\"outcome\":\"failed\"}]"),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stderr
            .contains("gate pre-push-suite did not pass (failed)"),
        "{}",
        ran.stderr
    );
}

/// A declared gate whose program is not installed has no identity, so no
/// stamp or record can ever answer for it. It must not be owed: it runs in the
/// push, fails to start, and warns, as before 2.0, and land lands.
#[test]
fn a_gate_whose_program_is_missing_never_blocks_a_land() {
    let fx = crate::land::fixture("feat/missing-tool");
    let base = crate::land::head(&fx);
    fx.r.stage(
        "amont.conf",
        &crate::common::maintenance(
            "pre-push    lint  *.txt  block  definitely-not-a-program-xyz --check\n",
        ),
    );
    fx.r.commit("chore: a gate nobody installed");
    crate::tree_gates::trust_and_install(&fx.r);
    fx.r.stage("a.txt", "hello\n");
    fx.r.commit("feat: something the gate judges");
    let tip = crate::land::head(&fx);
    // A bare push does not refuse over it.
    let (code, out, err) = hook(&fx.r, &push_line(&base, &tip), &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        format!("{out}{err}").contains("pre-push-lint could not run"),
        "it ran in the push and said it could not: {out}{err}"
    );
    // And land lands, every time.
    for attempt in 0..2 {
        let ran = crate::land::land(&fx, &[]);
        assert_eq!(
            ran.code, 0,
            "attempt {attempt}: {}{}",
            ran.stdout, ran.stderr
        );
    }
    assert_eq!(crate::land::tip(&fx, "feat/missing-tool"), tip);
}

#[test]
fn a_failing_gate_in_the_pre_stage_pushes_nothing() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture(1);
    let ran = crate::land::land(&fx, &["--json"]);
    assert_eq!(ran.code, 1, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(runs(&log), 1);
    let pushed = std::process::Command::new("git")
        .args(["rev-parse", "--verify", "-q", "refs/heads/feat/gated"])
        .current_dir(&fx.bare)
        .output()
        .expect("git");
    assert!(!pushed.status.success(), "nothing reached the origin");
    assert!(
        ran.stdout.contains("\"prestage\":\"failed\""),
        "{}",
        ran.stdout
    );
    // f34: the failed gate is named, in the text before the verdict and in
    // the JSON, without claiming the push went through.
    assert!(
        ran.stdout
            .contains("\"unpassed\":[{\"gate\":\"pre-push-suite\",\"outcome\":\"failed\"}]"),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stderr
            .contains("gate pre-push-suite did not pass (failed)"),
        "{}",
        ran.stderr
    );
}

#[test]
fn land_with_stamp_reuse_off_refuses_before_any_gate_runs() {
    if missing("node") {
        return;
    }
    let (fx, log) = land_fixture(0);
    fx.r.git(&["config", "greengate.pushStamps", "false"]);
    let ran = crate::land::land(&fx, &[]);
    assert_eq!(ran.code, 1, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(runs(&log), 0);
    assert!(
        ran.stderr.contains("greengate.pushStamps"),
        "{}",
        ran.stderr
    );
}

#[test]
fn a_tag_push_of_an_unstamped_commit_refuses_until_run_stamp_stamps_it() {
    if missing("node") {
        return;
    }
    let (r, _base, log) = gated("block", 0);
    let tip = head(&r);
    let zeros = "0000000000000000000000000000000000000000";
    let line = format!("refs/tags/v1.0.0 {tip} refs/tags/v1.0.0 {zeros}\n");
    let (code, out, err) = hook(&r, &line, &[]);
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 0);
    assert!(err.contains("pre-push-suite"), "{err}");
    // The tag's own land, never the branch remedies, whose records do not
    // answer for a release.
    assert!(
        err.contains(&format!(
            "{} land --tag v1.0.0",
            greengate_runtime::names::BIN
        )),
        "{err}"
    );
    assert!(
        !err.contains(&format!(
            "{} rehearse --wait",
            greengate_runtime::names::BIN
        )),
        "{err}"
    );
    let stamped = common::amont_cmd()
        .args(["run", "--stamp"])
        .current_dir(&r.dir)
        .stdin(Stdio::null())
        .output()
        .expect("amont run --stamp");
    assert!(
        stamped.status.success(),
        "{}",
        String::from_utf8_lossy(&stamped.stderr)
    );
    let (code, out, err) = hook(&r, &line, &[]);
    assert_eq!(code, 0, "the stamped tag push passes: {out}{err}");
}

// Phase 1b: dependency audits off the connection (ADR-0018). A repository
// tracking `go.sum` is opted into `audit-go`; a fake `govulncheck` logs each
// run to an absolute path and answers from marker files: `VULN` → exit 1 with
// a GO- id (a vulnerability), `OFFLINE` → exit 1 with no id (could not check),
// neither → exit 0 (clean).

/// A land fixture opted into audit-go, and the fake tool's bin dir and log.
fn audit_fixture() -> (crate::land::Fx, std::path::PathBuf, std::path::PathBuf) {
    let fx = crate::land::fixture("feat/audited");
    let bin = fx.r.path(".git/fakebin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let log = fx.r.path(".git/audit.log");
    let marks = fx.r.path(".git");
    let tool = bin.join("govulncheck");
    std::fs::write(
        &tool,
        format!(
            "#!/bin/sh\nprintf x >> {log:?}\n\
             if [ -e {m:?}/VULN ]; then echo 'Vulnerability #1: GO-2026-0001'; exit 3; fi\n\
             if [ -e {m:?}/OFFLINE ]; then echo 'fetching vulndb: no route to host'; exit 1; fi\n\
             echo 'No vulnerabilities found.'\n",
            log = log.to_str().expect("utf8"),
            m = marks.to_str().expect("utf8"),
        ),
    )
    .expect("write tool");
    common::fixture_exec(&tool, &std::fs::read_to_string(&tool).expect("read"));
    fx.r.stage("go.sum", "example.com/m v1.0.0 h1:abc=\n");
    fx.r.stage("go.mod", "module example.com/x\n");
    fx.r.commit("chore: go module");
    crate::tree_gates::trust_and_install(&fx.r);
    (fx, bin, log)
}

fn audit_records(r: &Repo) -> String {
    String::from_utf8_lossy(&r.git(&["notes", "--ref", "greengate-audit", "list"]).stdout)
        .into_owned()
}

#[test]
fn land_runs_the_audit_once_and_a_later_docs_push_replays_it() {
    let (fx, bin, log) = audit_fixture();
    let ran = crate::land::land_with(&fx, &["--json"], Some(&bin));
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    assert_eq!(runs(&log), 1, "once, in the pre-stage: {}", ran.stderr);
    assert!(
        ran.stderr.contains("replaying the audit recorded"),
        "{}",
        ran.stderr
    );
    assert!(!audit_records(&fx.r).is_empty(), "a record was written");
    // A docs-only commit: same lockfiles, same key — a bare push replays.
    fx.r.stage("notes.md", "docs\n");
    fx.r.commit("docs: notes");
    let tip = crate::land::head(&fx);
    let base = crate::land::tip(&fx, "feat/audited");
    let (code, out, err) = hook_in(&fx.r, &push_line(&base, &tip), &bin, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 1, "the tool did not run again: {out}{err}");
}

#[test]
fn a_stale_record_is_owed_again_and_a_bare_push_refuses() {
    let (fx, bin, log) = audit_fixture();
    let ran = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    // Age every record by two days.
    for line in audit_records(&fx.r).lines() {
        let object = line.split_whitespace().nth(1).expect("object");
        let body = String::from_utf8_lossy(
            &fx.r
                .git(&["notes", "--ref", "greengate-audit", "show", object])
                .stdout,
        )
        .into_owned();
        let mut fields: Vec<String> = body
            .lines()
            .next()
            .unwrap()
            .split(' ')
            .map(str::to_string)
            .collect();
        let at: i64 = fields[1].parse().unwrap();
        fields[1] = (at - 2 * 24 * 3600).to_string();
        let aged = std::iter::once(fields.join(" "))
            .chain(body.lines().skip(1).map(str::to_string))
            .collect::<Vec<_>>()
            .join("\n");
        fx.r.git(&[
            "notes",
            "--ref",
            "greengate-audit",
            "add",
            "-f",
            "-m",
            &aged,
            object,
        ]);
    }
    let tip = crate::land::head(&fx);
    let (code, out, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    let _ = out;
    assert_ne!(code, 0, "a stale audit is owed: {err}");
    assert!(err.contains("pre-push-audit-go"), "{err}");
    assert_eq!(runs(&log), 1, "and was not run on the connection");
    // Land runs it again, before git connects, and lands.
    let again = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert_eq!(runs(&log), 2, "land ran the owed audit: {}", again.stderr);
}

#[test]
fn a_tree_stamp_for_an_audit_gate_does_not_stand_in_for_a_stale_record() {
    let (fx, bin, log) = audit_fixture();
    let ran = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    // Land stamps no audit gate, so give HEAD's tree the stamp a rehearsal
    // of the old code would have counted: the audit's own token.
    let token = greengate_runtime::gate_identity::token(&[], "pre-push-audit-go")
        .expect("a built-in gate has a token");
    let head = crate::land::head(&fx);
    let tree =
        String::from_utf8_lossy(&fx.r.git(&["rev-parse", &format!("{head}^{{tree}}")]).stdout)
            .trim()
            .to_string();
    let note = format!("greengate-gate-v1 {token}\n");
    for key in [&tree, &head] {
        fx.r.git(&[
            "notes",
            "--ref",
            "greengate-gate",
            "add",
            "-f",
            "-m",
            &note,
            key,
        ]);
    }
    age_audit_records(&fx.r, 2 * 24 * 3600);
    let again = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(again.code, 0, "{}", again.stderr);
    assert_eq!(runs(&log), 2, "land ran the owed audit: {}", again.stderr);
    assert!(
        !audit_records(&fx.r).is_empty(),
        "a fresh record was written"
    );
}

#[test]
fn a_branch_record_does_not_answer_for_a_release_tag() {
    let (fx, bin, log) = audit_fixture();
    let ran = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let tip = crate::land::head(&fx);
    let zeros = "0000000000000000000000000000000000000000";
    let line = format!("refs/tags/v1.0.0 {tip} refs/tags/v1.0.0 {zeros}\n");
    let (code, _out, err) = hook_in(&fx.r, &line, &bin, &[]);
    assert_ne!(code, 0, "{err}");
    assert!(err.contains("pre-push-audit-go"), "{err}");
    assert_eq!(runs(&log), 1);
}

#[test]
fn land_tag_runs_release_audits_on_the_tagged_commit_and_blocks_a_vulnerability() {
    let (fx, bin, log) = audit_fixture();
    fx.r.git(&["tag", "v1.0.0"]);
    // These tests tag a feature branch; the release-line check has its own.
    fx.r.git(&["config", "greengate.releaseBranch", "any"]);
    std::fs::write(fx.r.path(".git/VULN"), "").expect("mark");
    let ran = crate::land::land_with(&fx, &["--tag", "v1.0.0"], Some(&bin));
    assert_eq!(
        ran.code, 1,
        "a v* tag does not ship a vulnerability: {}",
        ran.stderr
    );
    assert_eq!(runs(&log), 1);
    let on_remote = std::process::Command::new("git")
        .args(["rev-parse", "--verify", "-q", "refs/tags/v1.0.0"])
        .current_dir(&fx.bare)
        .output()
        .expect("git");
    assert!(!on_remote.status.success(), "nothing pushed");
}

#[test]
fn land_tag_lands_a_clean_tag_and_refuses_one_already_on_the_remote() {
    let (fx, bin, _log) = audit_fixture();
    // Tag the commit BEFORE head. The tag dry run and the first push, refused for
    // it, run with HEAD past the tag; the landing push and the already-on-the-remote
    // refusal run with HEAD at the tag.
    let tagged = crate::land::head(&fx);
    fx.r.stage("later.md", "after the tag\n");
    fx.r.commit("docs: after");
    fx.r.git(&["tag", "v1.0.0", &tagged]);
    fx.r.git(&["config", "greengate.releaseBranch", "any"]);
    // A dry run reads nothing from the network and pushes nothing: it would
    // land, it did not.
    let dry = crate::land::land_with(&fx, &["--tag", "v1.0.0", "--dry-run", "--json"], Some(&bin));
    assert_eq!(dry.code, 0, "{}{}", dry.stdout, dry.stderr);
    assert_eq!(crate::land::status_of(&dry), "would-land");
    assert!(dry.stdout.contains("\"branch\":\"\""), "{}", dry.stdout);
    assert!(
        dry.stdout.contains("\"ref\":\"refs/tags/v1.0.0\""),
        "{}",
        dry.stdout
    );
    let absent = std::process::Command::new("git")
        .args(["rev-parse", "--verify", "-q", "refs/tags/v1.0.0"])
        .current_dir(&fx.bare)
        .output()
        .expect("git");
    assert!(!absent.status.success(), "a dry run pushes nothing");
    // From a checkout at another commit the audit would read that commit's
    // lockfile, so the push is refused; it lands from a checkout at the tag.
    let refused = crate::land::land_with(&fx, &["--tag", "v1.0.0", "--json"], Some(&bin));
    assert_ne!(refused.code, 0, "{}{}", refused.stdout, refused.stderr);
    assert!(
        refused.stdout.contains("not at the tagged commit")
            || refused.stderr.contains("not at the tagged commit"),
        "{}{}",
        refused.stdout,
        refused.stderr
    );
    fx.r.git(&["checkout", "--quiet", "--detach", &tagged]);
    let ran = crate::land::land_with(&fx, &["--tag", "v1.0.0", "--json"], Some(&bin));
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    let remote = crate::land::plain_git(&fx.bare, &["rev-parse", "refs/tags/v1.0.0"]);
    assert_eq!(remote, tagged);
    // A tag land leaves its receipt, as a branch land does.
    let receipts = crate::land::receipts(&fx);
    assert!(
        receipts
            .iter()
            .any(|r| crate::land::receipt_field(r, "status") == "landed"),
        "a landed tag writes a receipt: {receipts:?}"
    );
    let again = crate::land::land_with(&fx, &["--tag", "v1.0.0"], Some(&bin));
    assert_eq!(again.code, 1, "{}", again.stderr);
    assert!(again.stderr.contains("already exists"), "{}", again.stderr);
    // An empty tag name is a usage error, however it is spelled.
    for args in [&["--tag", ""][..], &["--tag="][..]] {
        let empty = crate::land::land_with(&fx, args, Some(&bin));
        assert_eq!(empty.code, 2, "{args:?}: {}", empty.stderr);
    }
    fx.r.git(&["checkout", "--quiet", "-"]);
    // A branch dry run names its ref too, as a tag dry run does.
    let dry = crate::land::land_with(&fx, &["--dry-run", "--json"], Some(&bin));
    assert!(
        dry.stdout.contains("\"ref\":\"refs/heads/"),
        "{}",
        dry.stdout
    );
}

#[test]
fn a_deletion_only_push_runs_no_audit() {
    let (fx, bin, log) = audit_fixture();
    let zeros = "0000000000000000000000000000000000000000";
    let base = crate::land::head(&fx);
    let line = format!("(delete) {zeros} refs/heads/old/branch {base}\n");
    let (code, out, err) = hook_in(&fx.r, &line, &bin, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        runs(&log),
        0,
        "no audit on a push of deletions only: {out}{err}"
    );
}

#[test]
fn an_audit_that_could_not_check_never_blocks_a_land() {
    let (fx, bin, _log) = audit_fixture();
    std::fs::write(fx.r.path(".git/OFFLINE"), "").expect("mark");
    let ran = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert!(ran.stderr.contains("NOT checked"), "{}", ran.stderr);
}

/// The system directories only: `git` and `sh`, and no audit tool a
/// developer installed (`~/go/bin`, `~/.cargo/bin`).
const SYSTEM_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

#[test]
fn a_missing_audit_tool_never_blocks_a_land() {
    let (fx, _bin, _log) = audit_fixture();
    let found = std::process::Command::new("sh")
        .args(["-c", "command -v govulncheck"])
        .env("PATH", SYSTEM_PATH)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(!found, "the system PATH carries no govulncheck");
    let mut cmd = crate::common::amont_cmd();
    cmd.arg("land")
        .current_dir(&fx.r.dir)
        .stdin(Stdio::null())
        .env("PATH", SYSTEM_PATH);
    Repo::strip_git_env_impl(&mut cmd);
    let out = cmd.output().expect("run amont land");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{err}");
    assert!(err.contains("did NOT run"), "the pre-stage says so: {err}");
    assert!(
        err.contains("NOT checked"),
        "and the push's replay says the tree was not checked: {err}"
    );
}

#[test]
fn a_dirty_lockfile_writes_no_record() {
    let (fx, bin, log) = audit_fixture();
    fx.r.git(&["config", "greengate.pushGates", "inline"]);
    std::fs::write(fx.r.path("go.sum"), "example.com/m v1.0.1 h1:def=\n").expect("dirty");
    let tip = crate::land::head(&fx);
    let (code, out, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), 1, "inline, the audit ran");
    assert!(
        audit_records(&fx.r).is_empty(),
        "but nothing was recorded for a tree it did not read"
    );
}

/// `hook` with `bin` first on PATH.
fn hook_in(
    r: &Repo,
    line: &str,
    bin: &std::path::Path,
    env: &[(&str, &str)],
) -> (i32, String, String) {
    let rest = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(
        std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&rest)),
    )
    .expect("PATH");
    let path = path.to_string_lossy().into_owned();
    let mut all: Vec<(&str, &str)> = vec![("PATH", path.as_str())];
    all.extend_from_slice(env);
    hook(r, line, &all)
}

#[test]
fn neither_land_variable_reaches_a_gate() {
    if missing("node") {
        return;
    }
    let fx = crate::land::fixture("feat/env");
    let seen = fx.r.path(".git/env.log");
    fx.r.stage(
        "gate.js",
        &format!(
            "require('fs').appendFileSync({:?}, (process.env.GREENGATE_LAND||'-') + ' ' + (process.env.GREENGATE_LAND_PRESTAGE||'-') + '\\n')\n",
            seen.to_str().expect("utf8")
        ),
    );
    // `suite` is scoped: it runs in land's pre-stage, under
    // GREENGATE_LAND_PRESTAGE. `probe` is unscoped (`*`): it runs in land's own
    // push, under GREENGATE_LAND. Both write what they saw.
    fx.r.stage(
        "amont.conf",
        &crate::common::maintenance(
            "pre-push    suite  *.txt  block  node gate.js\n\
         pre-push    probe  *      warn   node gate.js\n",
        ),
    );
    fx.r.commit("chore: the gates");
    crate::tree_gates::trust_and_install(&fx.r);
    fx.r.stage("a.txt", "hello\n");
    fx.r.commit("feat: something the suite judges");
    let ran = crate::land::land(&fx, &[]);
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    let log = std::fs::read_to_string(&seen).expect("the gates ran");
    assert!(
        log.lines().count() >= 2,
        "the pre-stage's gate and the push's gate both ran: {log}\n{}",
        ran.stderr
    );
    for line in log.lines() {
        assert_eq!(line, "- -", "a gate child saw a land variable: {log}");
    }
}

/// Rewrite the header fields of every audit record with `edit`.
fn edit_audit_headers(repo: &Repo, edit: impl Fn(&mut Vec<String>)) {
    for line in audit_records(repo).lines() {
        let object = line.split_whitespace().nth(1).expect("object");
        let body = String::from_utf8_lossy(
            &repo
                .git(&["notes", "--ref", "greengate-audit", "show", object])
                .stdout,
        )
        .into_owned();
        let mut fields: Vec<String> = body
            .lines()
            .next()
            .unwrap()
            .split(' ')
            .map(str::to_string)
            .collect();
        edit(&mut fields);
        let edited = std::iter::once(fields.join(" "))
            .chain(body.lines().skip(1).map(str::to_string))
            .collect::<Vec<_>>()
            .join("\n");
        repo.git(&[
            "notes",
            "--ref",
            "greengate-audit",
            "add",
            "-f",
            "-m",
            &edited,
            object,
        ]);
    }
}

/// Age every audit record by `secs`.
fn age_audit_records(repo: &Repo, secs: i64) {
    edit_audit_headers(repo, |fields| {
        let at: i64 = fields[1].parse().unwrap();
        fields[1] = (at - secs).to_string();
    });
}

#[test]
fn a_lockfile_change_owes_the_audit_again() {
    let (fx, bin, log) = audit_fixture();
    let ran = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let base = crate::land::head(&fx);
    fx.r.stage("go.sum", "example.com/m v1.0.1 h1:def=\n");
    fx.r.commit("fix(deps): bump");
    let (code, _out, err) = hook_in(&fx.r, &push_line(&base, &crate::land::head(&fx)), &bin, &[]);
    assert_ne!(code, 0, "a new lockfile has no record: {err}");
    assert!(err.contains("pre-push-audit-go"), "{err}");
    assert_eq!(runs(&log), 1, "and the tool did not run on the connection");
}

#[test]
fn a_could_not_check_record_expires_after_an_hour() {
    let (fx, bin, _log) = audit_fixture();
    std::fs::write(fx.r.path(".git/OFFLINE"), "").expect("mark");
    let ran = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    let tip = crate::land::head(&fx);
    // Fresh: the push replays "NOT checked".
    let (code, _o, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    assert_eq!(code, 0, "{err}");
    // Two hours later it is owed again, though a clean record would still hold.
    age_audit_records(&fx.r, 2 * 3600);
    let (code, _o, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    assert_ne!(code, 0, "{err}");
    assert!(err.contains("pre-push-audit-go"), "{err}");
}

/// An unchecked record written under `writer` (None: a greengate from before
/// the version field), then a push with the network back.
fn push_after_unchecked_record_of(writer: Option<&str>) -> (i32, String, usize, usize) {
    let (fx, bin, log) = audit_fixture();
    fx.r.git(&["config", "greengate.pushGates", "inline"]);
    std::fs::write(fx.r.path(".git/OFFLINE"), "").expect("mark");
    let tip = crate::land::head(&fx);
    let (code, _o, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    assert_eq!(code, 0, "offline never blocks: {err}");
    assert!(
        !audit_records(&fx.r).is_empty(),
        "an unchecked record: {err}"
    );
    edit_audit_headers(&fx.r, |fields| {
        assert_eq!(fields.len(), 6, "format at tool version: {fields:?}");
        match writer {
            Some(v) => fields[5] = v.to_string(),
            None => {
                fields.pop();
            }
        }
    });
    std::fs::remove_file(fx.r.path(".git/OFFLINE")).expect("online");
    let before = runs(&log);
    let (code, out, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    (code, format!("{out}{err}"), before, runs(&log))
}

#[test]
fn an_unchecked_record_from_an_older_greengate_is_not_replayed() {
    for writer in [None, Some("4.11.0")] {
        let (code, out, before, after) = push_after_unchecked_record_of(writer);
        assert_eq!(code, 0, "{writer:?}: {out}");
        assert_eq!(after, before + 1, "{writer:?}: the audit ran again: {out}");
        assert!(
            !out.contains("replaying the audit recorded"),
            "{writer:?}: {out}"
        );
    }
}

/// A result that answered only in part (one directory found something,
/// another timed out) is not recorded: the next push audits again instead
/// of replaying the gap for a day (decisions f118).
#[test]
fn a_partly_answered_audit_is_not_recorded() {
    let (fx, bin, log) = audit_fixture();
    fx.r.git(&["config", "greengate.pushGates", "inline"]);
    fx.r.git(&["config", "greengate.timeout", "2"]);
    let tool = bin.join("govulncheck");
    let slow = fx.r.path(".git/SLOW");
    let body = std::fs::read_to_string(&tool).expect("read").replacen(
        "#!/bin/sh\n",
        &format!(
            "#!/bin/sh\nif [ -e {slow:?} ] && [ \"${{PWD##*/}}\" = sub ]; then sleep 4; fi\n",
            slow = slow.to_str().expect("utf8")
        ),
        1,
    );
    std::fs::write(&tool, &body).expect("write tool");
    common::fixture_exec(&tool, &body);
    fx.r.stage("sub/go.sum", "example.com/m v1.0.0 h1:abc=\n");
    fx.r.stage("sub/go.mod", "module example.com/sub\n");
    fx.r.commit("chore: a second go module");
    std::fs::write(fx.r.path(".git/VULN"), "").expect("mark");
    std::fs::write(&slow, "").expect("mark");
    let tip = crate::land::head(&fx);
    let first = runs(&log);
    let (code, out, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    assert_eq!(code, 0, "a branch push only warns: {out}{err}");
    assert_eq!(
        runs(&log),
        first + 1,
        "the root answered, sub timed out: {err}"
    );
    assert!(
        audit_records(&fx.r).is_empty(),
        "a gap is not recorded: {err}"
    );

    // Every directory answers: recorded, as before.
    std::fs::remove_file(&slow).expect("unmark");
    let before = runs(&log);
    let (code, _o, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(runs(&log), before + 2, "audited again, both modules: {err}");
    assert!(!audit_records(&fx.r).is_empty(), "{err}");
}

#[test]
fn an_unchecked_record_of_this_greengate_is_replayed_within_the_hour() {
    let (code, out, before, after) =
        push_after_unchecked_record_of(Some(env!("CARGO_PKG_VERSION")));
    assert_eq!(code, 0, "{out}");
    assert_eq!(after, before, "replayed, not run: {out}");
    assert!(out.contains("replaying the audit recorded"), "{out}");
}

#[test]
fn a_clean_record_from_an_older_greengate_is_still_replayed() {
    let (fx, bin, log) = audit_fixture();
    let ran = crate::land::land_with(&fx, &[], Some(&bin));
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    // A record from before the version field has none.
    edit_audit_headers(&fx.r, |fields| {
        fields.pop();
    });
    let before = runs(&log);
    let tip = crate::land::head(&fx);
    let (code, out, err) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(runs(&log), before, "the clean record answered: {err}");
}

/// A land fixture opted into audit-js: a pnpm workspace whose fake `pnpm`
/// logs each run, finds two GHSA ids in the whole tree, and answers `--prod`
/// clean, or not at all while `.git/PRODFAIL` exists.
fn js_audit_fixture() -> (crate::land::Fx, std::path::PathBuf, std::path::PathBuf) {
    let fx = crate::land::fixture("feat/js-audited");
    let bin = fx.r.path(".git/fakebin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    let log = fx.r.path(".git/audit.log");
    let marks = fx.r.path(".git");
    let tool = bin.join("pnpm");
    std::fs::write(
        &tool,
        format!(
            "#!/bin/sh\nprintf x >> {log:?}\n\
             case \" $* \" in *' --prod '*)\n\
               if [ -e {m:?}/PRODFAIL ]; then echo 'ERR_PNPM_AUDIT_BAD_RESPONSE' >&2; exit 1; fi\n\
               echo 'No known vulnerabilities found'; exit 0;;\n\
             esac\n\
             echo 'https://github.com/advisories/GHSA-aaaa-bbbb-cccc'\n\
             echo '1 vulnerabilities found'\necho 'Severity: 1 high'\nexit 1\n",
            log = log.to_str().expect("utf8"),
            m = marks.to_str().expect("utf8"),
        ),
    )
    .expect("write tool");
    common::fixture_exec(&tool, &std::fs::read_to_string(&tool).expect("read"));
    fx.r.stage("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
    fx.r.stage("package.json", "{\"devDependencies\": {\"x\": \"1\"}}\n");
    fx.r.commit("chore: a pnpm project");
    crate::tree_gates::trust_and_install(&fx.r);
    fx.r.git(&["config", "greengate.pushGates", "inline"]);
    (fx, bin, log)
}

/// A branch push splits like a tag (f189), and a split that could not
/// answer is a gap: it is not recorded, so the next push audits again, on a
/// branch and on a `v*` tag alike.
#[test]
fn an_unanswered_production_audit_is_not_recorded() {
    let (fx, bin, log) = js_audit_fixture();
    std::fs::write(fx.r.path(".git/PRODFAIL"), "").expect("mark");
    let tip = crate::land::head(&fx);
    let (code, stdout, stderr) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    let err = format!("{stdout}{stderr}");
    assert_eq!(code, 0, "a branch push only warns: {err}");
    assert_eq!(runs(&log), 2, "the whole tree, then --prod: {err}");
    assert!(
        err.contains("could not audit production dependencies in ."),
        "{err}"
    );
    assert!(err.contains("will BLOCK a v* tag push"), "{err}");
    assert!(
        audit_records(&fx.r).is_empty(),
        "a gap is not recorded: {err}"
    );

    let tag = format!(
        "refs/tags/v1.0.0 {tip} refs/tags/v1.0.0 {}\n",
        "0".repeat(40)
    );
    let (code, stdout, stderr) = hook_in(&fx.r, &tag, &bin, &[]);
    let err = format!("{stdout}{stderr}");
    assert_ne!(code, 0, "an unknown is not a pass: {err}");
    assert!(
        err.contains("could not audit production dependencies"),
        "{err}"
    );
    assert!(audit_records(&fx.r).is_empty(), "{err}");

    // The split answers: the dev-only finding is recorded and replayed.
    std::fs::remove_file(fx.r.path(".git/PRODFAIL")).expect("unmark");
    let before = runs(&log);
    let (code, stdout, stderr) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    let err = format!("{stdout}{stderr}");
    assert_eq!(code, 0, "{err}");
    assert_eq!(runs(&log), before + 2, "{err}");
    assert!(err.contains("only in development dependencies"), "{err}");
    assert!(!err.contains("will BLOCK"), "{err}");
    assert!(!audit_records(&fx.r).is_empty(), "{err}");
}

/// The branch record of audit-js is keyed by `package.json` too: moving a
/// dependency between dev and prod changes the split with no lockfile edit.
#[test]
fn a_package_json_change_re_audits_a_branch() {
    let (fx, bin, log) = js_audit_fixture();
    let tip = crate::land::head(&fx);
    let (code, stdout, stderr) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    let err = format!("{stdout}{stderr}");
    assert_eq!(code, 0, "{err}");
    let before = runs(&log);
    let (code, stdout, stderr) = hook_in(&fx.r, &push_line(&tip, &tip), &bin, &[]);
    let err = format!("{stdout}{stderr}");
    assert_eq!(code, 0, "{err}");
    assert_eq!(runs(&log), before, "replayed: {err}");
    assert!(err.contains("replaying the audit recorded"), "{err}");

    fx.r.stage("package.json", "{\"dependencies\": {\"x\": \"1\"}}\n");
    fx.r.commit("fix: x ships");
    let next = crate::land::head(&fx);
    let (code, stdout, stderr) = hook_in(&fx.r, &push_line(&tip, &next), &bin, &[]);
    let err = format!("{stdout}{stderr}");
    assert_eq!(code, 0, "{err}");
    assert!(runs(&log) > before, "audited again: {err}");
}

/// f13: the built-in `cargo-test` paired with a commit-time declaration of its
/// name, over commits that carry no commit-time record: land's pre-stage runs
/// the built-in, stamps the tree, and the push of that same tree passes on
/// the first attempt.
#[test]
fn land_with_an_unrecorded_commit_time_namesake_pushes_on_its_first_attempt() {
    if missing("node") || missing("cargo") {
        return;
    }
    let fx = crate::land::fixture("feat/twin");
    fx.r.stage("gate.js", "require('fs').appendFileSync('gate.log','x')\n");
    fx.r.stage(
        "Cargo.toml",
        "[package]\nname = \"fixture\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    );
    fx.r.stage("src/lib.rs", "pub fn f() {}\n");
    fx.r.stage(
        "amont.conf",
        &crate::common::maintenance("pre-commit  cargo-test  *.rs  block  node gate.js\n"),
    );
    fx.r.commit("chore: the commit-time half");
    crate::tree_gates::trust_and_install(&fx.r);
    // A merge commit at the tip, as in the sightings: the side branch's
    // commit carries no commit-time record either.
    fx.r.git(&["switch", "-q", "-c", "side", "main"]);
    fx.r.stage("src/added.rs", "pub fn g() {}\n");
    fx.r.commit("feat: side");
    fx.r.git(&["switch", "-q", "feat/twin"]);
    fx.r.stage("src/mine.rs", "pub fn h() {}\n");
    fx.r.commit("feat: mine");
    fx.r.git(&[
        "merge",
        "-q",
        "--no-ff",
        "--no-verify",
        "-m",
        "merge side",
        "side",
    ]);
    fx.r.git(&["config", "greengate.testPushedTree", "true"]);
    let ran = crate::land::land(&fx, &["--json"]);
    assert!(ran.stderr.contains("no record of it"), "{}", ran.stderr);
    assert!(ran.stderr.contains("for this tree"), "{}", ran.stderr);
    assert_eq!(ran.code, 0, "{}{}", ran.stdout, ran.stderr);
    for stream in [&ran.stdout, &ran.stderr] {
        assert!(
            !stream.contains("evidence-missing"),
            "{}{}",
            ran.stdout,
            ran.stderr
        );
    }
    assert_eq!(crate::land::tip(&fx, "feat/twin"), crate::land::head(&fx));
}

/// A repo whose push owes the built-in `pre-push-cargo-test` (a `.rs`
/// change), with that gate's tree note holding a pass sealed under greengate
/// 0.0.1, as land's pre-stage under 0.0.1 would leave it (f13). Returns the
/// repo, the base and the tip.
fn stamped_by_another_version() -> (Repo, String, String) {
    let r = Repo::new();
    r.stage("a.txt", "base\n");
    r.commit("chore: base");
    let base = head(&r);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    r.stage("greengate.conf", "set mode maintenance\nset timeout 600\n");
    r.commit("chore: the manifest");
    crate::tree_gates::trust_and_install(&r);
    r.stage(
        "Cargo.toml",
        "[package]\nname = \"fixture\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    );
    r.stage("src/lib.rs", "pub fn f() {}\n");
    r.commit("feat: some rust");
    let tip = head(&r);
    // f13's recipe for a built-in gate's token under another version.
    let mut hash = std::process::Command::new("git")
        .args(["hash-object", "--stdin"])
        .current_dir(&r.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("git hash-object");
    {
        use std::io::Write;
        hash.stdin
            .take()
            .expect("stdin")
            .write_all(b"builtin\0pre-push-cargo-test\x000.0.1")
            .expect("write");
    }
    let out = hash.wait_with_output().expect("wait");
    let token = format!(
        "pre-push-cargo-test@{}",
        &String::from_utf8_lossy(&out.stdout).trim()[..16]
    );
    let tree = String::from_utf8_lossy(&r.git(&["rev-parse", "HEAD^{tree}"]).stdout)
        .trim()
        .to_string();
    let note = format!("greengate-gate-v1 {token}\nrun 1 pre-push-cargo-test pass 5");
    r.git(&[
        "notes",
        "--ref=greengate-gate",
        "add",
        "-f",
        "-m",
        &note,
        &tree,
    ]);
    (r, base, tip)
}

/// f40: land's push of a tree whose pass another greengate version sealed.
/// The refusal is still `evidence-missing` with the same exit, and now names
/// the version land said it is, this hook's, and the land to run under this
/// hook's binary.
#[test]
fn an_evidence_missing_refusal_names_the_version_the_stamp_passed_under() {
    if missing("cargo") {
        return;
    }
    let (r, base, tip) = stamped_by_another_version();
    let land = format!("{tip} {base}");
    let (bare, _, _) = hook(&r, &push_line(&base, &tip), &[("GREENGATE_LAND", &land)]);
    let (code, out, err) = hook(
        &r,
        &push_line(&base, &tip),
        &[
            ("GREENGATE_LAND", &land),
            ("GREENGATE_LAND_VERSION", "0.0.1"),
        ],
    );
    assert_ne!(code, 0, "{out}{err}");
    assert_eq!(code, bare, "the exit code is unchanged: {err}");
    let lines: Vec<&str> = err.lines().collect();
    let at = lines
        .iter()
        .position(|l| *l == "greengate-land: evidence-missing")
        .unwrap_or_else(|| panic!("no sentinel: {err}"));
    let after = lines[at..].join("\n");
    assert!(
        after.contains("these passed under greengate 0.0.1:"),
        "{err}"
    );
    assert!(after.contains("pre-push-cargo-test"), "{err}");
    assert!(
        after.contains(&format!(
            "this hook is greengate {}",
            env!("CARGO_PKG_VERSION")
        )),
        "{err}"
    );
    assert!(
        lines
            .last()
            .is_some_and(|l| l.trim_start().ends_with(" land")),
        "the re-run is not last: {err}"
    );
    for line in &lines[at..lines.len() - 1] {
        assert!(line.chars().count() <= 80, "{line:?}");
        assert!(!line.contains('\u{1b}'), "{line:?}");
    }
}

/// f40: an older land sets no version: the refusal says the stamp is another
/// version's without naming one it never read.
#[test]
fn an_older_lands_refusal_says_the_version_was_not_recorded() {
    if missing("cargo") {
        return;
    }
    let (r, base, tip) = stamped_by_another_version();
    let land = format!("{tip} {base}");
    let (code, out, err) = hook(&r, &push_line(&base, &tip), &[("GREENGATE_LAND", &land)]);
    assert_ne!(code, 0, "{out}{err}");
    assert!(err.contains("greengate-land: evidence-missing"), "{err}");
    assert!(
        err.contains("these passed under a different greengate version (not recorded):"),
        "{err}"
    );
    assert!(!err.contains("greengate 0.0.1"), "{err}");
}

/// f40: `GREENGATE_LAND_VERSION` is read once and removed, whatever
/// `GREENGATE_LAND` holds: a gate the hook runs never sees it.
#[test]
fn a_gate_the_hook_runs_does_not_see_lands_version() {
    let r = Repo::new();
    let log = r.path(".git/env.log");
    r.stage(
        "gate.sh",
        &format!(
            "printf '%s' \"${{GREENGATE_LAND_VERSION-unset}}\" > '{}'\n",
            log.to_str().expect("utf8")
        ),
    );
    r.commit("chore: base");
    let base = head(&r);
    r.git(&["update-ref", "refs/remotes/origin/main", &base]);
    r.stage(
        "greengate.conf",
        &crate::common::maintenance("pre-push    suite  *.txt  block  sh gate.sh\n"),
    );
    r.commit("chore: the gate");
    crate::tree_gates::trust_and_install(&r);
    r.stage("a.txt", "hello\n");
    r.commit("feat: something to push");
    r.git(&["config", "greengate.pushGates", "inline"]);
    let (code, out, err) = hook(
        &r,
        &push_line(&base, &head(&r)),
        &[("GREENGATE_LAND_VERSION", "0.0.1")],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        std::fs::read_to_string(&log).expect("the gate ran"),
        "unset"
    );
}
