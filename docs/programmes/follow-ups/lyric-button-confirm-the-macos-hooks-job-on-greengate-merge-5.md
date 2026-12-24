+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: `hooks (macos-latest)` passes on `557a6d461`: the first attempt never got a runner, the rerun is green.

- Conclusion on `557a6d461`: `success`, 2026-12-24 05:29 to 05:43 UTC, attempt 2 of [CI run 51409968479](https://github.com/greenharness/greengate/actions/runs/51409968479/job/159212647161). The job checked out `557a6d46196a`.
- Attempt 1 was `cancelled` on 2026-12-23: "The job was not acquired by Runner of type hosted even after multiple attempts". No step ran, so it was no test failure.
- `make test` ran the integration suite with 1086 passed and 0 failed, the `land_detach` tests included, among them the five `a_tag_line_…_is_refused` cases; the `TagLine` unit tests (`land_base::tests::tag_line_*`) pass too. The `test t ... FAILED` lines in the log come from fixture crates that are meant to fail.
- The next merge, `8e5136928`, adds only programme docs, and its `hooks (macos-latest)` and `load (macos-latest)` both pass (run 51416235964).
- `load (macos-latest)` on `557a6d461` itself was cancelled again on attempt 2, so that run still reads `cancelled` as a whole; the pass on `8e5136928` covers the same code.
- No failure, so no ticket is filed.
