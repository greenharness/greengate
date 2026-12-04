//! What became of each gate a landing owed (f34): land reads it back from the
//! records the rehearsal left, after the rehearsal child exits.
//!
//! The rehearsal snapshot is a `git worktree` of the same repository, so the
//! run notes and done-notes it writes are visible here. Per owed gate, in
//! order: the last of this invocation's run records, else this invocation's
//! covered record or a stamp (passed), else a done-note completion that
//! still answers under the gate's severity, else `unknown`. Read for a
//! report only: nothing here decides whether a gate may be skipped.

use crate::check::Severity;
use crate::gate_stamp::{Completion, DoneAnswer, Run, RunOutcome};

/// An owed gate that did not pass, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unpassed {
    pub(crate) gate: String,
    pub(crate) outcome: UnpassedOutcome,
}

impl Unpassed {
    pub(crate) fn new(gate: impl Into<String>, outcome: UnpassedOutcome) -> Self {
        Unpassed {
            gate: gate.into(),
            outcome,
        }
    }
}

/// Why an owed gate did not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnpassedOutcome {
    Deferred,
    Warned,
    Failed,
    Unavailable,
    Unknown,
}

impl UnpassedOutcome {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            UnpassedOutcome::Deferred => "deferred",
            UnpassedOutcome::Warned => "warned",
            UnpassedOutcome::Failed => "failed",
            UnpassedOutcome::Unavailable => "unavailable",
            UnpassedOutcome::Unknown => "unknown",
        }
    }
}

/// Where a record leaves a gate: it passed, or it did not and here is why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Passed,
    Unpassed(UnpassedOutcome),
}

fn run_verdict(outcome: RunOutcome) -> Standing {
    match outcome {
        RunOutcome::Passed | RunOutcome::Fixed | RunOutcome::Inert => Standing::Passed,
        RunOutcome::Failed => Standing::Unpassed(UnpassedOutcome::Failed),
        RunOutcome::Warned => Standing::Unpassed(UnpassedOutcome::Warned),
        RunOutcome::Deferred => Standing::Unpassed(UnpassedOutcome::Deferred),
        RunOutcome::Unavailable => Standing::Unpassed(UnpassedOutcome::Unavailable),
        RunOutcome::Cold
        | RunOutcome::Busy
        | RunOutcome::Skew
        | RunOutcome::Withheld
        | RunOutcome::Cancelled
        | RunOutcome::Slow => Standing::Unpassed(UnpassedOutcome::Unknown),
    }
}

fn done_verdict(done: DoneAnswer) -> Standing {
    match done {
        DoneAnswer::One(Completion::PassedUnderWarn) => Standing::Passed,
        DoneAnswer::One(Completion::Warned) => Standing::Unpassed(UnpassedOutcome::Warned),
        DoneAnswer::One(Completion::FailedUnderWarn) => Standing::Unpassed(UnpassedOutcome::Failed),
        DoneAnswer::One(Completion::Unavailable) => {
            Standing::Unpassed(UnpassedOutcome::Unavailable)
        }
        DoneAnswer::One(Completion::Deferred) => Standing::Unpassed(UnpassedOutcome::Deferred),
        DoneAnswer::Conflict | DoneAnswer::None => Standing::Unpassed(UnpassedOutcome::Unknown),
    }
}

/// What the records say about one owed gate.
#[derive(Debug, Clone, PartialEq, Eq)]
struct GateEvidence {
    /// This invocation's run records for the gate (at or after its start).
    runs: Vec<RunOutcome>,
    /// This invocation skipped the gate as already passed, or a stamp (or
    /// cluster proof) on the pushed commit names it.
    stamped: bool,
    /// The done-note completions that still answer for it.
    done: DoneAnswer,
}

/// Why the gate did not pass, or `None` when it passed. This invocation's
/// runs win, and of them the last: a gate retried within the window ends
/// where its last run left it. `runs` is oldest first, the order the note
/// keeps (records are appended, and the trim drops the oldest).
fn resolve_one(evidence: &GateEvidence) -> Option<UnpassedOutcome> {
    let verdict = if let Some(last) = evidence.runs.last() {
        run_verdict(*last)
    } else if evidence.stamped {
        Standing::Passed
    } else {
        done_verdict(evidence.done)
    };
    match verdict {
        Standing::Passed => None,
        Standing::Unpassed(why) => Some(why),
    }
}

/// `gate`'s run outcomes among `runs` recorded at or after `since`: this
/// invocation's, not an earlier rehearsal's of the same tree.
///
/// `at` and `since` are whole seconds, so a record from an earlier run of the
/// same tree in the very second the pre-stage started counts for this land.
/// Accepted (f37): a finer key would change the on-disk record format to
/// close a window of under a second. The `covered` stamp check in `gather`
/// compares the same way, so a covered record in the start second also
/// counts as a pass for this land.
fn window(runs: &[Run], gate: &str, since: u64) -> Vec<RunOutcome> {
    runs.iter()
        .filter(|r| r.at >= since && r.gate == gate)
        .map(|r| r.outcome)
        .collect()
}

