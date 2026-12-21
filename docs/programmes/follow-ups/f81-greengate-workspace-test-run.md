+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Run the full greengate workspace test suite after the marked-block change

## Question

f346 (greengate#805) ran `cargo test -p greengate --test it ci_` (69 passed) and the runtime `ci_snippets` tests (9 passed). Its full workspace run did not finish within the tool's time limit, so it was not completed. The f346 plan's Verification names that run.

## Look at

- The f346 plan's Verification section, in the greengate repository's `docs/plans/`.
- Greengate's `Makefile` or CI workflow for the workspace test command.

## Answer looks like

The full greengate workspace test run finishes with its conclusion read explicitly (passed or failed, with the failing test names if any), run in the background with a long timeout, on the merged `main` at or after `ea547f2`.

## Resolution

gist: the full workspace run on `3c8e0e7d2` (after `ea547f2`) failed only under load: 1034 of 1040 `it` tests passed; the 6 that failed pass alone.

`cargo test --workspace --no-fail-fast` ran on `3c8e0e7d2` in a fresh worktree, in the background, at a load average of about 350 (exit 101; the `it` binary alone took 1581 s). Every other binary passed: unit tests, `timing`, `greengate-fleet`, the runtime and quiet crates.

- `it`: 1034 passed, 6 failed, all `slot_run::`: `a_run_ends_with_its_parent_while_it_holds`, `a_run_with_a_dead_stderr_still_frees_its_slot`, `a_signalled_run_stops_its_command_and_frees_its_place`, `a_signal_while_queued_exits_130_or_143_with_the_rerun_line`, `a_waiting_run_leaves_the_line_with_its_parent`, `sigint_after_admission_is_not_a_stopped_wait`. The output shows a queue line ("slots full 1/1 · 1 waiting") where the test expected an admitted run.
- Rerun alone, `cargo test -p greengate --test it -- slot_run::`: 35 passed, 0 failed.
- Two `bin t` failures (`assertion failed: false`) are fixture projects that `it` tests build on purpose to check the gates ("Push aborted" in their output); they are not workspace tests.

Nothing here points at the marked-block change (f346): the failing tests are in the slot queue, and they pass at lower load. Not proven to be flakes of f08/f15's kind, only the same shape.
