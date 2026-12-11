---
status: done
branch: prog/host-slot-admission/t39-slot-run-moving-line-timeouts
repos: [greengate]
adrs: [ADR-0022]
ticket: greengate:host-slot-admission/t39-slot-run-moving-line-timeouts
plan-id: p-01M9JDX2QA2XPBBZV838N5QRJ5
---
# Slot run detached wait

## Review panel

📄 Full reviews: [`2026-12-11-slot-run-detach.reviews.md`](2026-12-11-slot-run-detach.reviews.md)

👉 **Decide:** none — approve if a detached worker with a log is the right answer for callers capped at 120 s.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (all sonnet).
**Changed by review:** Behaviour (log file, streams, exit marker, worker process), Verification.
**Verdicts:** 4 approve-with-changes (round 2); 8 carried into implementation; words 412 → 538 (×1.31, fixes to unverifiable statements).

## Picture

```
agent --detach--> worker (in line, keeps place)
  exit 0 + log path   |--> log: output, `slot run exited N`
                      `--> journal: timeout row carries why
```

The picture shows a caller handing its place in line to a detached worker.

## Goal

A caller that cannot wait past 120 s (the Bash tool) queues a command once with
`greengate slot run --detach`, keeps its place in line, and reads the outcome
from a log, instead of timing out at `--max-wait` and re-queueing at the back.
A wait-end row also says why the job was not admitted.

## Non-goals

- `--max-wait` stays a hard deadline for a foreground run (t11). No stall rule, no longer default.
- No change to the hook waits, relais, the cap or the load rule.
- No `why` on rows the hook writes (only `slot run`'s).

## Code review

- greengate: backend, lang:rust, unix, tui

## Behaviour

`slot run --detach [--weight N] [--max-wait S] -- cmd` (Unix; `--detach` with
`--now` exits 2) creates `<slots dir>/detached/<ts>-<pid>.log` (`create_new`,
mode 0600), starts a worker in its own process group with stdin on `/dev/null`,
stdout and stderr on the log and SIGHUP ignored (so its parent watch is off; the
command inherits the ignore, as under `nohup`), prints the log path alone on
stdout, the pid and a next step (`tail -f <log>`) on stderr, and exits 0. A
failure to create the log or spawn exits 74. The worker is `slot run` under a
small `sh` wrapper, so the log starts `slot run queued` and ends `slot run
exited <code>` for every exit (the 75 timeout included); the line is absent
while the run is live and after SIGKILL (`kill -0 <pid>` tells which). An
explicit `--max-wait` beats the 1800 s default given to a detached worker
(the t08 p95 of a full line's wait is under that). The worker keeps its place:
it is a normal waiter. A foreground timeout's message adds `rerun with: greengate slot
run --detach -- <cmd>`. A `timeout` row of `slot run` carries `"why"`, the last
poll's `WaitReason::describe` (`slots full 3/3`, `load …`, `ramp`, `2 ahead`),
absent when no poll decided one (`--max-wait 0`). Rows are additive and only
read by `waits.jsonl` readers that ignore unknown keys. `--help` names both and
the 1800 s default.

## Verification

- `crates/greengate/tests/it/slot_run.rs`: `--detach` exits 0, stdout is the log path; the log (polled, bounded) holds the command's output and ends `slot run exited 0`.
- Full line, `--detach --max-wait 1`: the log ends `exited 75`; the journal row carries `why`; a foreground timeout prints the rerun hint; `--detach --now` exits 2.
- Two detached runs behind a full line: the older is admitted first when a slot frees.
- Piloted after release: a recount of a workday, foreground `slot run` ceilings with a grant in the wait, target 0 once callers use `--detach`.

## Phases

- [x] Phase 1 — detach and why: `crates/greengate-runtime/src/slot_cmd.rs`, `crates/greenharness-slots/src/lib.rs`, `crates/greengate/src/main.rs`, `crates/greengate/tests/it/slot_run.rs`, `changes/slot-run-detach.md`

## Decision log

- 2026-12-11 — chosen: a detached wait (the ticket's first option). A stall rule or a longer default cannot help a foreground tool call killed at 120 s; a detached worker is not bound by it.
## Observed

- Run by name, the three new `slot_run` tests pass: `a_detached_run_logs_the_command_and_its_exit` (log: `queued, pid`, the argument `a b'c`, `exited 3`), `a_detached_timeout_logs_75_and_the_row_carries_why` (`exited 75`, row `why` `slots full 1/1`, no hint in a worker's log, `--now` and `--on-timeout run` exit 2), `detached_runs_keep_their_order_and_a_kill_leaves_the_line` (two queued workers run in order, a third killed with TERM ends `exited 143`). The foreground timeout test asserts the `rerun with:` hint. Run as `cargo test --test it -- detach slot_run`: 98 passed.

## Implementation review

- implementation-review: round 1 rework (plan record, same-line reason, hint, recount ticket) fixed; delta approve-with-changes (writeln reason on its line, test-run wording, env doc) fixed.
- backend, lang:rust, unix, tui: round 1 approve-with-changes fixed; delta approve or low only. Kept: SIGKILL of the worker leaves no exit line (`deliberate: kill <pid> cancels`); `<cmd>` placeholder in the hint (`deliberate: the label is lossy`).

<!-- panel: repos=greengate reviewers=backend,language,tui,unix body-sha=7372f13a8e5d -->
