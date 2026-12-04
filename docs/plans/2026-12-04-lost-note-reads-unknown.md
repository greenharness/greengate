---
status: done
branch: prog/follow-ups/f36-lost-note-reads-unknown-test
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f36-lost-note-reads-unknown-test
plan-id: p-01M90355ME3Q7ME0EC1V8BPGW6
---
# f36: a lost note reads unknown

## Review panel

👉 **Decide:** none — approve if a test-only, feature-gated seam in land's `prestage` is acceptable for the end-to-end lost-note test.
📍 greengate · 1 phase · next: Phase 1 (seam, test, Resolution). Panel: backend, rust, tui, unix (sonnet); Codex (gpt-6-astra) on the final body.
**Changed by review:** seam renamed `GREENGATE_TEST_` and gated behind `test-hooks`; removal runs in `prestage` and refuses on failure; refusal and notice asserted.
**Verdicts:** round 1 four approve-with-changes; round 2 three approve-with-changes, unix approve; deltas and Codex approve-with-changes; 11 carried into implementation; words 435 → 741 (×1.70), each addition fixing a wrong or unverifiable statement.

📄 Full reviews: see `## Full reviews (reference)` at the end of this file.

## Goal
Show end to end that when the gate evidence land reads is lost between the pre-stage's rehearsal and land's read, land names the owed gate `unknown` in `gates.unpassed` and never `passed`. Unit tests in `land_outcomes.rs` cover the mapping; no test reaches `gather` through the binary. A narrow seam makes that window reachable.

## Non-goals
- No change to how `land_outcomes` maps a record to an outcome.
- No change to the push hook or to the stamp format.
- No change to land's refusal: a lost note refuses the push (the hook's `evidence-missing`), and the test records that as the observed behaviour.

## Behaviour
The seam: `land_outcomes::gather` reads `greengate-gate`, `greengate-gate-done` and `greengate-gate-cluster` for the pushed tree and commit. Behind `#[cfg(feature = "test-hooks")]`, as the repository's other `GREENGATE_TEST_` seams are (`capture.rs`, `clock.rs`), when the environment variable `GREENGATE_TEST_LOSE_EVIDENCE` is set (presence only, read with `var_os`, so an empty value or `0` also counts), `prestage` calls the removal right after the rehearsal child exits and its signal check, before the exit code is judged and before `gather` reads. The removal prints one stderr line naming the seam, then removes those notes on the tree and the commit (and, added in implementation, the whole fingerprint-keyed inputs ref, see the decision log) with `git notes --ref=<ref> remove --ignore-missing <obj>`, through a small separate function in `land_outcomes.rs`. A missing note is not an error. Any other git failure makes `prestage` refuse before the push with an explicit seam-failure diagnostic; `gather` keeps its signature and stays a read. A forced removal failure is meant to produce that diagnostic and no push attempt; that path is not verified by a test (see Outcome). holds-until: a ticket files it when the seam next changes. The removal is destructive, not a read mask, and only the test's own fixture repository sets the variable. It runs after the rehearsal child exits and before the first read, so it cannot be undone by the pre-stage. Removing evidence can only move a gate toward `unknown`, never to `passed`, so the seam fails closed.

Expected for the test: land exits with its refusal code, the push hook refuses `evidence-missing` without running the gate, and the report's `gates.unpassed` holds `{gate: pre-push-suite, outcome: unknown}`. The remote branch does not move.

## Code review
- greengate: backend, lang:rust (unix and tui left out: the only new output is one stderr notice, when the test seam is set)

## Picture

```
 pre-stage ──writes notes──> greengate-gate / -done / -cluster
                                   │
 child exits ─► signal check ─env set?─┤─yes: remove notes on tree + commit
                                   ▼
               gather reads notes ─► unknown (never passed)
```

The picture shows the window the seam opens: after the rehearsal child exits and `prestage` checks its signal, before gather reads the notes, when the presence flag removes them. The push hook reads the same notes after land: with them gone it refuses `evidence-missing` and runs no gate.

## Phases
- [x] Phase 1 — the presence seam: the removal function in `crates/greengate-runtime/src/land_outcomes.rs`, its call in `prestage` in `crates/greengate-runtime/src/land.rs`, and the test `a_lost_note_names_the_owed_gate_unknown` in `crates/greengate/tests/it/land.rs`, with the ticket's Resolution naming the seam.

