---
status: active
branch: prog/follow-ups/f286-greengate-tag-audit-subdirectory-test
repos: [greengate]
adrs: [ADR-0022]
ticket: decisions:follow-ups/f286-greengate-tag-audit-subdirectory-test
---
# The tag audit run from a subdirectory

## Goal

The `v*` audit judges the same tree whether it starts at the repository root or
in a subdirectory: it finds the lockfile and the tagged commit's waiver file.

## Non-goals

- Waiver syntax, expiry, the tagged-commit read (f41, f285, f284).

## Code review

- greengate: none — a one-line `git ls-files` scope change plus one test; backend and lang:rust profile reviewers read this diff.

## Behaviour

Finding: `crate::tracked_paths()` runs a bare `git ls-files`, which lists only
paths under the current directory, relative to it. From a subdirectory the audit
sees no root lockfile, so `audit-js` is `Inert` and a tag with shipped
vulnerabilities passes with no output. Git itself runs a pre-push hook at the
top of the work tree, so a push is unaffected; a manual `amont pre-push-audit-*`
run from a subdirectory is. Decision: list the whole repository
(`ls-files --full-name -- :/`), repo-relative, as every caller already assumes.
The waiver read (`git show <commit>:<file>`) is root-relative and unaffected.

## Verification

- Integration `a_tag_audit_run_from_a_subdirectory_judges_the_same_as_from_the_root`
  (red before the fix): a tag that commits the waiver passes, one that does not
  is refused, both started from `pkg/deep`.
- Observed: before the fix the test failed at its first assertion (no lockfile found from `pkg/deep`, empty output); after, `cargo test -p greengate --test it -- a_tag audit` and `cargo test -p greengate-runtime` pass.
- Review (opus): all `tracked_paths` callers take repo-relative paths; `amont list` from a subdirectory now lists the whole repo. Left: `dispatch::enter_all_files_mode` still lists the cwd only (filed as a leftover).

## Phases

- [x] Phase 1 — `crates/greengate-runtime/src/lib.rs`, `crates/greengate/tests/it/audit.rs`, `changes/tag-audit-from-a-subdirectory.md`

## Decision log

- 2026-12-20 — chosen: fix `tracked_paths` to the whole repo, not record "always runs from the root" (the test proves it does not hold for a manual run); decided-by: agent (ADR-0080).
