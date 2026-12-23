//! The land journey: `amont land` from a branch with work on it to a branch
//! the remote is proven to hold.
//!
//! `land` pushes the current branch to its one push URL, then reads the
//! remote back and says whether the ref is where it pushed it. It neither
//! runs nor skips the gates: those are whatever `pre-push` the push runs. So
//! this journey uses the fixture of `land.rs` (a clone on `feat`, one commit
//! ahead of a pushed `main`, a bare `origin` inside its `.git`) without
//! installing amont, and where it needs a gate it writes the `pre-push` hook
//! by hand. A hook is a shell script, so those steps are unix-only, as they
//! were in `land.rs`.
//!
//! The journey, in order:
//! 1. a usage error is exit 2, with a status on stdout under `--json`;
//! 2. `--dry-run`: the refusals (a dirty tree, two push URLs, `main`) and,
//!    with none left, what a land would push and where, touching nothing;
//! 3. the same refusals for real, each writing a refused receipt, and a
//!    gate's refusal reaching the person with nothing moved;
//! 4. the land: proven, tracked, upstream set, one receipt, stdout the JSON
//!    document alone;
//! 5. a rewrite is refused until `--force`, which leases on what it read;
//! 6. the remote: unreachable is exit 3, and the push URL is the one proven;
//! 7. upstreams: a branch tracking `main` lands under its own name, a renamed
//!    one under its upstream's name, a long name fits the verdict line.
//!
//! The faults this journey does not meet (another writer, a remote that lies
//! after the push, the retry) stay in `land.rs`, each on its own fixture.

use crate::common;
#[cfg(unix)]
use crate::land::hook;
use crate::land::{
    field, fixture, head, land, land_with, plain_git, receipt_field, receipts, status_of, tip, Fx,
    Ran,
};
use std::path::PathBuf;
use std::process::Command;

fn remote_ref_exists(fx: &Fx, name: &str) -> bool {
    !plain_git(&fx.r.dir, &["for-each-ref", name]).is_empty()
}

fn on_bare(fx: &Fx, branch: &str) -> bool {
    plain_git(&fx.bare, &["branch", "--list", branch]).contains(branch)
}

fn bare_url(fx: &Fx) -> &str {
    fx.bare.to_str().expect("utf8")
}

/// The receipts `before` did not have, after checking there is exactly one
/// more of them: one receipt per land.
fn one_new_receipt(fx: &Fx, before: &[String], step: &str) -> String {
    let after = receipts(fx);
    assert_eq!(
        after.len(),
        before.len() + 1,
        "step `{step}`: one land, one receipt: {after:?}"
    );
    let new: Vec<&String> = after.iter().filter(|r| !before.contains(r)).collect();
    assert_eq!(new.len(), 1, "step `{step}`: {after:?}");
    new[0].clone()
}

