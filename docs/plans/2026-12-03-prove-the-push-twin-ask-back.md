---
status: active
branch: prog/project-modes/t16-ask-back-push-twin
repos: [amont]
adrs: [ADR-0094]
ticket: decisions:project-modes/t16-ask-back-push-twin
plan-id: p-01M8YBZHG7MCH3092PMHX3FNSK
---
# Prove the push twin ask-back

## Review panel

👉 **Decide:** none — approve if proving both paths with tests, plus one hint fix, answers t16.
📍 amont · 1 phase · next: Phase 1 (tests drafted, hint fixed). Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** hint names land or rehearse; the first land holds the slot; release note as a `changes/` fragment.
**Verdicts:** round 2: 2 approve, 2 approve-with-changes; codex high applied, backend re-approved; 6 carried; words 607 → 754 (×1.24).
📄 Full reviews: [2026-12-03-prove-the-push-twin-ask-back.reviews.md](2026-12-03-prove-the-push-twin-ask-back.reviews.md)

## Picture

none: two integration tests and one string change; there is no structure to draw.

## Goal

t12 proved the Maintenance ask-back at the commit gate only. This plan proves
the push twin of `test-selected` and the `--full` escape through
`greengate land`, the fleet's push path, with integration tests on a real bare
remote. It also corrects the push-stage escape hint, which names a command the
default `greengate.pushGates refuse` would refuse.

## Non-goals

- The selector, the answer format and the union rule: unchanged (t04, t12).
- Splitting `greengate::it` so selection can map `tests/it` (t18).
- `greengate.conf`, its busy-host comment, and the AGENTS.md wording: a
  follow-up, not this plan.
- A release: the hint fix rides the next release as a `changes/` fragment.
- The land failure line naming the request file and the next command: a
  follow-up. The land test asserts exit 1 and the request text.

## Code review

- amont: lang:rust (backend, unix, tui left out: one string in `test_select.rs` and integration tests; no new module, flag or output shape)

## Behaviour

Observed on 2026-12-03 before any fix, on a fixture with crate `a` (lib plus
integration binary `it`), a fake `cargo`, and a bare `origin`:

1. **Push twin ask-back.** With `set onBusy defer`, a pre-commit on a held
   slot defers `test-selected` and stamps nothing. `greengate land` then runs
   the push twin: land's pre-stage forces `GREENGATE_ON_BUSY=wait`
   (`rehearsal.rs`, `ON_BUSY_ENV`), so the commit's `onBusy defer` with
   `slotWait 1` does not excuse the twin at land, only at an inline
   `git push`; land can still defer at its timeout ceiling
   (`a_gate_deferred_at_the_ceiling_still_lets_land_push`). The land test
   holds the slot during its first land call and releases it through
   `busy_defers::release_after` once land queues (3 s, past `slotWait`,
   before the ceiling), then asserts the request, not a deferral. The unmapped tip is refused before git connects:
   land exit 1 (land folds the gate's exit 3 into 1), the markdown request bound to `tree <tip tree>`, the request
   file written in the person's worktree, nothing on the remote, nothing run.
   An answer bound to another tree is named stale and refused the same way.
   The answer for the tip tree lands the branch, runs the union (`x::` unit
   tests plus `binary_id(=a::it)`), and stamps `pre-push-test-selected` on the
   tree, never `cargo-test`.
2. **Full escape.** `GREENGATE_SELECTION=full greengate land` on an unstamped
   tip runs the declared full command once, writes no request, lands, and
   stamps `pre-push-test-selected`.

Both pass without a product fix. One defect is found and fixed: the push
request's escape line reads `GREENGATE_SELECTION=full git push ...`. Under the
default `greengate.pushGates refuse`, a bare `git push` of an unstamped tip is
refused before the gate runs, so the request is only ever printed inside a
rehearsal (`greengate land` or `greengate rehearse`). The line becomes
`GREENGATE_SELECTION=full greengate land (or rehearse)`, so a person who
only rehearsed is not told to push. Both work under `refuse` and `inline`:
the rehearsal's hook child inherits the variable (test 2 proves the land
form). The land test asserts the new line and that `git push` is gone.

## Phases

- [ ] Phase 1 — tests and the hint: `crates/greengate/tests/it/test_selected.rs` (fixture `repo_with`, `with_origin`, one `land` helper taking an optional slot dir, two land tests asserting `calls == ""` before an answer; flip the old-hint assertions at `test_selected.rs:289` and `:638` to `GREENGATE_SELECTION=full greengate land` and assert `git push ...` is gone), `crates/greengate-runtime/src/test_select.rs` (`Stage::Push` escape), `changes/<slug>.md` (a fragment from `greengate changelog new`, never an edit under `## Unreleased`)

## Decision log

- 2026-12-03 — Prove the ask-back through `greengate land` rather than a
  bare `git push`, because land is the fleet's push path (`work.landing`) and
  a bare push of an unstamped tip is refused by default before the gate runs.
- 2026-12-03 — Reach the unstamped tip through a busy-host deferral, because
  it is the stamp-less path t12 named that disables no safety; the full-escape
  test uses a hookless commit, which stands for a rebase or an amend.

## Verification

- Phase 1: `cargo test --locked -p greengate --test it -- test_selected::` →
  `a_deferred_commit_asks_back_at_land_and_lands_on_the_answer` and
  `the_full_escape_lands_and_stamps_test_selected` pass, and the existing
  push tests pass with the new hint → <result>
- Phase 1: land with a stale answer → exit 1, named stale, remote unchanged, nothing run → <result>
- Phase 1: revert the hint alone and rerun → the two hint assertions fail
  (the tests see the line) → <result>
- Phase 1: `cargo clippy --locked -p greengate --tests -- -D warnings` and
  `cargo fmt --check` → clean → <result>

## Outcome

<!-- panel: repos=amont reviewers=backend,lang:rust,tui,unix body-sha=075961b8eb94 -->
