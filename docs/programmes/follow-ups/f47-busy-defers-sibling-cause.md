+++
type = "research"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Why a commit once deferred behind its own checks

## Question

On CI (#622, attempt 1), `busy_defers::a_commit_never_defers_behind_its_own_checks` saw a commit defer behind its own sibling check once. "The busy-defers slot handoff test is timing-sensitive" (f28) widened the test's margin (`slotWait` 1 → 3 s, `sleep 2` → `sleep 5`). That is a mitigation, not a fix, and the cause is still unconfirmed.

Three causes fit:

1. the first check was granted late;
2. the release interleaved with the second check's wait;
3. the admission lock was contended.

Which one was it? Is there a shipped bug in how `sibling_bounds` counts a sibling that is queued but not yet granted? If counting that sibling as the commit's own work would change ADR-0022's admission policy, say so as a decision for the person rather than making the change.

## Look at

- `crates/greengate/tests/it/busy_defers.rs`, the test near line 616 and its doc comment.
- `sibling_bounds` and the admission path that decides whether to defer.
- f28's Resolution and `docs/plans/2026-12-04-f28-busy-defers-handoff-flake.md`.
- ADR-0022 (via greentopo).

## Answer looks like

The cause, named with evidence: a reproduction with the old 1 s / 2 s numbers under a controlled delay, or a trace. Then one of two outcomes: a fix with a regression test, or a stated policy question with 2–4 options, recommendation first.
