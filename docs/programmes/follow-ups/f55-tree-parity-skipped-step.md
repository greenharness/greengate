+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
+++
# tree-parity misses a skipped step's pre-commit declaration

## Question

tree-parity compares a CI step that is skipped with the built-in gate only,
not with the pre-commit declaration whose stamps the gate defers to, so the
two can drift with nothing to show it (seen in greenbelay t27, 2026-12-08).
Should tree-parity also compare the declaration?

## Look at

- greengate's tree-parity check and how it maps a skipped CI step to a gate.
- greenbelay's programme ticket t27, where the drift was seen.

## Answer looks like

A failing case that shows the drift, the fix in tree-parity, and a test that
holds it.
