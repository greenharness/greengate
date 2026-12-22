+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# `GREENGATE_SLOT_DETACHED` leaks from a detached `slot run` worker into its command

## Question

f91 ran the full `cargo test -p greengate-runtime -p greengate` under `greengate slot run --detach`. Three `slot_run::` integration tests failed: `a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall`, `a_timed_out_wait_exits_75_without_running_anything` and `the_cap_has_one_flag_an_alias_and_a_limit`. They fail again when `GREENGATE_SLOT_DETACHED=1` is set by hand, and pass without it. The detached worker seems to pass the variable on to the command it runs. A nested `greengate slot run` then treats itself as a detached worker, drops its own `--wait` limit for the worker's stall window, and gives up on a stalled line. Does the worker export the variable to its child? If so, the command should not see it.

## Look at

- `DETACHED_ENV` and `wait_bounds` in `crates/greengate-runtime/src/slot_cmd.rs`, and where the worker spawns its command.
- `configure` in `crates/greengate/tests/it/slot_run.rs`, which does not clear the variable.
- f70's Resolution, which gave a detached worker its stall window.

## Answer looks like

The spawn site that hands the variable to the command, a fix that removes it from the command's environment and keeps it for the worker, and a regression test in which a detached worker runs a nested `slot run` that keeps its own limit.

## Done when

The command a detached worker runs does not see `GREENGATE_SLOT_DETACHED`, and the three tests pass when the suite runs under `greengate slot run --detach`.
