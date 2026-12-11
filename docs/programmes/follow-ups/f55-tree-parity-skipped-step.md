+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: tree-parity also compares a step skipped on a built-in test gate with the blocking `pre-commit` declaration the gate defers to, and warns on a difference.

Yes. `builtin_drift` now reads the manifest and, for each step skipped on
a built-in test gate, finds the declaration `pair_verdict` defers to: the
first `pre-commit` runnable line named after the gate (for the npm gate,
after the script the step runs) whose declared severity blocks. The step's
command must equal it token for token, `-q`/`-v` aside. A piped step, a
`files` declaration, and a step whose words carry shell syntax differ. A
difference is one more warning naming the declaration's line and both
commands, on stderr, exit code unchanged. Config overrides and `skip`
lines are not read, since `amont run --stamp` stamps through a skip.

The failing case was greenbelay t27's shape (declaration
`cargo test --workspace --locked`, step `cargo test --workspace --all-features`):
silent before, one warning after. Unit tests hold it, and a pilot on
greenbelay at 8b55e695 prints exactly one new warning. greenbelay's
declaration still adds `--locked` to what its CI step runs, which is filed
as a follow-up there.

Plan: `docs/plans/2026-12-11-tree-parity-skipped-step-declaration.md`.
