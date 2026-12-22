+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# The `sign evidence` GATE hint under a Windows runner's Git Bash is unchecked

## Question

f80 (greengate#812) made a copied `sign evidence` step without `GATE:` stop with a hint naming `GATE` and `ci-main-<family>`. Its test `the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset` failed on the Windows runner with empty stderr from its `bash`, so it was gated `#[cfg(unix)]`, and Windows CI no longer runs it. Nobody checked whether the hint prints under Git Bash. The old body's `unbound variable` failure was also checked only by reading, not by running it. Does the hint print under a Windows runner's Git Bash, and does the old body fail as stated?

## Look at

- greengate `ci_snippets` tests: `the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset` and its `#[cfg(unix)]` gate.
- The `sign evidence` block in the `ci-snippets` marked block, and the eight template copies under `templates/ci/`.

## Answer looks like

Run the `sign evidence` block with `GATE` unset under a Windows runner's Git Bash (a Windows CI job, or a Git Bash run on the runner), and record its stderr. If the hint prints, remove the `#[cfg(unix)]` gate so the test runs on Windows CI. If it does not, make the block print the hint under Git Bash, then un-gate the test. Record the observed stderr of the old body with `GATE` unset.

## Done when

`the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset` passes on the Windows CI runner without `#[cfg(unix)]`, or the ticket's gist names the observed Git Bash stderr and why the gate stays.