/// One repository walks the whole journey.
///
/// Slower than a second: it is a flow, about thirty runs of `amont land` on
/// one repository, standing in for the eighteen fixtures its steps used to
/// build one by one.
#[test]
fn the_land_journey() {
    let fx = fixture("feat");

    // ---- 1. usage ---------------------------------------------------------

    let bogus = land(&fx, &["--bogus"]);
    step_eq!("usage", bogus.code, 2);
    let json = land(&fx, &["--bogus", "--json"]);
    step_eq!("usage", json.code, 2);
    step_eq!("usage", status_of(&json), "usage");
    let extra = land(&fx, &["origin", "--json"]);
    step_eq!("usage", extra.code, 2);
    step_eq!("usage", status_of(&extra), "usage");

    // ---- 2. the dry run ---------------------------------------------------

    // Refused on a dirty tree, two push URLs and `main`, and nothing written.
    fx.r.write("b.txt", "edited\n");
    let dirty = land(&fx, &["--dry-run", "--json"]);
    step_eq!("dry dirty", dirty.code, 1, "{}", dirty.stderr);
    step_eq!("dry dirty", status_of(&dirty), "refused");
    step!(
        "dry dirty",
        dirty.stderr.contains("git stash"),
        "{}",
        dirty.stderr
    );
    fx.r.git(&["checkout", "-q", "--", "b.txt"]);

    fx.r.git(&["config", "--add", "remote.origin.pushurl", bare_url(&fx)]);
    fx.r.git(&[
        "config",
        "--add",
        "remote.origin.pushurl",
        "/nowhere/else.git",
    ]);
    let two = land(&fx, &["--dry-run", "--json"]);
    step_eq!("dry two urls", two.code, 1, "{}", two.stderr);
    step_eq!("dry two urls", status_of(&two), "refused");
    step!(
        "dry two urls",
        two.stderr.contains("push destinations"),
        "{}",
        two.stderr
    );
    fx.r.git(&["config", "--unset-all", "remote.origin.pushurl"]);

    fx.r.git(&["switch", "-q", "main"]);
    let main_before = tip(&fx, "main");
    let on_main = land(&fx, &["--dry-run", "--json"]);
    step_eq!("dry main", on_main.code, 1, "{}", on_main.stderr);
    step_eq!("dry main", status_of(&on_main), "refused");
    step!(
        "dry main",
        on_main.stderr.contains("git switch -c"),
        "{}",
        on_main.stderr
    );
    let last = on_main.stderr.lines().last().expect("a verdict line");
    step!("dry main", last.starts_with("refused"), "{last}");
    step_eq!("dry main", tip(&fx, "main"), main_before);
    step!("dry main", !on_bare(&fx, "feat"));
    step!(
        "dry main",
        !remote_ref_exists(&fx, "refs/remotes/origin/feat")
    );
    step!(
        "dry main",
        receipts(&fx).is_empty(),
        "a dry run writes no receipt"
    );
    fx.r.git(&["switch", "-q", "feat"]);

    // Nothing to refuse: what a land would do, on a branch with no upstream.
    let ran = land(&fx, &["--dry-run", "--json"]);
    step_eq!("dry run", ran.code, 0, "{}", ran.stderr);
    step_eq!("dry run", status_of(&ran), "would-land");
    step_eq!("dry run", field(&ran, "dst"), "refs/heads/feat");
    step_eq!("dry run", field(&ran, "pushed"), head(&fx));
    step_eq!("dry run", field(&ran, "branch"), "feat");
    step_eq!("dry run", field(&ran, "remote"), "origin");
    step_eq!("dry run", field(&ran, "push_url"), bare_url(&fx));
    step!(
        "dry run",
        ran.stdout.contains("\"retried\":false"),
        "{}",
        ran.stdout
    );
    step!(
        "dry run",
        ran.stdout.contains("\"lease\":false"),
        "{}",
        ran.stdout
    );
    step!(
        "dry run",
        field(&ran, "receipt_dir").ends_with("greengate/land")
            || field(&ran, "receipt_dir").ends_with("greengate\\land"),
        "{}",
        ran.stdout
    );
    let last = ran.stderr.lines().last().expect("a verdict line");
    step!("dry run", last.starts_with("would-land"), "{last}");
    step!(
        "dry run",
        !on_bare(&fx, "feat"),
        "a dry run must not create the branch"
    );
    step!(
        "dry run",
        !remote_ref_exists(&fx, "refs/remotes/origin/feat")
    );
    step!(
        "dry run",
        receipts(&fx).is_empty(),
        "a dry run writes no receipt"
    );

    let forced = land(&fx, &["--dry-run", "--force", "--json"]);
    step_eq!("dry force", forced.code, 0, "{}", forced.stderr);
    step_eq!("dry force", status_of(&forced), "would-land");
    step!(
        "dry force",
        forced.stdout.contains("\"lease\":true"),
        "{}",
        forced.stdout
    );

    // ---- 3. the refusals, for real ----------------------------------------

    fx.r.write("b.txt", "edited\n");
    let dirty = land(&fx, &["--json"]);
    step_eq!("dirty", dirty.code, 1);
    step_eq!("dirty", status_of(&dirty), "refused");
    step!(
        "dirty",
        dirty.stderr.contains("git stash"),
        "{}",
        dirty.stderr
    );
    let all = receipts(&fx);
    step_eq!("dirty", all.len(), 1, "{all:?}");
    step_eq!("dirty", receipt_field(&all[0], "status"), "refused");
    step_eq!("dirty", receipt_field(&all[0], "branch"), "feat");
    fx.r.git(&["checkout", "-q", "--", "b.txt"]);

    fx.r.git(&["switch", "-q", "main"]);
    let on_main = land(&fx, &["--json"]);
    step_eq!("main", on_main.code, 1);
    step!(
        "main",
        on_main.stderr.contains("git switch -c"),
        "{}",
        on_main.stderr
    );
    fx.r.git(&["switch", "-q", "feat"]);

    fx.r.git(&["config", "--add", "remote.origin.pushurl", bare_url(&fx)]);
    fx.r.git(&[
        "config",
        "--add",
        "remote.origin.pushurl",
        "/nowhere/else.git",
    ]);
    let two = land(&fx, &["--json"]);
    step_eq!("two urls", two.code, 1, "{}", two.stderr);
    step_eq!("two urls", status_of(&two), "refused");
    step!(
        "two urls",
        two.stderr.contains("push destinations"),
        "{}",
        two.stderr
    );
    fx.r.git(&["config", "--unset-all", "remote.origin.pushurl"]);

    // The gate says no: its words reach the person, and nothing moves.
    #[cfg(unix)]
    {
        hook(&fx, "echo 'gate says no' >&2; exit 1");
        let ran = land(&fx, &["--json"]);
        step_eq!("gate refuses", ran.code, 1);
        step_eq!("gate refuses", status_of(&ran), "refused");
        step!(
            "gate refuses",
            ran.stderr.contains("gate says no"),
            "{}",
            ran.stderr
        );
        step!(
            "gate refuses",
            !on_bare(&fx, "feat"),
            "a refused push must not create the branch"
        );
        let tracking =
            fx.r.git(&["rev-parse", "--verify", "-q", "refs/remotes/origin/feat"]);
        step!(
            "gate refuses",
            !tracking.status.success(),
            "tracking ref must stay absent"
        );
        // From here the gate passes, and says so.
        hook(&fx, "echo 'hook says hello'");
    }

    // ---- 4. the land ------------------------------------------------------

    let before = receipts(&fx);
    let ran = land(&fx, &["--json"]);
    step_eq!("land", ran.code, 0, "{}", ran.stderr);
    step_eq!("land", status_of(&ran), "landed");
    step_eq!("land", tip(&fx, "feat"), head(&fx));
    step_eq!("land", field(&ran, "remote_after"), head(&fx));
    step_eq!("land", field(&ran, "pushed"), head(&fx));
    step_eq!("land", field(&ran, "remote_before"), "");
    // A URL push moves no tracking ref; land does, and sets the upstream.
    step_eq!(
        "land",
        plain_git(&fx.r.dir, &["rev-parse", "refs/remotes/origin/feat"]),
        head(&fx)
    );
    step_eq!(
        "land",
        plain_git(&fx.r.dir, &["rev-parse", "--abbrev-ref", "feat@{u}"]),
        "origin/feat"
    );
    #[cfg(unix)]
    {
        step!(
            "land",
            ran.stdout.trim().starts_with('{') && ran.stdout.trim().ends_with('}'),
            "{}",
            ran.stdout
        );
        step_eq!(
            "land",
            ran.stdout.trim().lines().count(),
            1,
            "{}",
            ran.stdout
        );
        step!(
            "land",
            ran.stderr.contains("hook says hello"),
            "hook output is never suppressed:\n{}",
            ran.stderr
        );
        let last = ran.stderr.lines().last().expect("a verdict line");
        step!("land", last.starts_with("landed"), "{last}");
    }
    let r = one_new_receipt(&fx, &before, "land");
    step_eq!("land", receipt_field(&r, "status"), "landed");
    step_eq!("land", receipt_field(&r, "pushed"), tip(&fx, "feat"));
    step_eq!("land", receipt_field(&r, "branch"), "feat");
    step_eq!("land", receipt_field(&r, "dst"), "refs/heads/feat");
    step!("land", r.contains("\"retried\":false"), "{r}");
    step!(
        "land",
        r.contains("\"started\":") && r.contains("\"ended\":"),
        "{r}"
    );
    // The dry run's receipt_dir is where that receipt lives.
    let dry = land(&fx, &["--dry-run", "--json"]);
    let dir = PathBuf::from(field(&dry, "receipt_dir"));
    let names: Vec<_> = std::fs::read_dir(&dir).expect("dir").flatten().collect();
    step_eq!("land", names.len(), receipts(&fx).len());
    step!(
        "land",
        names
            .iter()
            .any(|e| std::fs::read_to_string(e.path()).is_ok_and(|c| c == r)),
        "the landed receipt is not in {}",
        dir.display()
    );

    // ---- 5. a rewrite -----------------------------------------------------

    fx.r.git(&[
        "commit",
        "-q",
        "--no-verify",
        "--amend",
        "-m",
        "work, reworded",
    ]);
    let refused = land(&fx, &["--json"]);
    step_eq!("rewrite", refused.code, 1, "{}", refused.stderr);
    step_eq!("rewrite", status_of(&refused), "refused");
    step!(
        "rewrite",
        tip(&fx, "feat") != head(&fx),
        "a plain land replaced the ref"
    );

    let forced = land(&fx, &["--force", "--json"]);
    step_eq!("force", forced.code, 0, "{}", forced.stderr);
    step_eq!("force", tip(&fx, "feat"), head(&fx));

    // ---- 6. the remote ----------------------------------------------------

    fx.r.git(&["remote", "set-url", "origin", "http://127.0.0.1:1/x.git"]);
    let started = std::time::Instant::now();
    let ran = land(&fx, &["--json"]);
    step_eq!("unreachable", ran.code, 3, "{}", ran.stderr);
    step_eq!("unreachable", status_of(&ran), "unreachable");
    step!(
        "unreachable",
        started.elapsed() < std::time::Duration::from_secs(20),
        "the probe outlived its budget: {:?}",
        started.elapsed()
    );

    // The fetch URL still points nowhere; only `pushurl` is real.
    fx.r.git(&["config", "remote.origin.pushurl", bare_url(&fx)]);
    fx.r.stage("c.txt", "more\n");
    fx.r.commit("more");
    let ran = land(&fx, &["--json"]);
    step_eq!("push url", ran.code, 0, "{}", ran.stderr);
    step_eq!("push url", field(&ran, "push_url"), bare_url(&fx));
    step_eq!("push url", tip(&fx, "feat"), head(&fx));
    fx.r.git(&["config", "--unset-all", "remote.origin.pushurl"]);
    fx.r.git(&["remote", "set-url", "origin", bare_url(&fx)]);

    // ---- 7. upstreams -----------------------------------------------------

    // `git worktree add -b <b> origin/main` leaves the branch tracking `main`:
    // its base, not its target. It lands under its own name, `main` is left
    // alone, and the upstream moves to the branch, like `git push -u`.
    fx.r.git(&["config", "branch.feat.remote", "origin"]);
    fx.r.git(&["config", "branch.feat.merge", "refs/heads/main"]);
    fx.r.stage("d.txt", "based on main\n");
    fx.r.commit("based on main");
    let main_before = tip(&fx, "main");
    let dry = land(&fx, &["--dry-run", "--json"]);
    step_eq!("tracks main", dry.code, 0, "{}", dry.stderr);
    step_eq!("tracks main", status_of(&dry), "would-land");
    step_eq!("tracks main", field(&dry, "dst"), "refs/heads/feat");
    let ran = land(&fx, &["--json"]);
    step_eq!("tracks main", ran.code, 0, "{}", ran.stderr);
    step_eq!("tracks main", tip(&fx, "feat"), head(&fx));
    step_eq!(
        "tracks main",
        tip(&fx, "main"),
        main_before,
        "main is never written"
    );
    step_eq!(
        "tracks main",
        plain_git(&fx.r.dir, &["rev-parse", "--abbrev-ref", "feat@{u}"]),
        "origin/feat"
    );

    // A renamed upstream decides the remote name: pushed, leased and tracked
    // under it, and the local name never reaches the remote.
    fx.r.git(&["switch", "-q", "-c", "topic"]);
    fx.r.stage("e.txt", "topic\n");
    fx.r.commit("topic");
    fx.r.git(&["config", "branch.topic.remote", "origin"]);
    fx.r.git(&["config", "branch.topic.merge", "refs/heads/feature-x"]);
    let before = receipts(&fx);
    let dry = land(&fx, &["--dry-run", "--json"]);
    step_eq!("renamed", dry.code, 0, "{}", dry.stderr);
    step_eq!("renamed", status_of(&dry), "would-land");
    step_eq!("renamed", field(&dry, "dst"), "refs/heads/feature-x");
    step!(
        "renamed",
        !remote_ref_exists(&fx, "refs/remotes/origin/feature-x")
    );
    step_eq!(
        "renamed",
        receipts(&fx),
        before,
        "a dry run writes no receipt"
    );
    let ran = land(&fx, &["--json"]);
    step_eq!("renamed", ran.code, 0, "{}", ran.stderr);
    step_eq!("renamed", tip(&fx, "feature-x"), head(&fx));
    step!(
        "renamed",
        !on_bare(&fx, "topic"),
        "the local name must not be created on the remote"
    );
    step_eq!(
        "renamed",
        plain_git(&fx.r.dir, &["rev-parse", "refs/remotes/origin/feature-x"]),
        head(&fx)
    );
    // A forced rewrite leases on the REMOTE name.
    fx.r.git(&["commit", "-q", "--no-verify", "--amend", "-m", "reworded"]);
    let forced = land(&fx, &["--force", "--json"]);
    step_eq!("renamed force", forced.code, 0, "{}", forced.stderr);
    step_eq!("renamed force", tip(&fx, "feature-x"), head(&fx));

    // A name longer than the line: the verdict still fits eighty columns.
    let long = format!("feature/{}", "x".repeat(112));
    fx.r.git(&["switch", "-q", "-c", &long]);
    let ran = land(&fx, &[]);
    step_eq!("long name", ran.code, 0, "{}", ran.stderr);
    let last = ran.stderr.lines().last().expect("a verdict line");
    step!("long name", last.chars().count() <= 80, "{last}");
    step!("long name", last.starts_with("landed"), "{last}");
}

