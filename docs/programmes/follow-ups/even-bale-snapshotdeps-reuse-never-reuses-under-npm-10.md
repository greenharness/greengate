+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# snapshotDeps reuse never reuses under npm 10

## Question

With `greengate.snapshotDeps = reuse`, greengate never reuses `node_modules`
under npm 10, which Node 22 installs by default. npm 10's
`install --dry-run --json` prints counts (`added`, `removed`, `changed`)
without the `add`, `remove` and `change` lists that the reader needs, so the
reader throws. greengate falls back to `npm ci`, and the only reason given is
`could not read npm's output (node exited 1): Node.js v22.23.2`. Should
greengate read npm 10's counts, or ask for npm 11?

## Look at

- `NPM_DRY_RUN_SCRIPT` and `node_reads` in
  `crates/greengate-runtime/src/snapshot_prep.rs`.
- The `real_npm_*` tests in `crates/greengate/tests/it/snapshot_deps.rs`: with
  Node 22.23.2, four fail on npm 10.9.8 and all six pass on npm 11.6.2.
- The step `Install npm 11 (macOS)` in `.github/workflows/ci.yaml`, added in
  #872 because of this.

## Answer looks like

- Under npm 10, either a matching clone is reused, or the refusal says that
  npm 11 is needed and the documentation names that minimum.
- A test covers npm 10's output.
- If npm 10 is supported, the CI step that installs npm 11 is removed.
