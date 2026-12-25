//! Pure decisions for the `ship` verb: no I/O, no clock, no environment.
//!
//! The caller reads statuses from the forge and the changed paths from git,
//! and hands them here as plain values. Everything below is a calculation.

use std::collections::BTreeMap;

/// A `--wait` cap above this is a usage error: 570 s plus 30 s is the Bash
/// tool's 600 s maximum. Here, not in the unix-only `ship_run`, because
/// `land --max-wait` parses it on every platform.
pub(crate) const MAX_WAIT_SECONDS: u64 = 570;

/// What one check, or the whole merge state, comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Pending,
    Red,
    /// Cannot be told apart from a pass or a failure; blocks.
    Blocked,
}

/// One status report for a context, as the forge returned it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub context: String,
    pub outcome: Outcome,
    /// Seconds since the epoch; only the ordering matters.
    pub at: u64,
}

/// A context with the single outcome its reports settle on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    pub context: String,
    pub outcome: Outcome,
}

fn is_terminal(outcome: Outcome) -> bool {
    match outcome {
        Outcome::Pass | Outcome::Red => true,
        Outcome::Pending | Outcome::Blocked => false,
    }
}

/// Settle two reports at the same timestamp.
fn tie(kept: Outcome, incoming: Outcome) -> Outcome {
    match (is_terminal(kept), is_terminal(incoming)) {
        (true, false) => kept,
        (false, true) => incoming,
        _ if kept == incoming => kept,
        _ => Outcome::Blocked,
    }
}

/// One outcome per context: the newest report wins. A terminal status beats
/// a non-terminal one only on a timestamp tie, and two different statuses at
/// the same instant, where neither is terminal-only, are ambiguous and block.
/// Contexts come back in name order.
pub fn dedupe(reports: &[Report]) -> Vec<Settled> {
    let mut latest: BTreeMap<&str, (u64, Outcome)> = BTreeMap::new();
    for report in reports {
        latest
            .entry(report.context.as_str())
            .and_modify(|(at, outcome)| {
                if report.at > *at {
                    *at = report.at;
                    *outcome = report.outcome;
                } else if report.at == *at {
                    *outcome = tie(*outcome, report.outcome);
                }
            })
            .or_insert((report.at, report.outcome));
    }
    latest
        .into_iter()
        .map(|(context, (_, outcome))| Settled {
            context: context.to_string(),
            outcome,
        })
        .collect()
}

/// A GitHub check run: `status` (queued, in_progress, completed, ...) and the
/// `conclusion` once completed.
pub fn github_outcome(status: &str, conclusion: Option<&str>) -> Outcome {
    match status {
        "queued" | "in_progress" | "pending" | "waiting" | "requested" => Outcome::Pending,
        "completed" => match conclusion {
            Some("success" | "neutral" | "skipped") => Outcome::Pass,
            Some("failure" | "cancelled" | "timed_out" | "action_required") => Outcome::Red,
            _ => Outcome::Blocked,
        },
        _ => Outcome::Blocked,
    }
}

/// A GitHub check run as a report. One with no readable timestamp cannot be
/// ordered against its context's other reports, so it blocks, as on Forgejo.
pub fn github_report(
    context: &str,
    status: &str,
    conclusion: Option<&str>,
    at: Option<u64>,
) -> Report {
    match at {
        Some(at) => Report {
            context: context.to_string(),
            outcome: github_outcome(status, conclusion),
            at,
        },
        None => Report {
            context: context.to_string(),
            outcome: Outcome::Blocked,
            at: u64::MAX,
        },
    }
}

/// A Forgejo commit status state.
pub fn forgejo_outcome(state: &str) -> Outcome {
    match state {
        "success" | "skipped" => Outcome::Pass,
        "pending" | "running" => Outcome::Pending,
        "failure" | "error" | "warning" => Outcome::Red,
        _ => Outcome::Blocked,
    }
}

/// A Forgejo commit status as a report. One with no readable timestamp cannot
/// be ordered against its context's other reports, so it blocks: it is stamped
/// `u64::MAX`, newer than any dated report, so `dedupe` never lets an older
/// dated `success` replace it.
pub fn forgejo_report(context: &str, state: &str, at: Option<u64>) -> Report {
    match at {
        Some(at) => Report {
            context: context.to_string(),
            outcome: forgejo_outcome(state),
            at,
        },
        None => Report {
            context: context.to_string(),
            outcome: Outcome::Blocked,
            at: u64::MAX,
        },
    }
}

/// Whether every changed path is under `docs/` or is a root `*.md` file.
/// An empty change set is not docs-only.
pub fn docs_only<S: AsRef<str>>(paths: &[S]) -> bool {
    !paths.is_empty() && paths.iter().all(|p| docs_path(p.as_ref()))
}

fn docs_path(path: &str) -> bool {
    if path.split('/').any(|part| part == ".." || part == ".") {
        return false;
    }
    match path.strip_prefix("docs/") {
        Some(rest) => !rest.is_empty(),
        None => !path.contains('/') && path.len() > 3 && path.ends_with(".md"),
    }
}

/// What `ship` does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Proceed,
    Pending,
    Refuse {
        kind: RefuseKind,
        reason: &'static str,
    },
}

/// Why `ship` refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefuseKind {
    /// A check is red.
    Red,
    /// The evidence cannot be trusted: an ambiguous ordering, an unknown
    /// conclusion, or no checks at all for a change that is not docs-only.
    Blocked,
}

/// What kind of change the pull request carries, for the no-checks rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    DocsOnly,
    Code,
}

