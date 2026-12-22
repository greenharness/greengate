+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Six `slot_run::` tests fail in the full workspace run at load ~350 and pass alone

## Question

f81 (greengate#815) ran `cargo test --workspace --no-fail-fast` on `3c8e0e7d2` at a load average of about 350. Exit 101. The `it` binary failed 6 of 1040 tests, all in `slot_run::`: `a_run_ends_with_its_parent_while_it_holds`, `a_run_with_a_dead_stderr_still_frees_its_slot`, `a_signalled_run_stops_its_command_and_frees_its_place`, `a_signal_while_queued_exits_130_or_143_with_the_rerun_line`, `a_waiting_run_leaves_the_line_with_its_parent` and `sigint_after_admission_is_not_a_stopped_wait`. Each showed a "slots full 1/1 · 1 waiting" queue line where the test expected an admitted run. `cargo test -p greengate --test it -- slot_run::` passed 35 of 35 when rerun alone. Is this the same load flake as f08, f09 and f15, or a real defect in the slot queue under contention? Nothing in the run ties it to the f346 marked-block change.

## Look at

- The `slot_run` integration tests in the greengate crate's `tests/it/` (their admission waits and bounds), and how f09 and f15 changed the same kind of wait.
- The f81 Resolution (the full-run output and the load figure) for the exact failing assertion text.

## Answer looks like

A verdict per test, with evidence: either reproduced under induced load (run the `slot_run::` group in a loop while the machine is loaded, and record which fail and what the queue line shows), with the fix a bounded wait like f09's, or a reproduced product fault in the slot queue, named with its failing sequence.

## Done when

Each of the six has a recorded verdict. Flakes are fixed by a test-side bound, or the product fault has its own ticket. The verdict is recorded in this ticket's Resolution.
