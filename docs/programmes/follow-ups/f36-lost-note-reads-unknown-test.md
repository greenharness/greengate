+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# An end-to-end test that a lost note reads `unknown`

## Question

The f34 plan promises that a run note an older greengate rewrote (dropping the `covered` line), or one that cannot be read, makes land report the gate as `unknown`, never `passed`. Only unit tests cover the reader. What seam lets an integration test inject a lost or unreadable note between the pre-stage and land's read, and does the land then name the gate `unknown`?

## Look at

- `crates/greengate-runtime/src/land_outcomes.rs` (the reader, `covered` handling).
- `crates/greengate/tests/it/land.rs`, `unpassed_gates_are_in_the_json_and_the_receipt`.
- The plan's decision log, 2026-12-04 review of the pushed tree (backend).

## Answer looks like

A test in `crates/greengate/tests/it/land.rs` that removes or corrupts the note after the pre-stage and asserts `gates.unpassed` holds the gate with `unknown`, plus the seam it needed.

## Resolution

gist: a test-only seam in land's pre-stage lets an end-to-end test lose the gate evidence, and the owed gate reads `unknown`.

Seam: with `--features test-hooks`, `GREENGATE_TEST_LOSE_EVIDENCE` (presence only) makes `prestage` remove the gate, done and cluster notes on the commit and its tree, and the fingerprint-keyed inputs ref, right after the rehearsal child exits and before `gather` reads (`land_outcomes::lose_evidence`). A removal failure refuses the land. Without the feature the code is compiled out. The inputs ref has to go too: declared-input stamps are keyed by fingerprint, so a tree-keyed removal alone left the gate reading `passed`.

Test: `a_lost_note_names_the_owed_gate_unknown` in `crates/greengate/tests/it/push_gates.rs` (it needs the land fixture's gate there). Land refuses with `evidence-missing`, `gates.unpassed` is exactly `[{pre-push-suite, unknown}]`, the gate ran once, and the remote branch was not created. Known gap: the recovery command after such a refusal is not tested.
