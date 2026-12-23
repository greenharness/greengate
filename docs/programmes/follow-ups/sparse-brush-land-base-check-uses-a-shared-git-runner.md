+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Land base check uses a shared git runner

## Question

`land_base.rs` holds its own bounded git runner (`run_git_with`, twins for unix
and non-unix) beside the helpers in `git.rs` and `bounded_child.rs`. Move it
into the shared module (architect review of land-refuses-branch-behind-base,
Phase 2). When Phase 3 reworks the check, also type its fetch error and fold
`BaseFacts` and `Verdict` into one `BaseCheck` enum.

## Look at

- `crates/greengate-runtime/src/land_base.rs` (`run_git`, `run_git_with`,
  `fetch_base`, `BaseFacts`, `Verdict`)
- `crates/greengate-runtime/src/git.rs` and
  `crates/greengate-runtime/src/bounded_child.rs`
- `docs/plans/2026-12-18-land-refuses-branch-behind-base.md`, Phase 3

## Answer looks like

A merged greengate PR with one bounded git runner in the shared module. The
typed fetch error and the `BaseCheck` enum ride with Phase 3, or the same PR if
Phase 3 has been done or dropped by then.

## Done when

`land_base.rs` defines no git runner of its own, the fetch error is a type
rather than a `String`, `BaseCheck` replaces `BaseFacts` and `Verdict`, and the
`land_base` and land tests pass.