// A branch behind its base that the land refuses (ADR-0031).

const MAP: &str = "1\n2\n3\n4\n5\n6\n7\n";

/// The base moves line 1 of `map.md`: a path the branch changed, so the land
/// refuses (ADR-0031), though the merge is clean and line 1 lies outside the
/// context of the branch's hunk at line 5.
const FAR: (&str, &str) = ("map.md", "X\n2\n3\n4\n5\n6\n7\n");

/// `feat` changes line 5 of a seven-line `map.md` that `main` has pushed.
fn map_fixture() -> Fx {
    let fx = fixture("feat");
    fx.r.git(&["switch", "-q", "main"]);
    fx.r.stage("map.md", MAP);
    fx.r.commit("map");
    plain_git(&fx.r.dir, &["push", "-q", "origin", "main"]);
    fx.r.git(&["switch", "-q", "feat"]);
    plain_git(&fx.r.dir, &["rebase", "-q", "main"]);
    fx.r.stage("map.md", "1\n2\n3\n4\nB\n6\n7\n");
    fx.r.commit("edit line 5");
    fx
}

/// A commit on the remote's `main` from another clone: the local
/// remote-tracking ref stays where it was until something fetches.
fn advance_main(fx: &Fx, files: &[(&str, &str)]) {
    let other = fx.r.path(".git/other-writer");
    plain_git(
        &fx.r.dir,
        &["clone", "-q", bare_url(fx), other.to_str().expect("utf8")],
    );
    plain_git(&other, &["config", "user.email", "o@example.com"]);
    plain_git(&other, &["config", "user.name", "o"]);
    for (path, body) in files {
        let at = other.join(path);
        std::fs::create_dir_all(at.parent().expect("parent")).expect("mkdir");
        std::fs::write(at, body).expect("write");
        plain_git(&other, &["add", path]);
    }
    plain_git(&other, &["commit", "-q", "-m", "main moves"]);
    plain_git(&other, &["push", "-q", "origin", "main"]);
}

