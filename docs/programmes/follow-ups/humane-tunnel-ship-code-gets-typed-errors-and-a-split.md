+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: `ship` has `GatewayError`, `LiveFfError`, `OptionsError` and a `ShipStatus` enum; `CliGateway` and the live fast-forward live in `ship_gateway.rs`, reached through `Gateway::fast_forward`. No behaviour change.

- `ship_run.rs` keeps the flow, the `Gateway` trait, `GatewayError` and
  `ShipStatus`; `ship_gateway.rs` holds what spawns `gh`, `curl` and `git`.
- `ship_command.rs` builds the gateway and calls the flow, so `ship_run.rs`
  depends on neither file.
- Bot mode's second caller asks `Gateway::fast_forward`, not `live_ff`.
- `ci wait` keeps its own, wider not-found rule, read from the error's text.
- Plan and checks: `docs/plans/2026-12-23-ship-typed-errors-and-split.md`.
