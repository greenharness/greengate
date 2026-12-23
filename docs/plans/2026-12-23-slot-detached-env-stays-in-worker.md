---
status: done
branch: prog/follow-ups/f95-slot-detached-env-leaks-to-command
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f95-slot-detached-env-leaks-to-command
plan-id: p-01MAG5PXDSV448B4MKH6N7MQ8H
---
# f95: the detached marker stays in the worker

## Review panel

👉 **Decide:** none — approve if dropping the marker at `spawn` is the right seam.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
📄 Full reviews: `2026-12-23-slot-detached-env-stays-in-worker.reviews.md`.
**Changed by review:** the nested `--wait` above 570 s refusal is stated; a direct `marker=` probe; the test asserts the tagged line and exit 75.
**Verdicts:** round 1: 4 approve-with-changes; round 2: 4 approve; codex approve; 0 carried; words 637 → 780 (×1.22); remove 0, merge 0.

## Picture

```
today:  slot run --detach
          └─ worker: greengate slot run     DETACHED=1 (set by detach)
               └─ spawn(command)            inherits DETACHED=1
                    └─ nested slot run      own queue, reads DETACHED:
                                            takes the stall window

after:  spawn(command) drops DETACHED; only the worker keeps it
```

DETACHED is `GREENGATE_SLOT_DETACHED`. Today the marker reaches every
process under the worker; after the change it stops at the worker.

## Goal

Ticket f95: the command a detached `slot run` worker runs does not see `GREENGATE_SLOT_DETACHED`, so a nested `slot run` that queues on its own (no held marker, as the `it` tests run it) keeps its foreground `--wait` and has no stall window. The three `slot_run::` tests f91 saw fail pass when the suite runs under `greengate slot run --detach`.

## Findings (2026-12-23, `e3c8715e1`)

- `detach` (`crates/greengate-runtime/src/slot_cmd.rs`) starts the worker with `.env(DETACHED_ENV, "1")`; `Caller::here` reads it. The worker then runs its command through `spawn`, which builds a `Command` from the worker's own environment and never removes the variable. The doc comment on `DETACHED_ENV` says so: "The wrapped command and any nested `slot run` inherit it."
- A nested `slot run` under a held marker inherits the slot and never waits, but the foreground `--wait` cap (570 s) is checked before the nested test, against `Caller`. For the stall window, the leak matters for a nested run that queues on its own: the `it` tests' `configure` removes `GREENHARNESS_HOST_SLOT`, so each test's `slot run` queues and reads `Caller::here` as a detached worker.
- The only other reader of the variable is the same `Caller` (the "or detached" advice and the rerun line), which belongs to the worker and its log, not to its command.

## Phases