fn tracking_main(fx: &Fx) -> String {
    plain_git(&fx.r.dir, &["rev-parse", "refs/remotes/origin/main"])
}

/// The tail of the headline `land` prints when it judged the head it refuses.
const REBASE_FIRST: &str = "; rebase first";

/// A refusal of a commit the base check judged: the shared facts, and the
/// headline.
fn assert_behind_refusal(ran: &Ran, fx: &Fx) {
    assert_behind_common(ran, fx);
    let tail = format!("behind origin/main{REBASE_FIRST}");
    assert!(
        ran.stderr
            .lines()
            .any(|l| l.starts_with("greengate: land: the branch is ") && l.ends_with(&tail)),
        "{}",
        ran.stderr
    );
}

/// What every `behind-base` refusal carries, judged commit or not.
fn assert_behind_common(ran: &Ran, fx: &Fx) {
    assert_eq!(ran.code, 1, "{}", ran.stderr);
    assert_eq!(status_of(ran), "refused");
    assert_eq!(field(ran, "reason"), "behind-base");
    assert_eq!(field(ran, "base"), "origin/main");
    assert_eq!(field(ran, "branch"), "feat");
    assert_eq!(field(ran, "remote"), "origin");
    assert_eq!(field(ran, "pushed"), head(fx));
    assert_eq!(field(ran, "dst"), "refs/heads/feat");
    assert!(
        ran.stderr
            .lines()
            .any(|l| l.starts_with("greengate: land: ")),
        "{}",
        ran.stderr
    );
}

