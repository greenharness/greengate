+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: no product fault: five of the six failed because f81 ran the suite under `nohup … &`, which hands the tests an ignored SIGHUP and SIGINT; the sixth passed a 10 s wait, load inferred and not reproduced. All six are fixed or bounded in the tests.

f81 started the run as `(nohup cargo test --workspace --no-fail-fast > /tmp/f81-test.log 2>&1; …) &` (its session transcript). `slot run` turns its parent watch off when SIGHUP is ignored and leaves an ignored SIGINT ignored, both by design. The messages below are from `/tmp/f81-test.log`, which a reboot empties, so they are quoted here. The queue line the question reports is one assertion's output (the queued-signal test), not all six.

| Test | f81 message | Verdict | Evidence |
|---|---|---|---|
| `a_run_ends_with_its_parent_while_it_holds` | `not within 10 s: the run and its command are gone` | inherited SIGHUP | red under `trap '' HUP INT` |
| `a_run_with_a_dead_stderr_still_frees_its_slot` | `not within 10 s: the run and its command are gone` | inherited SIGHUP | red under `trap '' HUP INT` |
| `a_waiting_run_leaves_the_line_with_its_parent` | `not within 10 s: the waiter left the line` | inherited SIGHUP | red under `trap '' HUP INT` |
| `a_signal_while_queued_exits_130_or_143_with_the_rerun_line` | exit assertion, output `(slots full 1/1) · 1 waiting` | inherited SIGINT | red under `trap '' HUP INT` |
| `sigint_after_admission_is_not_a_stopped_wait` | `left: None`, `right: Some(2)` | inherited SIGINT | red under `trap '' HUP INT` |
| `a_signalled_run_stops_its_command_and_frees_its_place` | `not within 10 s: the slot is held` | load, inferred and not reproduced | passed under `trap '' HUP INT`, and 40 runs under 200 `yes` processes (load 190 to 418) |

With the two signals ignored, `slot_run::` failed 5 of 35; without, it passed 35 of 35 at load 640 and the whole `it` binary passed 1054 of 1054 at load 600.

The fix, test-only (`crates/greengate/tests/it/slot_run.rs`): each child gets SIGHUP and SIGINT at their default, with `a_configured_child_gets_default_signals` to hold that; the 10 s helper now waits 30 s, the bound `until_held` already gives (the slowest of 155 such waits over 5 full-suite runs, 1056 of 1056 passing at load up to 360, took 1.6 s); and the queued-signal test holds the slot until released instead of for `sleep 6`. Plan: `docs/plans/2026-12-22-slot-run-tests-own-signals.md`.
