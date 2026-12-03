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

use crate::policy::Policy;

/// The full git key a `set mode` line stores under.
pub const KEY: &str = "greengate.mode";

/// The short names of the test gates: the four built-in ones, and any
/// declared check of the same short name (amont's own `pre-commit cargo-test`
/// moves the Rust suite to commit). clippy, go-vet and pyright are Heavy but
/// not tests: ADR-0094 keeps them in `rnd`. Its sibling list is
/// `host_slots::HEAVY`; a test below keeps this one inside it.
pub const TEST_GATES: &[&str] = &["run-tests-js", "cargo-test", "go-test", "pytest"];

/// The short name of the declared selector (ADR-0094). `rnd` drops it too:
/// a selector is a test gate of its own, and the fast local set drops the
/// tests. It is not in `TEST_GATES`, because it is a declaration, not a
/// built-in Heavy gate.
pub use crate::policy::SELECTOR;

/// The full test gate a stack's selector replaces in `maintenance`: `rust`
/// narrows `cargo-test`, `vitest` narrows `run-tests-js`. Python and Go have
/// no selector (t02), so they have no entry and keep the full suite.
fn gate_of(stack: crate::policy::Stack) -> &'static str {
    match stack {
        crate::policy::Stack::Rust => "cargo-test",
        crate::policy::Stack::Vitest => "run-tests-js",
    }
}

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
    pub fn drops(self) -> Vec<&'static str> {
        match self {
            ProjectMode::Rnd => TEST_GATES
                .iter()
                .copied()
                .chain(std::iter::once(SELECTOR))
                .collect(),
            ProjectMode::Maintenance => Vec::new(),
        }
    }

    /// Does this mode drop `check` (a full id)?
    pub fn drops_check(self, check: &str) -> bool {
        self.drops()
            .iter()
            .any(|short| crate::skip_suppresses(check, short))
    }
}

/// The full test gates a trusted, blocking `test-selected` declaration
/// replaces in `maintenance` (ADR-0094, t12): `cargo-test` for a `rust`
/// selector, `run-tests-js` for a `vitest` one. Empty unless the mode is
/// `maintenance` (rnd drops the gates outright), and empty for a selector
/// that is skipped, judged from `hook.skip` (`machine`) and the policy's
/// skips directly. Never through `configured_skips`, which these feed.
///
/// A dropped gate is a skip, never a pairing: a skip leaves it out of
/// `passed`, so the attestation never names it and CI's full PR suite never
/// skips (`ci.attested-skip`).
pub fn replaced_by_selection(policy: &Policy, machine: &[String]) -> Vec<&'static str> {
    if ProjectMode::of(policy) != ProjectMode::Maintenance {
        return Vec::new();
    }
    let skipped = |id: &str| {
        machine
            .iter()
            .chain(policy.skips.iter())
            .any(|s| crate::skip_suppresses(id, s))
    };
    let mut out: Vec<&'static str> = Vec::new();
    for sel in &policy.selections {
        if !sel.blocks || skipped(&sel.id) {
            continue;
        }
        let gate = gate_of(sel.stack);
        if !out.contains(&gate) {
            out.push(gate);
        }
    }
    out
}

impl std::fmt::Display for ProjectMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Selection;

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
        assert_eq!(
            crate::manifest::declared_mode(&lines),
            Some(ProjectMode::Rnd)
        );
        assert_eq!(
            crate::manifest::declared_mode(&crate::manifest::parse_lines("")),
            None
        );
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

    fn selector_policy(extra: &str) -> Policy {
        let lines = crate::manifest::parse_lines(&format!(
            "pre-commit test-selected .rs block heavy greengate test-selected rust -- cargo test\n{extra}"
        ));
        let (policy, _) = Policy::from_lines(&lines);
        policy
    }

    #[test]
    fn a_blocking_rust_selector_replaces_cargo_test_in_maintenance() {
        let policy = selector_policy("");
        assert_eq!(replaced_by_selection(&policy, &[]), vec!["cargo-test"]);
    }

    #[test]
    fn a_warning_selector_replaces_nothing() {
        let policy = selector_policy("");
        let warn = Policy {
            selections: vec![Selection {
                blocks: false,
                ..policy.selections[0].clone()
            }],
            ..policy.clone()
        };
        assert!(replaced_by_selection(&warn, &[]).is_empty());
    }

    #[test]
    fn a_skipped_selector_replaces_nothing_and_a_skipped_gate_is_left_alone() {
        let policy = selector_policy("");
        let id = policy.selections[0].id.clone();
        assert!(replaced_by_selection(&policy, std::slice::from_ref(&id)).is_empty());
        assert!(replaced_by_selection(&policy, &["test-selected".to_string()]).is_empty());
    }

    #[test]
    fn rnd_drops_nothing_extra_from_a_selector_because_it_drops_everything() {
        // In rnd the mode drops the gates outright; the selector adds nothing.
        let policy = selector_policy("set mode rnd\n");
        assert!(replaced_by_selection(&policy, &[]).is_empty());
        assert!(ProjectMode::Rnd.drops().contains(&SELECTOR));
    }

    #[test]
    fn without_a_selector_maintenance_drops_nothing() {
        let policy = Policy::default();
        assert!(replaced_by_selection(&policy, &[]).is_empty());
    }
}