#[test]
fn a_conflicting_base_refuses_before_the_gates_and_the_dry_run_agrees() {
    let fx = map_fixture();
    advance_main(&fx, &[("map.md", "1\n2\n3\n4\nM\n6\n7\n")]);

    // The tracking ref is stale: the dry run does not fetch, and says so.
    let stale = tracking_main(&fx);
    let dry = land(&fx, &["--dry-run", "--json"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert_eq!(status_of(&dry), "would-land");
    assert_eq!(tracking_main(&fx), stale, "a dry run fetched");

    // The real land fetches, and refuses before pushing anything.
    let before = receipts(&fx);
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(
        ran.stdout.contains("\"conflicts\":[\"map.md\"]"),
        "{}",
        ran.stdout
    );
    assert_eq!(field(&ran, "carry"), "unknown");
    assert!(ran.stdout.contains("\"behind\":1"), "{}", ran.stdout);
    assert!(
        ran.stdout
            .contains("\"next\":[\"git rebase origin/main\",\"greengate land --force\"]"),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stderr.contains("conflicts (1): map.md"),
        "{}",
        ran.stderr
    );
    assert!(
        ran.stderr.contains("(advisory, until f428)"),
        "{}",
        ran.stderr
    );
    assert!(!on_bare(&fx, "feat"), "a refused land pushed");
    assert_eq!(field(&ran, "prestage"), "", "a gate ran");
    assert_ne!(tracking_main(&fx), stale, "the real land did not fetch");
    assert_eq!(receipts(&fx).len(), before.len() + 1);
    let journal = std::fs::read_to_string(fx.r.path(".git/greengate/land-journal.jsonl"))
        .expect("the journal");
    assert_eq!(journal.lines().count(), 1, "{journal}");
    for key in [
        "ts",
        "branch",
        "base",
        "behind",
        "carry",
        "conflicts",
        "reason",
    ] {
        assert!(journal.contains(&format!("\"{key}\":")), "{key}: {journal}");
    }

    // Now the ref is fresh: the dry run refuses, with the same conflicts, and
    // moves nothing.
    let fresh = tracking_main(&fx);
    let dry = land(&fx, &["--dry-run", "--json"]);
    assert_behind_refusal(&dry, &fx);
    assert!(
        dry.stdout.contains("\"conflicts\":[\"map.md\"]"),
        "{}",
        dry.stdout
    );
    assert_eq!(tracking_main(&fx), fresh);
    assert_eq!(
        plain_git(&fx.r.dir, &["for-each-ref", "refs/remotes/origin/feat"]),
        ""
    );
    let journal_after = std::fs::read_to_string(fx.r.path(".git/greengate/land-journal.jsonl"))
        .expect("the journal");
    assert_eq!(journal_after, journal, "a dry run wrote the journal");

    // A detached land refuses at launch: no worker, no receipt (`--detach`
    // needs a unix host).
    #[cfg(unix)]
    {
        let before = receipts(&fx);
        let detached = land(&fx, &["--detach", "--json"]);
        assert_behind_refusal(&detached, &fx);
        assert!(
            detached
                .stdout
                .contains("\"greengate land --detach --force\""),
            "{}",
            detached.stdout
        );
        assert_eq!(receipts(&fx), before, "a worker was started");
    }
}

#[test]
fn context_moved_next_to_the_branch_reads_carry_no() {
    let fx = map_fixture();
    advance_main(&fx, &[("map.md", "1\n2\nC\n4\n5\n6\n7\n")]);
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(ran.stdout.contains("\"conflicts\":[]"), "{}", ran.stdout);
    assert_eq!(field(&ran, "carry"), "no");
    assert!(
        ran.stdout.contains("\"carry_files\":[\"map.md\"]"),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stderr.contains("changed on both sides (1): map.md"),
        "{}",
        ran.stderr
    );
}

#[test]
fn a_far_change_in_a_shared_file_refuses_and_reads_carry_yes() {
    let fx = map_fixture();
    advance_main(&fx, &[FAR]);
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(ran.stdout.contains("\"conflicts\":[]"), "{}", ran.stdout);
    assert!(
        ran.stdout.contains("\"overlap\":[\"map.md\"]"),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stderr.contains("changed on both sides (1): map.md"),
        "{}",
        ran.stderr
    );
    assert_eq!(field(&ran, "carry"), "yes");

    // `--force` is refused the same way, and its dry run answers for it.
    let forced = land(&fx, &["--force", "--json"]);
    assert_behind_refusal(&forced, &fx);
    let rehearsed = land(&fx, &["--dry-run", "--force", "--json"]);
    assert_behind_refusal(&rehearsed, &fx);
    assert!(
        rehearsed.stdout.contains("\"lease\":true"),
        "{}",
        rehearsed.stdout
    );
}

#[test]
fn a_moved_rule_file_reads_carry_no_and_names_it() {
    for (path, named) in [("AGENTS.md", "AGENTS.md"), (".adr/packs/x", ".adr/packs/x")] {
        let fx = map_fixture();
        advance_main(&fx, &[(path, "rules\n"), FAR]);
        let ran = land(&fx, &["--json"]);
        assert_behind_refusal(&ran, &fx);
        assert_eq!(field(&ran, "carry"), "no", "{path}");
        assert!(
            ran.stdout
                .contains(&format!("\"carry_files\":[\"{named}\"]")),
            "{path}: {}",
            ran.stdout
        );
    }
}

#[test]
fn a_branch_that_is_up_to_date_lands_and_says_behind_zero() {
    let fx = map_fixture();
    let ran = land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert!(ran.stdout.contains("\"behind\":0"), "{}", ran.stdout);
    assert_eq!(tip(&fx, "feat"), head(&fx));
}

#[test]
fn a_fetch_that_fails_skips_the_check_and_the_land_goes_on() {
    let fx = map_fixture();
    advance_main(&fx, &[("map.md", "1\n2\n3\n4\nM\n6\n7\n")]);
    fx.r.git(&["remote", "set-url", "origin", "/nowhere/missing.git"]);
    fx.r.git(&["config", "remote.origin.pushurl", bare_url(&fx)]);
    let ran = land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert!(
        ran.stderr.contains("base not refreshed:") && ran.stderr.contains("base check skipped"),
        "{}",
        ran.stderr
    );
    assert!(ran.stdout.contains("\"behind\":null"), "{}", ran.stdout);
    assert_eq!(field(&ran, "carry"), "unknown");
    assert_eq!(field(&ran, "base_check"), "skipped");
    assert!(!field(&ran, "base_check_reason").is_empty());
    assert_eq!(tip(&fx, "feat"), head(&fx));
}

#[test]
#[cfg(unix)]
fn a_refusal_read_through_a_closed_pipe_is_quiet() {
    let fx = map_fixture();
    advance_main(&fx, &[FAR]);
    let mut cmd = crate::common::amont_cmd();
    cmd.args(["land", "--json"])
        .current_dir(&fx.r.dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    common::Repo::strip_git_env_impl(&mut cmd);
    let mut child = cmd.spawn().expect("spawn");
    // The read end is closed before land writes its JSON, so the write meets
    // a closed pipe for certain.
    drop(child.stdout.take());
    let out = child.wait_with_output().expect("wait");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(!stderr.contains("Broken pipe"), "{stderr}");
    assert!(
        stderr.contains("commit behind origin/main"),
        "the refusal is on stderr: {stderr}"
    );
    // SIGPIPE's default ends it, as `head` expects; otherwise the refusal's 1.
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert!(
            out.status.signal() == Some(13) || out.status.code() == Some(1),
            "{:?}: {stderr}",
            out.status
        );
    }

    // With the pipe open, stdout is exactly one JSON document.
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    let doc = ran.stdout.trim();
    assert!(doc.starts_with('{') && doc.ends_with('}'), "{doc}");
    assert_eq!(doc.lines().count(), 1, "{doc}");
}

#[test]
#[cfg(unix)]
fn a_carry_that_outlasts_its_timeout_reads_unknown_and_still_refuses() {
    let fx = map_fixture();
    advance_main(&fx, &[FAR]);
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .expect("sh")
            .stdout,
    )
    .expect("utf8");
    let shim = fx.r.path(".git/slow-patch-id");
    std::fs::create_dir_all(&shim).expect("mkdir");
    crate::common::fixture_exec(
        &shim.join("git"),
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = patch-id ]; then sleep 60; fi\ndone\nexec {} \"$@\"\n",
            real.trim()
        ),
    );
    let started = std::time::Instant::now();
    let ran = land_with(&fx, &["--json"], Some(&shim));
    assert_behind_refusal(&ran, &fx);
    assert_eq!(field(&ran, "carry"), "unknown");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(30),
        "{:?}",
        started.elapsed()
    );
}

