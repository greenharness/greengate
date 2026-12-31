---
status: done
branch: prog/follow-ups/f456-greengate-land-tag-test-comment-and-plan
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f456-greengate-land-tag-test-comment-and-plan
plan-id: p-01MB5TXZ9TE8J1X13YC9Y0NVP0
---
# The land-tag test comment and the tag-audit plan match greengate#783

## Review panel
📍 greengate · 1 phase · 327 words · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6), codex.
**Verdicts:** 4 approve; 1 carried; words 247 → 327 (×1.32).
👉 **Decide:** none — approve if a comment-and-plan fix is enough.
**Changed by review:** drop the pre-stage claim; require `1 passed`; close this plan in its own PR.

## Picture

```
tag v1.0.0 -> commit A        HEAD -> commit B (later)

  1. land --dry-run      HEAD = B   would-land, nothing pushed
  2. land                HEAD = B   refused: not at the tagged commit
  3. checkout A; land    HEAD = A   tag reaches the remote
```

Of these three runs, only the third, which lands, has `HEAD` at the tag.

## Goal

greengate#783 changed `land_tag_lands_a_clean_tag_and_refuses_one_already_on_the_remote`
in `crates/greengate/tests/it/push_gates.rs` (commit `ce0dc15`). The test's
opening comment and the plan that PR landed both lag that commit.

## Non-goals

- Any change to a test's steps or assertions, or to product code.
- Restoring a landing push with `HEAD` away from the tag: the audit refuses it.

## Code review
- greengate: backend, lang:rust (unix, tui left out: comment only, no output change)

## Behaviour

None changes. The test comment says which runs have `HEAD` past the tag (the
dry run, and the push that is refused) and that the landing push has `HEAD` at
the tag. It drops "so the pre-stage must snapshot the tag, not HEAD": the dry
run runs no pre-stage, the landing push has `HEAD` at the tag, and the refused
push asserts only the refusal. The ticket says only the dry run covers `HEAD`-not-tag; the test also
refuses a push from there, so the comment names both.

## Verification

- `cargo test -p greengate --test it land_tag_lands_a_clean_tag` exits 0 and reports `1 passed` (a filter matching nothing also exits 0).
- Reading `docs/plans/2026-12-20-tag-audit-refuses-foreign-checkout.md` after the edit shows `status: done`, `push_gates.rs` in Phase 1, and the test change in Result.
- `git diff` of `push_gates.rs` changes comment lines only.

## Phases

- [x] Phase 1 — `crates/greengate/tests/it/push_gates.rs` (comment);
  `docs/plans/2026-12-20-tag-audit-refuses-foreign-checkout.md`: name
  `push_gates.rs` in its Phase 1, say the test change in its Result, and set
  `status: done`, since its one phase merged as greengate#783. The same PR ticks this phase and sets this plan to `status: done`.

## Result

- `cargo test -p greengate --test it land_tag_lands_a_clean_tag` on the reviewed tree: exit 0, `1 passed; 0 failed; 1144 filtered out`; `cargo fmt --check` exit 0.
- The 12-20 plan read after the edit: `status: done`, `push_gates.rs` in Phase 1, the test change in Result.
- `git diff -U0 origin/main..HEAD -- crates`: comment lines of `push_gates.rs` only.

## Implementation review

- implementation-review: approve-with-changes, then Delta: ambiguous comment fixed, plan closed here. 66k 21 s, 17k 15 s.
- backend: approve. 38k, 14 s. lang:rust: approve. 32k, 7 s.

## Full reviews (reference)

- backend: approve-with-changes, then approve. Picture sentence too broad; stale pre-stage claim; vacuous test filter; this plan's own status. 31k, 33 s + 17k, 14 s.
- lang:rust: approve-with-changes, then approve. Drop the pre-stage claim. 30k, 29 s + 16k, 10 s.
- tui: approve, then approve. Carried: `--dry-run` says `would-land` where the real land is refused. 18k, 13 s + 13k, 12 s.
- unix: approve, then approve. No finding. 19k, 11 s + 11k, 5 s.
- codex: approve, no finding.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=44367b2dc83c -->