/// The owed gates of the push of `sha` that did not pass, sorted by name,
/// read from the records left at or after `since` (seconds since the epoch).
/// A tree git cannot name makes every owed gate `Unknown`.
pub(crate) fn gather(
    sha: &str,
    owed: &[String],
    since: u64,
    settings: &crate::config::Settings,
    manifest: &crate::manifest::Manifest,
) -> Vec<Unpassed> {
    let Some(tree) = crate::git::stdout(&["rev-parse", &format!("{sha}^{{tree}}")]) else {
        let mut all: Vec<Unpassed> = owed
            .iter()
            .map(|g| Unpassed::new(g.as_str(), UnpassedOutcome::Unknown))
            .collect();
        all.sort_by(|a, b| a.gate.cmp(&b.gate));
        return all;
    };
    let runs: Vec<Run> = crate::gate_stamp::runs_on(&tree);
    let covered = crate::gate_stamp::covered_on(&tree);
    let tips = [sha.to_string()];
    let stamps = crate::gate_stamp::stamps_for(&tips);
    let severities = crate::dispatch::push_gate_severities(settings, manifest);
    let mut unpassed: Vec<Unpassed> = owed
        .iter()
        .filter_map(|gate| {
            let token = crate::gate_identity::token(&manifest.externals, gate);
            let stamped = covered.iter().any(|c| c.at >= since && c.gate == *gate)
                || token
                    .as_ref()
                    .is_some_and(|t| stamps.get(sha).is_some_and(|s| s.contains(t)))
                || manifest
                    .externals
                    .iter()
                    .find(|e| e.id == *gate)
                    .is_some_and(|e| crate::cluster::vouched_on_every(settings, e, &tips));
            // A gate the selection does not know is read as `block`: the
            // direction in which a warn-only record does not answer.
            let severity = severities.get(gate).copied().unwrap_or(Severity::Block);
            let done = token.as_ref().map_or(DoneAnswer::None, |t| {
                crate::gate_stamp::done_answer(&tree, t, severity)
            });
            let evidence = GateEvidence {
                runs: window(&runs, gate, since),
                stamped,
                done,
            };
            resolve_one(&evidence).map(|why| Unpassed::new(gate.as_str(), why))
        })
        .collect();
    unpassed.sort_by(|a, b| a.gate.cmp(&b.gate));
    unpassed
}