// A behind head the land accepts (ADR-0031): a clean trial merge, and no path
// changed on both sides since the fork point.

fn journal_lines(fx: &Fx) -> Vec<String> {
    std::fs::read_to_string(fx.r.path(".git/greengate/land-journal.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn accepted_lines(fx: &Fx) -> Vec<String> {
    journal_lines(fx)
        .into_iter()
        .filter(|l| l.contains("\"reason\":\"behind-base-accepted\""))
        .collect()
}

fn is_tree_sha(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

#[test]
fn an_unrelated_change_on_the_base_lands() {
    let fx = map_fixture();
    advance_main(&fx, &[("elsewhere.txt", "far away\n")]);

    // The dry run reads the refs it has: once fetched, it says it would land
    // and writes nothing.
    plain_git(&fx.r.dir, &["fetch", "-q", "origin"]);
    let dry = land(&fx, &["--dry-run", "--json"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert_eq!(status_of(&dry), "would-land");
    assert!(dry.stderr.contains("; would land"), "{}", dry.stderr);
    assert!(journal_lines(&fx).is_empty(), "a dry run wrote the journal");

    let ran = land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert_eq!(status_of(&ran), "landed");
    assert_eq!(tip(&fx, "feat"), head(&fx));
    assert!(ran.stdout.contains("\"behind\":1"), "{}", ran.stdout);
    assert!(ran.stdout.contains("\"overlap\":[]"), "{}", ran.stdout);
    let tree = field(&ran, "trial_merge");
    assert!(is_tree_sha(&tree), "{tree}: {}", ran.stdout);
    let base_sha = field(&ran, "base_sha");
    assert_eq!(base_sha, tracking_main(&fx));
    assert_eq!(
        plain_git(
            &fx.r.dir,
            &["merge-tree", "--write-tree", &head(&fx), &base_sha]
        ),
        tree,
        "the recorded tree is the merge of what was pushed and the base judged"
    );
    let shown: Vec<&str> = ran
        .stderr
        .lines()
        .filter(|l| l.contains("behind origin/main") || l.contains("trial merge clean"))
        .collect();
    assert_eq!(shown.len(), 2, "{}", ran.stderr);
    assert!(shown.iter().all(|l| l.chars().count() < 80), "{shown:?}");
    assert!(shown[1].ends_with("no path overlaps; landing"), "{shown:?}");

    let accepted = accepted_lines(&fx);
    assert_eq!(accepted.len(), 1, "{:?}", journal_lines(&fx));
    for key in ["trial_merge", "base_sha", "pushed"] {
        assert!(
            accepted[0].contains(&format!("\"{key}\":")),
            "{key}: {}",
            accepted[0]
        );
    }
    assert!(accepted[0].contains(&head(&fx)), "{}", accepted[0]);
}

#[test]
#[cfg(unix)]
fn a_detached_land_of_an_unrelated_base_change_lands() {
    let fx = map_fixture();
    advance_main(&fx, &[("elsewhere.txt", "far away\n")]);
    let launched = land(&fx, &["--detach", "--json"]);
    assert_eq!(launched.code, 0, "{}", launched.stderr);
    assert!(
        launched.stderr.contains("no path overlaps; landing"),
        "the launcher says it: {}",
        launched.stderr
    );
    let receipt = field(&launched, "receipt");
    let waited = land(&fx, &["--wait", &receipt]);
    assert_eq!(waited.code, 0, "{}{}", waited.stdout, waited.stderr);
    assert_eq!(tip(&fx, "feat"), head(&fx));
    assert_eq!(accepted_lines(&fx).len(), 1, "{:?}", journal_lines(&fx));
}

#[test]
fn a_rename_on_the_branch_overlaps_an_edit_of_the_old_path() {
    let fx = fixture("feat");
    fx.r.git(&["switch", "-q", "main"]);
    fx.r.stage("map.md", MAP);
    fx.r.commit("map");
    plain_git(&fx.r.dir, &["push", "-q", "origin", "main"]);
    fx.r.git(&["switch", "-q", "feat"]);
    plain_git(&fx.r.dir, &["rebase", "-q", "main"]);
    fx.r.git(&["mv", "map.md", "atlas.md"]);
    fx.r.commit("rename");
    advance_main(&fx, &[FAR]);
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(ran.stdout.contains("\"conflicts\":[]"), "{}", ran.stdout);
    assert!(
        ran.stdout.contains("\"overlap\":[\"map.md\"]"),
        "{}",
        ran.stdout
    );
    assert!(!on_bare(&fx, "feat"));
}

#[test]
fn a_plan_file_changed_on_both_sides_refuses() {
    let fx = fixture("feat");
    let plan = "docs/plans/p.md";
    fx.r.git(&["switch", "-q", "main"]);
    std::fs::create_dir_all(fx.r.path("docs/plans")).expect("mkdir");
    fx.r.stage(plan, MAP);
    fx.r.commit("plan");
    plain_git(&fx.r.dir, &["push", "-q", "origin", "main"]);
    fx.r.git(&["switch", "-q", "feat"]);
    plain_git(&fx.r.dir, &["rebase", "-q", "main"]);
    fx.r.stage(plan, "1\n2\n3\n4\nB\n6\n7\n");
    fx.r.commit("plan line 5");
    advance_main(&fx, &[(plan, "X\n2\n3\n4\n5\n6\n7\n")]);
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(ran.stdout.contains("\"conflicts\":[]"), "{}", ran.stdout);
    assert!(
        ran.stderr
            .contains("changed on both sides (1): docs/plans/p.md"),
        "{}",
        ran.stderr
    );
    assert!(
        !ran.stdout.contains("\"carry_files\":[\"docs/plans"),
        "{}",
        ran.stdout
    );
}

#[test]
fn an_overlap_outside_a_relative_diff_still_refuses() {
    let fx = map_fixture();
    std::fs::create_dir_all(fx.r.path("sub")).expect("mkdir");
    fx.r.stage("sub/s.txt", "s\n");
    fx.r.commit("sub");
    fx.r.git(&["config", "diff.relative", "true"]);
    advance_main(&fx, &[FAR]);
    let mut cmd = crate::common::amont_cmd();
    cmd.args(["land", "--json"])
        .current_dir(fx.r.path("sub"))
        .stdin(std::process::Stdio::null());
    common::Repo::strip_git_env_impl(&mut cmd);
    let out = cmd.output().expect("land");
    let ran = Ran {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    };
    assert_behind_refusal(&ran, &fx);
    assert!(
        ran.stdout.contains("\"overlap\":[\"map.md\"]"),
        "{}",
        ran.stdout
    );
}

#[test]
fn a_gitlink_bumped_on_both_sides_refuses_despite_ignore_submodules() {
    let fx = map_fixture();
    let first = head(&fx);
    fx.r.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{first},mod"),
    ]);
    fx.r.commit("gitlink");
    plain_git(&fx.r.dir, &["push", "-q", "origin", "feat:main"]);
    // Both sides point the gitlink at the same new commit: a clean merge.
    let second = plain_git(&fx.r.dir, &["rev-parse", &format!("{first}~1")]);
    fx.r.git(&[
        "update-index",
        "--cacheinfo",
        &format!("160000,{second},mod"),
    ]);
    fx.r.commit("bump");
    let other = fx.r.path(".git/other-writer");
    plain_git(
        &fx.r.dir,
        &["clone", "-q", bare_url(&fx), other.to_str().expect("utf8")],
    );
    plain_git(&other, &["config", "user.email", "o@example.com"]);
    plain_git(&other, &["config", "user.name", "o"]);
    plain_git(
        &other,
        &[
            "update-index",
            "--cacheinfo",
            &format!("160000,{second},mod"),
        ],
    );
    plain_git(&other, &["commit", "-q", "-m", "bump too"]);
    plain_git(&other, &["push", "-q", "origin", "main"]);
    fx.r.git(&["config", "diff.ignoreSubmodules", "all"]);
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(
        ran.stdout.contains("\"overlap\":[\"mod\"]"),
        "{}",
        ran.stdout
    );
}

/// The pre-push hook, once: commits `edit` (path, body) and asks to push again.
#[cfg(unix)]
fn hook_commits_once(fx: &Fx, path: &str, body: &str) {
    let mark = fx.r.path(".git/hook-ran");
    hook(
        fx,
        &format!(
            "if [ ! -e '{mark}' ]; then\n  touch '{mark}'\n  printf '{body}' > '{path}'\n  git add '{path}'\n  git commit -q --no-verify -m hooked\n  echo 'Rebased onto origin/main. This push refs predate the rebase - push again.'\n  exit 1\nfi",
            mark = mark.display(),
            body = body.replace('\n', "\\n"),
        ),
    );
}

#[test]
#[cfg(unix)]
fn a_hook_retry_onto_an_overlap_refuses() {
    let fx = map_fixture();
    advance_main(&fx, &[("elsewhere.txt", "far away\n")]);
    // The hook adds the base's own file, byte for byte: a clean merge, and a
    // path on both sides.
    hook_commits_once(&fx, "elsewhere.txt", "far away\n");
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(ran.stderr.contains("retrying once"), "{}", ran.stderr);
    assert!(ran.stdout.contains("\"conflicts\":[]"), "{}", ran.stdout);
    assert!(
        ran.stdout.contains("\"overlap\":[\"elsewhere.txt\"]"),
        "{}",
        ran.stdout
    );
    assert!(!on_bare(&fx, "feat"), "the hook's commit was pushed");
    assert!(accepted_lines(&fx).is_empty(), "{:?}", journal_lines(&fx));
    assert_eq!(journal_lines(&fx).len(), 1, "{:?}", journal_lines(&fx));
}

#[test]
#[cfg(unix)]
fn a_hook_retry_whose_recheck_cannot_fetch_refuses() {
    let fx = map_fixture();
    advance_main(&fx, &[("elsewhere.txt", "far away\n")]);
    hook_commits_once(&fx, "mine.txt", "mine\n");
    // The hook also points the fetch at nowhere; the push keeps its URL.
    fx.r.git(&["config", "remote.origin.pushurl", bare_url(&fx)]);
    let mark = fx.r.path(".git/hook-ran");
    let hook_path = fx.r.path(".git/hooks/pre-push");
    let body = std::fs::read_to_string(&hook_path).expect("hook");
    let body = body.replacen(
        &format!("  touch '{}'\n", mark.display()),
        &format!(
            "  touch '{}'\n  git config remote.origin.url /nowhere/missing.git\n",
            mark.display()
        ),
        1,
    );
    common::fixture_exec(&hook_path, &body);
    let ran = land(&fx, &["--json"]);
    assert_behind_common(&ran, &fx);
    assert!(
        ran.stderr.contains("the new commit was not checked"),
        "{}",
        ran.stderr
    );
    assert!(ran.stderr.contains("nothing was pushed"), "{}", ran.stderr);
    assert!(!ran.stderr.contains(REBASE_FIRST), "{}", ran.stderr);
    assert!(!on_bare(&fx, "feat"), "the hook's commit was pushed");
    // Nothing judged the new commit: no fact of the old one is kept.
    assert!(ran.stdout.contains("\"overlap\":null"), "{}", ran.stdout);
    assert_eq!(field(&ran, "carry"), "unknown");
    assert!(accepted_lines(&fx).is_empty(), "{:?}", journal_lines(&fx));
}

#[test]
#[cfg(unix)]
fn a_head_that_moves_after_the_check_is_refused() {
    let fx = map_fixture();
    advance_main(&fx, &[("elsewhere.txt", "far away\n")]);
    // A `git` that, on the first remote-tip read (after the base check),
    // commits an overlapping edit: HEAD is no longer the sha judged.
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .expect("sh")
            .stdout,
    )
    .expect("utf8");
    let real = real.trim();
    let shim = fx.r.path(".git/move-shim");
    std::fs::create_dir_all(&shim).expect("mkdir");
    common::fixture_exec(
        &shim.join("git"),
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = ls-remote ] && [ ! -e '{dir}/moved' ]; then\n    touch '{dir}/moved'\n    printf 'mine\\n' > elsewhere.txt\n    {real} add elsewhere.txt\n    {real} commit -q --no-verify -m moved\n  fi\ndone\nexec {real} \"$@\"\n",
            dir = shim.display(),
        ),
    );
    let ran = land_with(&fx, &["--json"], Some(&shim));
    assert_behind_common(&ran, &fx);
    assert!(
        ran.stderr.contains("HEAD moved since the base check"),
        "{}",
        ran.stderr
    );
    assert!(!ran.stderr.contains(REBASE_FIRST), "{}", ran.stderr);
    assert!(!on_bare(&fx, "feat"));
    // Nothing judged the new commit: no fact of the old one is kept.
    assert!(ran.stdout.contains("\"overlap\":null"), "{}", ran.stdout);
    assert_eq!(field(&ran, "carry"), "unknown");
    assert!(accepted_lines(&fx).is_empty(), "{:?}", journal_lines(&fx));
}

