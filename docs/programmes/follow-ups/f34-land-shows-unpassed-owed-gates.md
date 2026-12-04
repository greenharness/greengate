+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

Shipped in greengate 6.11.0 (PR #611, plan
`docs/plans/2026-12-04-land-unpassed-owed-gates.md`). The shape differs from
"Answer looks like", by the plan's review: land does not give every owed gate
an outcome. `gates.owed` is unchanged, and a new `gates.unpassed`
(`[{"gate", "outcome"}]`, always present, `[]` when every owed gate passed)
names only the gates that did not pass, with `deferred`, `warned`, `failed`,
`unavailable` or `unknown`. Each one prints
`gate <name> did not pass (<outcome>)` on stderr, after the `next` commands
and before the verdict. Exit codes and `status` are unchanged, so a warn gate
still does not block.

relais needs no change: it reads no `gates.owed` field. It was named here
because the evidence came from a relais land (PR #710).

The review's carried findings are f35–f39; f35 is the post-release rollback
count.

## Verification

The plan's Verification record holds the observed results; CI on #611 and the
6.11.0 release run passed on all six targets.
