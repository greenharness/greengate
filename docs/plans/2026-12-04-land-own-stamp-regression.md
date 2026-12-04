---
status: done
branch: prog/follow-ups/f13-land-refuses-its-own-stamp
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f13-land-refuses-its-own-stamp
plan-id: p-01M8ZYFB33S3QV9KS3V3H4WJ8D
---
# f13: land and its own stamp

## Review panel

👉 **Decide:** none — approve if a test plus a recorded diagnosis (no product change) closes f13.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, rust, tui, unix (sonnet).
**Changed by review:** Goal narrowed to the same-version case; Verification added; follow-up named in the Resolution.
**Verdicts:** round 2 two approve-with-changes carried, one approve; 4 carried (negative check, notes output, token wording, version-split detection); words 291 → 409 (×1.4).

📄 Full reviews: [docs/plans/2026-12-04-land-own-stamp-regression.reviews.md](2026-12-04-land-own-stamp-regression.reviews.md)

## Picture

```
 pre-stage (binary A) --stamp token(A)--> notes
 hook      (binary B) --reads token(B)--> notes   A != B => evidence-missing
```

The stamp land's pre-stage writes answers only for the binary that wrote it.

## Goal
Answer why a land refused `evidence-missing` right after its pre-stage stamped the tree, and guard the same-version case: a land whose pre-stage runs a commit-time gate for unrecorded commits pushes on its first attempt. The sighted version split is not pinned by this test; the follow-up in the Resolution covers it.

## Non-goals
No change to land, the hook or the stamp format. The cause found in the notes (below) is a binary-version difference the f06 guard missed on one machine; its detection is named in the Resolution as a follow-up for the driver to file now: the refusal should name both binary versions and the re-run command.

## Code review
- greengate: none — a test and a ticket file only, no product code

## Behaviour
The notes of the sighted tree (greengate `a84488f8`) hold two `pre-push-cargo-test` tokens: `1a412c1f905ca181`, the token of greengate 5.1.1, from the first pre-stage run, and `2653670353ffc0f5`, the token of 5.2.0, from a second run 35 minutes later. A built-in gate's token seals the running binary's version (`gate_identity::builtin_token`), so the stamp the first pre-stage wrote answered only for 5.1.1 while the hook that judged the push ran 5.2.0. The second land ran the gate again under 5.2.0 (two runs, not "passed at once"). On current main, with one greengate for land and hook, a land whose pre-stage runs a built-in `cargo-test` paired with an unrecorded commit-time `cargo-test` over a merge tip pushes at its first attempt; the new test pins that the land completes and exits 0, with `evidence-missing` on neither stream and the tip on the remote. It skips, as the file's other tests do through `missing(..)`, when node or cargo is absent.

## Phases
- [x] Phase 1 — the regression test (using the shared land fixture helpers) and the ticket's Resolution, which names the detection follow-up for the driver to file: `crates/greengate/tests/it/push_gates.rs`, `docs/programmes/follow-ups/f13-land-refuses-its-own-stamp.md`

## Verification
- `cargo test -p greengate --test it land_with_an_unrecorded_commit_time_namesake` at main: expected pass, actual pass; same test copied onto v5.2.0: pass (so it pins the one-version case, not the sighted split).
- Token arithmetic, recorded in the Resolution: sha1 of `builtin\0pre-push-cargo-test\0<version>` via `printf 'builtin\0pre-push-cargo-test\0%s' <version> | git hash-object --stdin` (first 16 hex characters) gives `1a412c1f905ca181` for 5.1.1 and `2653670353ffc0f5` for 5.2.0; the notes read with `git notes --ref=greengate-gate show a84488f8`.

## Decision log
- 2026-12-04 — no product change, because the failure does not reproduce with one greengate version (checked on 5.2.0 and main) and the stamp history shows two versions.

## Implementation review
- implementation-review (opus): approve-with-changes; plan tick, Resolution claim narrowed to `testPushedTree` true, assertion tightened to `for this tree`: all fixed.

## Outcome
Test added; f13 closed with the version-split diagnosis; follow-up (name both versions in the refusal; why f06's guard missed the split) left for the driver to file.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=239014061b16 -->