/// Test seam (f36): remove the gate notes on `sha` and its tree, and the
/// fingerprint-keyed inputs ref, as an older
/// greengate that rewrote them or a lost ref would. Destructive, and it can
/// only move a gate toward `unknown`. `Err` names the git failure.
#[cfg(feature = "test-hooks")]
pub(crate) fn lose_evidence(sha: &str) -> Result<(), String> {
    use crate::gate_stamp::{CLUSTER_REF, DONE_REF, NOTES_REF};
    let tree = crate::git::stdout(&["rev-parse", &format!("{sha}^{{tree}}")])
        .ok_or_else(|| format!("cannot name the tree of {sha}"))?;
    for notes_ref in [NOTES_REF, DONE_REF, CLUSTER_REF] {
        for obj in [sha, tree.as_str()] {
            let ref_arg = format!("--ref={notes_ref}");
            if !crate::git::succeeds(&["notes", &ref_arg, "remove", "--ignore-missing", obj]) {
                return Err(format!("git notes remove failed on {notes_ref} {obj}"));
            }
        }
    }
    // Declared-input stamps are keyed by fingerprint, not by tree: a note on
    // the tree alone would leave them vouching for it.
    if !crate::git::succeeds(&["update-ref", "-d", crate::gate_stamp::INPUTS_FULL_REF]) {
        return Err("git update-ref -d failed on the inputs ref".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(runs: &[RunOutcome], stamped: bool, done: DoneAnswer) -> GateEvidence {
        GateEvidence {
            runs: runs.to_vec(),
            stamped,
            done,
        }
    }

    fn one(outcome: RunOutcome) -> Option<UnpassedOutcome> {
        resolve_one(&ev(&[outcome], false, DoneAnswer::None))
    }

    #[test]
    fn names_are_stable() {
        assert_eq!(UnpassedOutcome::Deferred.as_str(), "deferred");
        assert_eq!(UnpassedOutcome::Warned.as_str(), "warned");
        assert_eq!(UnpassedOutcome::Failed.as_str(), "failed");
        assert_eq!(UnpassedOutcome::Unavailable.as_str(), "unavailable");
        assert_eq!(UnpassedOutcome::Unknown.as_str(), "unknown");
    }

    #[test]
    fn each_run_outcome_maps() {
        assert_eq!(one(RunOutcome::Passed), None);
        assert_eq!(one(RunOutcome::Fixed), None);
        assert_eq!(one(RunOutcome::Inert), None);
        assert_eq!(one(RunOutcome::Failed), Some(UnpassedOutcome::Failed));
        assert_eq!(one(RunOutcome::Warned), Some(UnpassedOutcome::Warned));
        assert_eq!(one(RunOutcome::Deferred), Some(UnpassedOutcome::Deferred));
        assert_eq!(
            one(RunOutcome::Unavailable),
            Some(UnpassedOutcome::Unavailable)
        );
        for outcome in [
            RunOutcome::Cold,
            RunOutcome::Busy,
            RunOutcome::Skew,
            RunOutcome::Withheld,
            RunOutcome::Cancelled,
            RunOutcome::Slow,
        ] {
            assert_eq!(one(outcome), Some(UnpassedOutcome::Unknown), "{outcome:?}");
        }
    }

    #[test]
    fn the_last_run_in_the_window_decides() {
        let retried = ev(
            &[RunOutcome::Failed, RunOutcome::Passed],
            false,
            DoneAnswer::None,
        );
        assert_eq!(resolve_one(&retried), None);
        let busy_then_passed = ev(
            &[RunOutcome::Busy, RunOutcome::Passed],
            false,
            DoneAnswer::None,
        );
        assert_eq!(resolve_one(&busy_then_passed), None);
        let regressed = ev(
            &[RunOutcome::Passed, RunOutcome::Failed],
            false,
            DoneAnswer::None,
        );
        assert_eq!(resolve_one(&regressed), Some(UnpassedOutcome::Failed));
        let same = ev(
            &[RunOutcome::Failed, RunOutcome::Failed],
            false,
            DoneAnswer::None,
        );
        assert_eq!(resolve_one(&same), Some(UnpassedOutcome::Failed));
    }

    #[test]
    fn this_invocations_run_wins_over_a_stamp_and_a_done_note() {
        let e = ev(
            &[RunOutcome::Deferred],
            true,
            DoneAnswer::One(Completion::PassedUnderWarn),
        );
        assert_eq!(resolve_one(&e), Some(UnpassedOutcome::Deferred));
        let e = ev(
            &[RunOutcome::Passed],
            false,
            DoneAnswer::One(Completion::Warned),
        );
        assert_eq!(resolve_one(&e), None);
    }

    #[test]
    fn a_stamp_without_a_run_is_a_pass() {
        assert_eq!(
            resolve_one(&ev(&[], true, DoneAnswer::One(Completion::Warned))),
            None
        );
    }

    #[test]
    fn each_done_completion_maps_when_nothing_ran() {
        let done = |c| resolve_one(&ev(&[], false, DoneAnswer::One(c)));
        assert_eq!(done(Completion::PassedUnderWarn), None);
        assert_eq!(done(Completion::Warned), Some(UnpassedOutcome::Warned));
        assert_eq!(
            done(Completion::FailedUnderWarn),
            Some(UnpassedOutcome::Failed)
        );
        assert_eq!(
            done(Completion::Unavailable),
            Some(UnpassedOutcome::Unavailable)
        );
        assert_eq!(done(Completion::Deferred), Some(UnpassedOutcome::Deferred));
    }

    #[test]
    fn no_record_or_a_conflict_is_unknown_never_passed() {
        assert_eq!(
            resolve_one(&ev(&[], false, DoneAnswer::None)),
            Some(UnpassedOutcome::Unknown)
        );
        assert_eq!(
            resolve_one(&ev(&[], false, DoneAnswer::Conflict)),
            Some(UnpassedOutcome::Unknown)
        );
    }

    #[test]
    fn run_records_are_filtered_by_gate_and_since() {
        // Only this gate's records at or after the start count.
        let runs = [
            Run {
                at: 5,
                gate: "g".into(),
                outcome: RunOutcome::Failed,
                ms: 1,
            },
            Run {
                at: 10,
                gate: "g".into(),
                outcome: RunOutcome::Passed,
                ms: 1,
            },
            Run {
                at: 10,
                gate: "other".into(),
                outcome: RunOutcome::Failed,
                ms: 1,
            },
        ];
        assert_eq!(window(&runs, "g", 10), vec![RunOutcome::Passed]);
        assert_eq!(
            window(&runs, "g", 0),
            vec![RunOutcome::Failed, RunOutcome::Passed]
        );
        assert!(window(&runs, "g", 11).is_empty());
    }

    #[test]
    fn a_record_in_the_start_second_counts_for_this_land() {
        // Pins the accepted collision: `at == since` is inside the window,
        // whichever run wrote it; one second earlier is outside.
        let run_at = |at, outcome| Run {
            at,
            gate: "g".into(),
            outcome,
            ms: 1,
        };
        let runs = [
            run_at(9, RunOutcome::Failed),
            run_at(10, RunOutcome::Passed),
        ];
        assert_eq!(window(&runs, "g", 10), vec![RunOutcome::Passed]);
        assert!(window(&runs, "g", 11).is_empty());
    }
}