/// Map the settled checks to a decision. Red outranks blocked, blocked
/// outranks pending. A docs-only change with no checks proceeds; any other
/// change with no checks is refused as blocked.
pub fn decide(settled: &[Settled], change: Change) -> Decision {
    let any = |wanted: Outcome| settled.iter().any(|s| s.outcome == wanted);
    if any(Outcome::Red) {
        Decision::Refuse {
            kind: RefuseKind::Red,
            reason: "a check is red",
        }
    } else if any(Outcome::Blocked) {
        Decision::Refuse {
            kind: RefuseKind::Blocked,
            reason: "a check cannot be read as pass or fail",
        }
    } else if any(Outcome::Pending) {
        Decision::Pending
    } else if settled.is_empty() && change == Change::Code {
        Decision::Refuse {
            kind: RefuseKind::Blocked,
            reason: "no checks reported",
        }
    } else {
        Decision::Proceed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(context: &str, outcome: Outcome, at: u64) -> Report {
        Report {
            context: context.into(),
            outcome,
            at,
        }
    }

    fn decide_reports(reports: &[Report]) -> Decision {
        decide(&dedupe(reports), Change::Code)
    }

    #[test]
    fn an_undated_status_blocks_even_beside_an_older_dated_success() {
        // A dated success must not replace the undated report, whichever order
        // the forge lists them in.
        for reports in [
            [
                forgejo_report("ci", "success", Some(5)),
                forgejo_report("ci", "failure", None),
            ],
            [
                forgejo_report("ci", "failure", None),
                forgejo_report("ci", "success", Some(5)),
            ],
        ] {
            assert_eq!(
                decide_reports(&reports),
                Decision::Refuse {
                    kind: RefuseKind::Blocked,
                    reason: "a check cannot be read as pass or fail"
                }
            );
        }
        let github = github_report("build", "completed", Some("success"), None);
        assert_eq!(github.outcome, Outcome::Blocked);
        assert_eq!(github.at, u64::MAX);
    }

    #[test]
    fn older_success_with_newer_failure_is_red() {
        let decision = decide_reports(&[
            report("ci", Outcome::Pass, 1),
            report("ci", Outcome::Red, 2),
        ]);
        assert_eq!(
            decision,
            Decision::Refuse {
                kind: RefuseKind::Red,
                reason: "a check is red"
            }
        );
    }

    #[test]
    fn newer_pending_is_not_hidden_by_older_success() {
        let decision = decide_reports(&[
            report("ci", Outcome::Pending, 5),
            report("ci", Outcome::Pass, 1),
        ]);
        assert_eq!(decision, Decision::Pending);
    }

    #[test]
    fn terminal_wins_a_tie_with_pending_only() {
        let settled = dedupe(&[
            report("ci", Outcome::Pending, 3),
            report("ci", Outcome::Pass, 3),
        ]);
        assert_eq!(settled[0].outcome, Outcome::Pass);
    }

    #[test]
    fn conflicting_terminals_at_one_instant_block() {
        let decision = decide_reports(&[
            report("ci", Outcome::Pass, 3),
            report("ci", Outcome::Red, 3),
        ]);
        assert!(matches!(
            decision,
            Decision::Refuse {
                kind: RefuseKind::Blocked,
                ..
            }
        ));
    }

    #[test]
    fn github_neutral_and_skipped_pass() {
        assert_eq!(github_outcome("completed", Some("neutral")), Outcome::Pass);
        assert_eq!(github_outcome("completed", Some("skipped")), Outcome::Pass);
        assert_eq!(github_outcome("completed", Some("success")), Outcome::Pass);
    }

    #[test]
    fn github_pending_and_red() {
        assert_eq!(github_outcome("queued", None), Outcome::Pending);
        assert_eq!(github_outcome("in_progress", None), Outcome::Pending);
        for conclusion in ["failure", "cancelled", "timed_out", "action_required"] {
            assert_eq!(github_outcome("completed", Some(conclusion)), Outcome::Red);
        }
    }

    #[test]
    fn github_unknown_conclusion_blocks() {
        assert_eq!(
            github_outcome("completed", Some("mystery")),
            Outcome::Blocked
        );
        assert_eq!(github_outcome("completed", None), Outcome::Blocked);
        assert_eq!(github_outcome("odd", None), Outcome::Blocked);
        let decision = decide_reports(&[report(
            "ci",
            github_outcome("completed", Some("mystery")),
            1,
        )]);
        assert!(matches!(
            decision,
            Decision::Refuse {
                kind: RefuseKind::Blocked,
                ..
            }
        ));
    }

    #[test]
    fn forgejo_skipped_passes() {
        assert_eq!(forgejo_outcome("skipped"), Outcome::Pass);
        assert_eq!(forgejo_outcome("success"), Outcome::Pass);
        assert_eq!(forgejo_outcome("pending"), Outcome::Pending);
        assert_eq!(forgejo_outcome("failure"), Outcome::Red);
        assert_eq!(forgejo_outcome("bogus"), Outcome::Blocked);
    }

    #[test]
    fn docs_only_needs_every_path_under_docs_or_root_markdown() {
        assert!(docs_only(&["docs/a/b.png", "README.md"]));
        assert!(!docs_only(&["docs/a.md", "src/lib.rs"]));
        assert!(!docs_only(&["crates/x/README.md"]));
        assert!(!docs_only(&["docs/../src/lib.rs"]));
        assert!(!docs_only(&["notes.txt"]));
        assert!(!docs_only::<&str>(&[]));
    }

    #[test]
    fn all_pass_proceeds_and_empty_needs_docs_exemption() {
        assert_eq!(
            decide_reports(&[report("ci", Outcome::Pass, 1)]),
            Decision::Proceed
        );
        assert!(matches!(decide(&[], Change::Code), Decision::Refuse { .. }));
        assert_eq!(decide(&[], Change::DocsOnly), Decision::Proceed);
    }
}
