- **`greengate test-selected`, Maintenance's test gate (ADR-0094).** Declared
  as `pre-commit test-selected … greengate test-selected rust -- <full suite>`,
  it runs only the tests a change covers: Rust by module path with
  `cargo nextest`, vitest through `vitest related`. When it cannot map a
  change (a `src/` file an integration test may reach, a file outside every
  module, an empty vitest selection) it refuses with a request, and the
  pushing agent answers in `.greengate/test-selection.md`, bound to the gated
  tree; the gate runs the union. `--full`, `GREENGATE_SELECTION=full` or
  `git config greengate.selection full` run the full suite. Its pass is
  stamped as `test-selected`, never as the full suite, so CI still runs it.
  Every declared command now also receives `GREENGATE_WORKTREE` and, at
  pre-push, `GREENGATE_PUSHED_COMMIT`.