#[test]
#[cfg(unix)]
fn a_hook_retry_with_no_overlap_is_judged_again_and_lands() {
    let fx = map_fixture();
    advance_main(&fx, &[("elsewhere.txt", "far away\n")]);
    hook_commits_once(&fx, "mine.txt", "mine\n");
    let ran = land(&fx, &["--json"]);
    assert_eq!(ran.code, 0, "{}", ran.stderr);
    assert!(ran.stderr.contains("retrying once"), "{}", ran.stderr);
    assert_eq!(tip(&fx, "feat"), head(&fx));
    let tree = field(&ran, "trial_merge");
    let base_sha = field(&ran, "base_sha");
    assert_eq!(
        plain_git(
            &fx.r.dir,
            &["merge-tree", "--write-tree", &head(&fx), &base_sha]
        ),
        tree,
        "the facts are the hook commit's"
    );
    let accepted = accepted_lines(&fx);
    assert_eq!(accepted.len(), 1, "{:?}", journal_lines(&fx));
    assert!(
        accepted[0].contains(&format!("\"pushed\":\"{}\"", head(&fx))),
        "{}",
        accepted[0]
    );
}

#[test]
fn a_directory_the_base_renamed_refuses_whatever_the_merge_config() {
    let fx = fixture("feat");
    fx.r.git(&["switch", "-q", "main"]);
    std::fs::create_dir_all(fx.r.path("old")).expect("mkdir");
    fx.r.stage("old/a.txt", "a\n");
    fx.r.commit("old dir");
    plain_git(&fx.r.dir, &["push", "-q", "origin", "main"]);
    fx.r.git(&["switch", "-q", "feat"]);
    plain_git(&fx.r.dir, &["rebase", "-q", "main"]);
    fx.r.stage("old/x.txt", "x\n");
    fx.r.commit("a file under old/");
    let other = fx.r.path(".git/other-writer");
    plain_git(
        &fx.r.dir,
        &["clone", "-q", bare_url(&fx), other.to_str().expect("utf8")],
    );
    plain_git(&other, &["config", "user.email", "o@example.com"]);
    plain_git(&other, &["config", "user.name", "o"]);
    plain_git(&other, &["mv", "old", "new"]);
    plain_git(&other, &["commit", "-q", "-m", "rename the directory"]);
    plain_git(&other, &["push", "-q", "origin", "main"]);
    // With this config a plain merge-tree moves old/x.txt to new/x.txt and
    // calls it clean; no path of the branch is a path the base changed.
    fx.r.git(&["config", "merge.directoryRenames", "true"]);
    let ran = land(&fx, &["--json"]);
    assert_behind_refusal(&ran, &fx);
    assert!(
        ran.stdout.contains("\"conflicts\":[\"new/x.txt\"]"),
        "{}",
        ran.stdout
    );
    assert!(!on_bare(&fx, "feat"));
}
