//! A repository's project mode (decisions ADR-0094, `ci.project-mode`).
//!
//! `set mode rnd|maintenance` in the trusted manifest. The mode is the
//! repository's, changed only by a plan (`ci.mode-is-declared-and-planned`),
//! so it is read from the manifest's policy and never from `git config`: a
//! machine cannot put a repository in `rnd`. An absent key, or a manifest
//! that is not trusted, is `maintenance`, which narrows nothing.
//!
//! What each mode changes lives here, once. In `rnd` it is the test gates,
//! dropped at both stages; `configured_skips` is only how `rnd` applies that
//! list, so the Maintenance build (t12) can give `maintenance` its own
//! behaviour without touching the callers.

use crate::manifest::{Line, PolicyLine};
use crate::policy::Policy;

/// The full git key a `set mode` line stores under.
pub const KEY: &str = "greengate.mode";

/// The short names of the test gates: the four built-in ones, and any
/// declared check of the same short name (amont's own `pre-commit cargo-test`
/// moves the Rust suite to commit). clippy, go-vet and pyright are Heavy but
/// not tests: ADR-0094 keeps them in `rnd`.
pub const TEST_GATES: &[&str] = &["run-tests-js", "cargo-test", "go-test", "pytest"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProjectMode {
    /// The default: every gate runs, as before modes existed.
    #[default]
    Maintenance,
    /// The fast local gates only; CI proves the full set on main.
    Rnd,
}

impl ProjectMode {
    pub const ALL: [ProjectMode; 2] = [ProjectMode::Rnd, ProjectMode::Maintenance];

    pub fn as_str(self) -> &'static str {
        match self {
            ProjectMode::Maintenance => "maintenance",
            ProjectMode::Rnd => "rnd",
        }
    }

    /// The exact word, in any case. Anything else is not a mode.
    pub fn parse(value: &str) -> Option<ProjectMode> {
        ProjectMode::ALL
            .into_iter()
            .find(|m| m.as_str().eq_ignore_ascii_case(value.trim()))
    }

    /// The mode in effect: the trusted policy's `set mode`, else
    /// `maintenance`. The policy is empty when the manifest is not trusted.
    pub fn of(policy: &Policy) -> ProjectMode {
        policy
            .settings
            .get(KEY)
            .and_then(|v| ProjectMode::parse(v))
            .unwrap_or_default()
    }

    /// The skip targets this mode adds to every stage: short names, which
    /// `names_check` matches against built-in and declared ids alike.
    pub fn drops(self) -> &'static [&'static str] {
        match self {
            ProjectMode::Rnd => TEST_GATES,
            ProjectMode::Maintenance => &[],
        }
    }

    /// Does this mode drop `check` (a full id)?
    pub fn drops_check(self, check: &str) -> bool {
        self.drops()
            .iter()
            .any(|short| crate::skip_suppresses(check, short))
    }
}

impl std::fmt::Display for ProjectMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What the manifest's lines declare, trusted or not: for text that
/// describes the repository (the AGENTS.md block) and for saying that a
/// declared mode is not applied. Never for deciding what runs.
pub fn declared(lines: &[Line]) -> Option<ProjectMode> {
    lines.iter().find_map(|l| match l {
        Line::Policy {
            what: PolicyLine::Set { key, value },
            ..
        } if key == KEY => ProjectMode::parse(value),
        _ => None,
    })
}

/// [`declared`] for the repository at `root`, read from disk.
pub fn declared_in(root: &std::path::Path) -> Option<ProjectMode> {
    declared(&crate::manifest::read_lines(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(lines: &str) -> Policy {
        Policy::from_lines(&crate::manifest::parse_lines(lines)).0
    }

    #[test]
    fn absent_key_is_maintenance_and_drops_nothing() {
        let m = ProjectMode::of(&Policy::default());
        assert_eq!(m, ProjectMode::Maintenance);
        assert!(m.drops().is_empty());
        assert!(!m.drops_check("pre-push-cargo-test"));
    }

    #[test]
    fn rnd_drops_the_test_gates_and_keeps_clippy() {
        let m = ProjectMode::of(&policy("set mode rnd\n"));
        assert_eq!(m, ProjectMode::Rnd);
        for id in [
            "pre-push-run-tests-js",
            "pre-push-cargo-test",
            "pre-push-go-test",
            "pre-push-pytest",
            // A declared commit-time move of the Rust suite (amont's own).
            "pre-commit-cargo-test",
        ] {
            assert!(m.drops_check(id), "{id} should be dropped in rnd");
        }
        for id in [
            "pre-commit-clippy",
            "pre-commit-go-vet",
            "pre-commit-pyright",
            "pre-push-audit-js",
            "pre-push-secrets",
        ] {
            assert!(!m.drops_check(id), "{id} must stay in rnd");
        }
    }

    #[test]
    fn every_test_gate_is_a_heavy_built_in() {
        for short in TEST_GATES {
            assert!(
                crate::host_slots::HEAVY
                    .iter()
                    .any(|h| crate::short_name(h) == *short),
                "{short} is not a built-in Heavy gate"
            );
        }
    }

    #[test]
    fn declared_reads_the_line_whatever_the_trust() {
        let lines = crate::manifest::parse_lines("set mode RND\n");
        assert_eq!(declared(&lines), Some(ProjectMode::Rnd));
        assert_eq!(declared(&crate::manifest::parse_lines("")), None);
    }

    #[test]
    fn parse_takes_the_exact_word_only() {
        assert_eq!(
            ProjectMode::parse("Maintenance"),
            Some(ProjectMode::Maintenance)
        );
        assert_eq!(ProjectMode::parse("rnd"), Some(ProjectMode::Rnd));
        assert_eq!(ProjectMode::parse("r&d"), None);
        assert_eq!(ProjectMode::parse("rnd # fast"), None);
    }
}
