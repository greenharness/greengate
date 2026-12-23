+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Ship code gets typed errors and a split

## Question

`greengate ship` left a behaviour-neutral refactor behind (a review deferral of
2026-12-12, from the rust language and architect seats). Give it typed errors
(`GatewayError`, `LiveFfError`, `OptionsError`), a `ShipStatus` enum with
`exit()`, and split `ship_run.rs` so that `CliGateway` and `fast_forward` leave
the file that holds the flow, with `Gateway::fast_forward` as the one seam.

Ceiling: this must land before bot mode (`greengate.ship.mode`) adds a second
`fast_forward` caller.

## Look at

- `crates/greengate-runtime/src/ship_run.rs` (the `Gateway` trait, `CliGateway`,
  `fast_forward`)
- `crates/greengate-runtime/src/live_ff.rs` (`fast_forward_live`)
- `docs/plans/2026-12-12-greengate-ship-wait-checks-merge.md`, "Implementation
  review" and the deliberate entry that names the ceiling

## Answer looks like

A merged greengate PR with no behaviour change: the three error types, the
`ShipStatus` enum, and `CliGateway` and `fast_forward` outside the flow file,
reached through `Gateway::fast_forward`.

## Done when

The existing `ship` tests pass unchanged in what they assert, and the flow file
no longer defines `CliGateway` or `fast_forward`.

## Handoff

2026-12-23, held: relais run `run-6634a393d0190-546c` ended `interrupted`.
Another session (the homelab offload one) marked it so by mistake during a disk
cleanup while it was still verifying, as that session reported.

- Plan: `docs/plans/2026-12-23-ship-typed-errors-and-split.md`, panel passed.
- Code: commit `a75a3c51e` holds the run's candidate, complete as the worker
  left it. The run's `cargo fmt` and `clippy` checks had passed; its
  `cargo test` checks never ran, and nobody has read the diff yet.
- Next: verify it (a relais `verify` run naming `candidate {run}` above, or the
  repository's checks on this branch), then the plan's Verification section,
  implementation review, push, merge. Do not redo the implementation.
- The host slot queue was hours long that day.
