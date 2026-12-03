+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate", "relais"]
+++
# Land shows an owed gate that did not pass

## Question

`amont land` (greengate `land`) lists every owed push gate in `gates_owed` and, when the push goes through, reports `landed`, even for a `warn` gate that never passed on this tree. On relais PR #710 (2026-12-03) `pre-push-greenspotter-cli-probe` was owed, had ended earlier on that tree without passing (warned, could not run, or was deferred on a busy host), and the land still reported `landed`; only the PR body carried the note. What should the land output and its JSON show for each owed gate, so that a gate that did not pass is visible without blocking? Each owed gate gets one outcome: passed, warned, deferred, or could not run.

## Look at

- `crates/greengate-runtime/src/land.rs`: `gates_owed` (about lines 137, 184, 892, 1322), the result states (lines 146-152), and the pre-stage's owed list (about lines 991-1100).
- The relais run on 2026-12-03: `amont land --json` of `fix/programme-grilling-scope` (`pushed` e387b1ff8), with `gates.owed` = `pre-push-greenspotter-cli-probe`.
- `decisions/docs/programmes/time-to-done/t05-background-gate-rule.md`: the detached-land receipt lists the owed gates; it does not say which passed.
- `decisions/docs/programmes/gate-guardrails/t15-prune-failure-evidence.md`: greengate 6.1.0 once stamped a `warn` gate's pass in a way land misread.

## Answer looks like

Land's text output and its JSON name every owed gate with one of the four outcomes, in the same order as `gates_owed`. A `warn` gate that did not pass prints its own line and no longer reads as a clean landing. Covered by a test in `crates/greengate/tests/it/` where a `warn` gate is deferred on a busy host and the land result names it as deferred. Existing consumers of `gates_owed` keep reading the same array.
