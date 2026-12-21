+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A copied `sign evidence` step without `GATE:` fails with an unbound variable

## Question

f346 (greengate#805) made the `sign evidence` block read its gate from `$GATE`. Its implementation review approved the change and left one finding unfixed, as optional: a copy whose step omits `GATE:` stops with `GATE: unbound variable` instead of a pointed hint saying which env var to set.

## Look at

- greengate `templates/ci/` (rust, go, python and js): the `sign evidence` step's `GATE: ci-main-<family>` line.
- The `sign evidence` body in the `ci-snippets` marked block, and how `ci-snippets` checks a copy.

## Answer looks like

A copy whose `sign evidence` step omits `GATE:` fails with a message that names the missing `GATE` env var and the expected value (`ci-main-<family>`), or the check reports the omission before the step runs. The `ci-snippets` tests cover that case.

## Resolution

gist: a `sign evidence` step without `GATE:` stops naming the env var and `ci-main-<family>`.

The `sign evidence` snippet starts with `: "${GATE:?set GATE: ci-main-<family> (rust, go, python or js) in this step's env}"`, copied into the eight templates under `templates/ci/`. The `ci_snippets` test `the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset` runs the block with `GATE` unset.
