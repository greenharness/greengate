+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Confirm the macOS hooks job on greengate merge 557a6d461

## Question

PR #859 (fast-ocean) merged as `557a6d461` without its two macOS jobs on the final commit: GitHub cancelled both before a runner was acquired. `load (macos-latest)` passed on an earlier push of the same change; `hooks (macos-latest)` never ran on any push. Does the `hooks (macos-latest)` job pass on `557a6d461`, or on a rerun of it?

## Look at

- The CI runs for `557a6d461` on greenharness/greengate (`gh run list --commit 557a6d461`, read each run's `conclusion` explicitly).
- `crates/greengate/tests/it/land_detach.rs` and the `TagLine` tests in `crates/greengate-runtime/src/land.rs`, the code the job would exercise on macOS.

## Answer looks like

Either the `hooks (macos-latest)` job passes on `557a6d461`, or a failure is named with its step and a ticket is filed for it.

## Done when

The `hooks (macos-latest)` conclusion for `557a6d461` is recorded in this ticket's Resolution, and any failure has its own ticket.
