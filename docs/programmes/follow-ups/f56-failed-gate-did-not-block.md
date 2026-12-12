+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
+++
# A push gate that reads failed did not block the land

## Question

On 2026-12-12 `amont land` for relais PR 870 printed `gate pre-push-greenspotter-cli-probe did not pass (failed)`, and the push went through. f34 made the land output name an owed gate that did not pass, but its answer kept warn gates non-blocking and left the exit codes unchanged. Is a gate that ends `failed` meant to block a push, or only to be shown? If it should block, which gate mode or land path must change; if it should not, what does the `failed` outcome tell a reader?

## Look at

- f34's Resolution, and the `did not pass` line in greengate's land code.
- The `pre-push-greenspotter-cli-probe` gate definition: its declared mode, and how `failed` differs from `warned` and `could not run`.
- The land receipt for relais PR 870 on 2026-12-12, if it is still on disk.

## Answer looks like

A Resolution that says whether a `failed` owed gate may pass a land, citing the gate's declared mode. If it must block, a fix with a test in which the land is refused, and the outcome is reported in the land output and its JSON.

## Resolution

gist: a `failed` owed gate blocks only when declared `block`; a `warn` gate that fails is shown and does not stop the land, by design.

`pre-push-greenspotter-cli-probe` is declared `warn` in the vendored greenspotter pack (relais `greengate.conf`), so on relais PR 870 `failed` was a visible warning and the land was meant to go through. f34's rule holds: severity decides, `unpassed` only reports. Both directions are already tested: `land_names_a_warn_gate_that_failed_in_the_pre_stage` (warn: landed, named) and `a_failing_gate_in_the_pre_stage_pushes_nothing` (block: exit 1, nothing pushed, named). The one gap was the reader's: `failed` does not say it was a warn gate. `docs/configuration.md` now says so. No code change.
