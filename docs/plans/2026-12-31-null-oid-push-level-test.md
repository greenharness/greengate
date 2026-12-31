---
status: done
branch: prog/follow-ups/f460-greengate-null-oid-push-level-test
repos: [greengate]
adrs: [ADR-0022, ADR-0080]
ticket: decisions:follow-ups/f460-greengate-null-oid-push-level-test
plan-id: p-01MB61J5EPB2EM8NH7SCWB7HE8
---
# A push-level test holds the null-oid refusal

## Review panel

📍 greengate · 1 phase · 476 words · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6).
**Verdicts:** 3 approve-with-changes, 1 approve; 4 carried; words 326 → 476 (×1.46).
👉 **Decide:** none — approve if fixing the second place that prints the null oid belongs here.
**Changed by review:** `load_at` answers for the placeholder without git.

## Picture

```
pushed ref              release_commits      refusal line
v1.0.0  HEAD          --+
v1.0.1  absent object --+--> [000..0, HEAD] --> "tag commit HEAD (...)"
v0.9.0  delete        x (no release)             never "0000000000"
```

The absent-object tag puts the placeholder in the list; the delete adds nothing.
`load_at` answers for the placeholder without git.

## Goal

Close the three parts of the ticket: an integration test that fails when
`waiver_source` stops skipping the placeholder; the earlier fix's plan records
its observed results; `releasing`'s doc comment is wrapped and the duplicate
null filter in `release_commits` is gone.

## Non-goals

- No change to what the audit refuses. The one printed change is the waiver note for the placeholder, which today carries the 40-zero oid.
- The `release_commits` placeholder and `foreign_checkout` stay as they are.

## Code review

- greengate: none — one integration test, a comment wrap, a no-op filter removal and a reworded note for the placeholder that leaves the refusal unchanged.

## Behaviour

`release_commits` keeps only the `releasing` filter,
which already excludes a null local oid.

`load_at` given the placeholder no longer calls git. It returns no entries,
`unreadable: true` and the note "a tag in this push names no commit in this
repository, so no waiver covers the push; push the other tags without it". The refusal and its hint are unchanged; today's note
prints the 40 zeros in its `git ls-tree` hint.

The ticket asks for a push of one `v*` tag and one delete. Since greengate#784
(merged before the null-oid fix) a delete is no release, so that push alone
never yields the placeholder and cannot fail without the skip. The test pushes
a tag on `HEAD`, a tag whose object is not in the repository (the only source
of the placeholder) and a `v*` delete.

## Verification

- `a_mixed_push_refusal_names_no_null_oid` (`tests/it/audit.rs`): the whole captured output of the refused push holds no `0000000000` and names the HEAD commit; fails with the placeholder skip removed from `waiver_source`, and fails with the one removed from `load_at`.
- The same push with a HEAD commit whose waiver file covers the advisory: still refused.
- The same push with only the tag on `HEAD` and the delete, skip removed: passes, which shows why the third ref is needed.
- The push-level test also requires exit code 1 and `tag commit <first 10 of HEAD>` on the `waivers read from` line.
- `waiver_source_skips_the_null_placeholder`: fails with the skip removed.
- `cargo test -p greengate-runtime audit` and `cargo test -p greengate --test it audit`: all pass, counts recorded.

Observed 2026-12-31:

- Branch: `cargo test -p greengate-runtime audit` 61 passed; `cargo test -p greengate --test it audit` 72 passed. The push test also passes with no real `cargo-audit` on `PATH`.
- `waiver_source` skip removed: the push test fails (`waivers read from tag commit 0000000000, …`) and the unit test fails.
- Same mutation, two refs (tag on `HEAD` and delete), unwaived: exit 1, no zeros, passes.
- `load_at` skip removed: the push test fails.
- Waived control (`HEAD` waiver): tag on `HEAD` and delete exits 0; adding the absent tag exits 1.

## Phases

- [x] Phase 1 — `crates/greengate/tests/it/audit.rs`, `crates/greengate-runtime/src/hooks/audit.rs`, `docs/plans/2026-12-20-mixed-push-refusal-skips-null-oid.md`, `changes/absent-tag-waiver-note-names-no-null-oid.md`

## Implementation review

- implementation-review: approve-with-changes; test lacked a `cargo-audit` shim (fixed), status, note text, fragment name, waived-control line (fixed). 89k tokens, 44 s. Delta: approve, all five resolved; 27k tokens, 16 s.

## Decision log

- 2026-12-31 — the test carries an absent-object tag beside the tag and the delete, against the ticket's two-ref wording, which cannot go red on current code; decided-by: agent (ADR-0080).
- 2026-12-31 — the waiver note also printed the placeholder, so `load_at` answers for it without git; decided-by: agent (ADR-0080).

## Full reviews (reference)

Round 1: backend approve-with-changes (1 blocking: `load_at` prints the placeholder; 37k, 40 s);
lang:rust approve-with-changes (1 high, same; 50k, 80 s); tui rework (1 blocking, same; 34k, 39 s);
unix approve-with-changes (1 high, same; 1 medium: assert exit 1 and HEAD; 34k, 49 s).

Round 2: backend, lang:rust, tui approve-with-changes (low only); unix approve.

Carried into implementation:
- the picture's caption also names `load_at`;
- the push test asserts the new note and no "commit the file and re-tag";
- the note names the cause and the way out: "a tag in this push names no commit in this repository, so no waiver covers the push; push the other tags without it";
- Codex (medium): a waived control, tag on `HEAD` plus delete exits 0, adding the absent tag exits 1.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=0fee2ffc2f85 -->