## Verification
- `cargo test -p greengate --test it a_lost_note_names_the_owed_gate_unknown --features test-hooks`: expected pass. Input: the fixture's commit with its gate, the notes removed by the seam. Expected: land exits with the documented refusal code (asserted exactly); stderr holds the seam notice and `evidence-missing`; the report on stdout holds `gates.unpassed` as exactly `[{gate: pre-push-suite, outcome: unknown}]`; the remote SHA read before and after the land is the same; the gate's side-effect marker shows no run during the push. Observed: exit 1; stderr holds the seam notice and `evidence-missing`; `gates.unpassed` is exactly the `unknown` gate; the gate ran once; the remote branch was absent. The exit code is asserted as the number 1 (the refusal row of the exit table in land.rs).
- A build without `--features test-hooks` contains no `GREENGATE_TEST_LOSE_EVIDENCE` string (checked with `strings`): expected none, observed recorded at closing.
- Same test with the seam line commented out: not run; the seam-absent control test stands in (exit 0, `unpassed:[]`).
- `cargo test -p greengate --test it land` and `cargo test -p greengate-runtime land_outcomes`: expected pass, no regression.

## Decision log
- 2026-12-04 — the seam runs in `prestage` after the child exits, not in land before the pre-stage and not inside `gather`: the driver's experiment showed that a pre-land removal is re-recorded by the pre-stage.
- 2026-12-04 — a seam, not a drop: the change is one flag and three notes removals, and the unit tests alone leave the land plumbing unproven.
- 2026-12-04 — round 1 (unix): the test does not unset the variable for the rehearsal child or the push hook. Rejected: only the land parent's `prestage` calls the seam, and neither the child nor the hook calls it.

- 2026-12-04 — implementation: the seam also runs `update-ref -d refs/notes/greengate-gate-inputs`. Declared-input stamps are keyed by fingerprint, so notes on the tree alone left the gate reading `passed`. Removing evidence still only moves a gate toward `unknown`.

## Outcome
Shipped as planned, with one change: the seam also deletes the fingerprint-keyed inputs ref, because declared-input stamps otherwise still vouched for the tree. The test sits in `push_gates.rs` beside the land fixture, not `land.rs`. Review fixes: exit code asserted as 1, and a seam-absent control test added (exit 0, `unpassed:[]`). Not done, known gaps: a forced removal-failure test (a lock file planted before land also breaks the rehearsal that must stamp first), the release-build `strings` check and the seam-commented-out run; the seam is `cfg`-gated by construction. Clippy with and without `test-hooks`, `land` and `land_outcomes` tests pass.

## Full reviews (reference)

- Round 1 (sonnet): backend approve-with-changes (5: seam name and destructive removal, verification detail, failure handling, picture); lang:rust approve-with-changes (high: test-hooks gating; medium: ignore-missing removal, verification; low); tui approve-with-changes (stderr notice, refusal text, presence-only reading); unix approve-with-changes (env inheritance rejected, notes removal, exit code).
- Round 2 (sonnet): backend approve-with-changes (refusal exit code not named; phase text widened); lang:rust approve-with-changes (`strings` check must use a release build; clippy with and without the feature); tui approve-with-changes (recovery-command gap, notice text); unix approve.
- Delta after the Codex high (sonnet, backend alone): approve-with-changes, high: the Picture and Decision log still placed the removal in `gather`; fixed. Second delta: approve-with-changes, medium only (forced-failure check, carried).
- Codex (gpt-6-astra, read-only): approve-with-changes, high: `gather` returns a Vec, so a removal failure had no refusal path; fixed by moving the removal to `prestage`. Medium: a flag-absent control (carried).
- Carried into implementation (medium and low, not applied to the body after round 2): the refusal exit code named from its constant; the seam notice text fixed as `greengate: test seam GREENGATE_TEST_LOSE_EVIDENCE set; removing gate evidence notes`; a forced removal failure test; a flag-absent control with exactly one gate execution in each case; `cargo build -p greengate --release` plus `strings` for the absent check, with a `--features test-hooks` positive control; clippy with and without the feature; the fixture's rehearsal child exits 0; the recovery-command gap recorded in the Resolution as a known gap.

<!-- panel: repos=greengate adds=lang:rust reviewers=backend,lang:rust,tui,unix body-sha=192e55499907 -->