- **Phase 1**, one PR:
  - `spawn` in `slot_cmd.rs` calls `cmd.env_remove(DETACHED_ENV)`. Every path that runs the command comes through `spawn` (queued, `--now`, nested, slots off). The worker keeps the variable: `detach` still sets it on the worker's `sh`. The `DETACHED_ENV` doc comment says the command does not inherit it.
  - `configure` in `crates/greengate/tests/it/slot_run.rs` also removes `GREENGATE_SLOT_DETACHED`, beside `GREENHARNESS_HOST_SLOT`, so a launcher that sets it by hand does not change what the tests see.
  - Regression test `a_detached_workers_command_does_not_see_the_marker` in `slot_run.rs`: a detached worker, with `GREENHARNESS_SLOT_STALL_S=1`, runs `sh -c` that prints `marker=${GREENGATE_SLOT_DETACHED-unset}` and then runs `env -u GREENHARNESS_HOST_SLOT "$0" slot run --max-wait 4 -- true`, the binary path passed as a positional argument, never spliced into the script. The nested run queues behind its own worker, which holds the only slot. The log must show `marker=unset`, end `slot run exited 75` (the nested run's code passed through), and show the nested run's `no host slot within --wait 4s`, and no `no progress in the host slot line`. Without the fix the nested run ends on the 1 s stall instead.
  - A changelog fragment (`amont changelog new`): a command run by `slot run --detach` no longer sees `GREENGATE_SLOT_DETACHED`, so a `slot run` inside it follows the foreground rules (`--wait` above 570 s exits 2).

## Non-goals

- No change to the stall rule, `wait_bounds`, `DETACHED_MAX_WAIT` or the held-marker inheritance.
- No new variable for "under a detached worker": nothing needs to know it.

## Code review
- greengate: backend, lang:rust, unix (tui left out: no output line changes)

## Behaviour

A command started by `greengate slot run --detach -- <cmd>` no longer sees `GREENGATE_SLOT_DETACHED`. A `slot run` it starts that queues on its own waits as a foreground run: to its `--wait`, with no stall window, and it may print the "or detached" advice. The foreground cap applies to it too: a `--wait` above 570 s, accepted there before, now exits 2 (`use --wait 570 or --detach`), even when the nested run inherits the held slot. decided-by: agent (ADR-0080): this is ADR-0028's foreground contract, and the refusal names both ways out.

## Verification

- Before the fix, `GREENGATE_SLOT_DETACHED=1 cargo test -p greengate --test it -- slot_run::` fails the three tests f91 names (observed in f91; re-run here).
- After: the same command passes them, since `configure` removes the variable.
- The new test passes; with the `env_remove` in `spawn` taken out, it fails on the stall line.
- `greengate slot run --detach -- cargo test -p greengate --test it -- slot_run::` with the built binary: the log ends `slot run exited 0`.
- With the built binary, `greengate slot run --detach -- sh -c 'echo "marker=${GREENGATE_SLOT_DETACHED-unset}"'`: the log holds `marker=unset` and ends `slot run exited 0`. This checks `env_remove` itself; the suite run above also passes through `configure` alone.
- `cargo test -p greengate-runtime slot_cmd`, `cargo fmt --check`, `cargo clippy -p greengate -p greengate-runtime --all-targets`: exit 0.

## Verification results

Load 450 to 500 throughout; the host slot line was stalled (17 ahead, the head holding 57 min), so each run was `greengate slot run --now`.

- Before (both edits reverted, `GREENGATE_SLOT_DETACHED=1`): expected f91's three to fail; got 33 of 37 passed, failed `a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall`, `a_timed_out_wait_exits_75_without_running_anything`, `the_cap_has_one_flag_an_alias_and_a_limit` and the new test.
- After, same command: 37 of 37 passed.
- New test with only the `spawn` `env_remove` taken out: failed, log `marker=1` then `no progress in the host slot line for 1s`; restored, it passes.
- Suite under a detached worker of the built binary (`./target/debug/greengate slot run --detach -- cargo test -p greengate --test it -- slot_run::`, a scratch one-slot queue): 37 passed, log ends `slot run exited 0`.
- Direct probe, built binary: `marker=unset`, `slot run exited 0`. A first probe read `marker=1` from a binary still built from the reverted source; rebuilt, it read `unset`.
- `cargo fmt --check`, `cargo clippy -p greengate -p greengate-runtime --all-targets -- -D warnings`: exit 0; `cargo test -p greengate-runtime slot_cmd`: 26 passed.

## Implementation review

- implementation-review (opus): approve, no findings; suggested probe run (below); 87k, 49 s.
- code-review backend (sonnet): approve, no findings; 54k, 33 s.
- code-review lang:rust (sonnet): approve, no findings; watch the new test's 4 s wait on loaded CI; 42k, 16 s.
- code-review unix (sonnet): approve, no findings; 53k, 28 s.
- Probe after review: `slot run --detach -- <built greengate> slot run --wait 600 -- true` logs `--wait 600 exceeds 570`, `use --wait 570 or --detach`, ends `slot run exited 2`.

## Decision log

- The nested `--wait` above 570 s refusal is kept: ADR-0028's foreground contract, decided-by: agent (ADR-0080).
- Every test run used `slot run --now`: the host slot line stood still behind a 57 min holder at load 500.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=b332ca9a112c -->
