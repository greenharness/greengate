//! What became of each gate a landing owed (f34): land reads it back from the
//! records the rehearsal left, after the rehearsal child exits.
//!
//! The rehearsal snapshot is a `git worktree` of the same repository, so the
//! run notes and done-notes it writes are visible here. Per owed gate, in
//! order: this invocation's run records, else this invocation's covered
//! record or a stamp (passed), else a done-note completion that still
//! answers under the gate's severity, else `unknown`. Read for a report only: nothing here decides whether a gate
//! may be skipped.

use crate::check::Severity;
use crate::gate_stamp::{Completion, DoneAnswer, Run, RunOutcome};

/// Why an owed gate did not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnpassedOutcome {
    Deferred,
    Warned,
    Failed,
    CouldNotRun,
    Unknown,
}

impl UnpassedOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            UnpassedOutcome::Deferred => "deferred",
            UnpassedOutcome::Warned => "warned",
            UnpassedOutcome::Failed => "failed",
            UnpassedOutcome::CouldNotRun => "unavailable",
            UnpassedOutcome::Unknown => "unknown",
        }
    }
}

/// A record's verdict: it passed, or it did not and here is why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Passed,
    Unpassed(UnpassedOutcome),
}

fn run_verdict(outcome: RunOutcome) -> Verdict {
    match outcome {
        RunOutcome::Passed | RunOutcome::Fixed | RunOutcome::Inert => Verdict::Passed,
        RunOutcome::Failed => Verdict::Unpassed(UnpassedOutcome::Failed),
        RunOutcome::Warned => Verdict::Unpassed(UnpassedOutcome::Warned),
        RunOutcome::Deferred => Verdict::Unpassed(UnpassedOutcome::Deferred),
        RunOutcome::Unavailable => Verdict::Unpassed(UnpassedOutcome::CouldNotRun),
        RunOutcome::Cold
        | RunOutcome::Busy
        | RunOutcome::Skew
        | RunOutcome::Withheld
        | RunOutcome::Cancelled
        | RunOutcome::Slow => Verdict::Unpassed(UnpassedOutcome::Unknown),
    }
}

fn done_verdict(done: DoneAnswer) -> Verdict {
    match done {
        DoneAnswer::One(Completion::PassedUnderWarn) => Verdict::Passed,
        DoneAnswer::One(Completion::Warned) => Verdict::Unpassed(UnpassedOutcome::Warned),
        DoneAnswer::One(Completion::FailedUnderWarn) => Verdict::Unpassed(UnpassedOutcome::Failed),
        DoneAnswer::One(Completion::Unavailable) => Verdict::Unpassed(UnpassedOutcome::CouldNotRun),
        DoneAnswer::One(Completion::Deferred) => Verdict::Unpassed(UnpassedOutcome::Deferred),
        DoneAnswer::Conflict | DoneAnswer::None => Verdict::Unpassed(UnpassedOutcome::Unknown),
    }
}

/// What the records say about one owed gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateEvidence {
    /// This invocation's run records for the gate (at or after its start).
    pub runs: Vec<RunOutcome>,
    /// This invocation skipped the gate as already passed, or a stamp (or
    /// cluster proof) on the pushed commit names it.
    pub stamped: bool,
    /// The done-note completions that still answer for it.
    pub done: DoneAnswer,
}

/// Why the gate did not pass, or `None` when it passed. This invocation's
/// runs win; records that disagree are `Unknown`, never a pick.
pub fn resolve_one(evidence: &GateEvidence) -> Option<UnpassedOutcome> {
    let verdict = if let Some((first, rest)) = evidence.runs.split_first() {
        let first = run_verdict(*first);
        if rest.iter().all(|o| run_verdict(*o) == first) {
            first
        } else {
            Verdict::Unpassed(UnpassedOutcome::Unknown)
        }
    } else if evidence.stamped {
        Verdict::Passed
    } else {
        done_verdict(evidence.done)
    };
    match verdict {
        Verdict::Passed => None,
        Verdict::Unpassed(why) => Some(why),
    }
}

/// `gate`'s run outcomes among `runs` recorded at or after `since`: this
/// invocation's, not an earlier rehearsal's of the same tree.
fn window(runs: &[Run], gate: &str, since: u64) -> Vec<RunOutcome> {
    runs.iter()
        .filter(|r| r.at >= since && r.gate == gate)
        .map(|r| r.outcome)
        .collect()
}

/// The owed gates of the push of `sha` that did not pass, sorted by name,
/// read from the records left at or after `since` (seconds since the epoch).
/// A tree git cannot name makes every owed gate `Unknown`.
pub fn gather(
    sha: &str,
    owed: &[String],
    since: u64,
    settings: &crate::config::Settings,
    manifest: &crate::manifest::Manifest,
) -> Vec<(String, UnpassedOutcome)> {
    let Some(tree) = crate::git::stdout(&["rev-parse", &format!("{sha}^{{tree}}")]) else {
        let mut all: Vec<(String, UnpassedOutcome)> = owed
            .iter()
            .map(|g| (g.clone(), UnpassedOutcome::Unknown))
            .collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        return all;
    };
    let runs: Vec<Run> = crate::gate_stamp::runs_on(&tree);
    let covered = crate::gate_stamp::covered_on(&tree);
    let tips = [sha.to_string()];
    let stamps = crate::gate_stamp::stamps_for(&tips);
    let severities = crate::dispatch::push_gate_severities(settings, manifest);
    let mut unpassed: Vec<(String, UnpassedOutcome)> = owed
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
            resolve_one(&evidence).map(|why| (gate.clone(), why))
        })
        .collect();
    unpassed.sort_by(|a, b| a.0.cmp(&b.0));
    unpassed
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
        assert_eq!(UnpassedOutcome::CouldNotRun.as_str(), "unavailable");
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
            Some(UnpassedOutcome::CouldNotRun)
        );
        for tree in [
            RunOutcome::Cold,
            RunOutcome::Busy,
            RunOutcome::Skew,
            RunOutcome::Withheld,
            RunOutcome::Cancelled,
            RunOutcome::Slow,
        ] {
            assert_eq!(one(tree), Some(UnpassedOutcome::Unknown), "{tree:?}");
        }
    }

    #[test]
    fn disagreeing_runs_are_unknown_and_agreeing_ones_keep_their_outcome() {
        let mixed = ev(
            &[RunOutcome::Passed, RunOutcome::Failed],
            false,
            DoneAnswer::None,
        );
        assert_eq!(resolve_one(&mixed), Some(UnpassedOutcome::Unknown));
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
            Some(UnpassedOutcome::CouldNotRun)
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
}
