+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["relais"]
+++
# A relais waiter killed in line leaves an end row in `waits.jsonl`

## Question

relais has no SIGINT/SIGTERM handler, so a run killed while it waits in the
host-slot line leaves a wait in `waits.jsonl` with no end row (no `admitted`,
`deferred` or `stalled`). With t33's 1800 s window, waits are longer and a kill
in line is likelier, and the Destination's workday count reads `waits.jsonl`.
Should relais write an end row (for example `cancelled`) when it is killed or
cancelled in line, and what does the crate already offer for that?

## Look at

- relais `crates/relais/src/verify/heavy.rs` (the `wait_in_line_paced` call
  and its `LeaseStop` mapping) and how a run's cancel reaches the wait.
- `greenharness-slots` (amont `crates/greenharness-slots/src/lib.rs`): the
  journal's outcomes, and whether a waiter's drop writes anything.
- `waits.jsonl` rows for relais pids with a wait start and no end.

## Answer looks like

- How many relais waits in the journal have no end row, and what ended them.
- A decision: write an end row on cancel/kill (a relais or crate change, with
  the signal handling it needs), or have the counts read an unclosed wait as a
  kill, with the reason.

## Resolution

**Decided: evidence only, no code change.** Count a killed relais waiter from
the relais run events, not from `waits.jsonl`. relais gets no signal handler
for now.

The ticket's premise does not hold: `waits.jsonl` has no start row. The crate
writes one line when a wait ends (`record_wait_named`: `admitted`, `deferred`
with `end`, `timeout`, `handed`, and so on) and one `released` line when a
lease drops. So a killed waiter does not leave an unclosed wait. It leaves no
row at all. Its ticket lock is freed by the kernel, and the next poller's
`live_tickets` (`greenharness-slots/src/lib.rs:1568`) deletes the ticket
without writing anything. A count over `waits.jsonl` therefore cannot read an
unclosed wait as a kill, because there is none to read.

How each end of a relais host-slot wait is written today
(`crates/relais/src/verify/heavy.rs`, `slots::take`, 1579-1723):

- admitted: `admitted`; a later drop of the lease writes `released`
  (`KeptSlot` for a setup).
- stall, ceiling, unreadable queue: `deferred` with `end` `stalled`,
  `ceiling` or `io_error`.
- spent budget (`LeaseStop::Exhausted`): `deferred`, `end` `ceiling`.
- **a cancel** through the coordinator (the run's `cancel` flag, set by the
  launch heartbeat or the engine's cancel watch, read by `Queue::wait`):
  `deferred` with **no `end`** (`end_of` returns `None` for every stop but
  `Exhausted`). A count must read `tool=relais, outcome=deferred` without
  `end` as a cancel, not as a deferral.
- SIGTERM, SIGINT or SIGKILL of the runner: nothing. relais installs no
  handler (the `deliberate` note at `heavy.rs:698-702`).

Counts:

- `waits.jsonl` (2026-11-27 11:22 to 11-29 01:37, 1154 rows): relais wrote
  47 `admitted`, 47 `released` (every admitted pid released, so no killed
  holder) and 12 `deferred`/`stalled`, with 0 cancels (`deferred` without
  `end`).
- relais run events (`~/.local/state/relais/runs/*/events.jsonl`, since
  2026-11-22): 84 runs waited for a host slot. The event after the last
  `waiting_for_slot` (`class` `host_slot`) was `admission_queue_ended` 59
  times, `check_started` 22, `admission_overrun` 2 and `waiting_for_disk`
  once. In all 648 runs that ever waited, no run's last event is a slot wait.
  **0 relais waiters were killed in line.**
- Blind window: the first `waiting_for_slot` comes at `waited_s` 30 (the
  minimum over the 84). A kill in the first 30 s of a wait is not seen by
  this check.

Why no signal handler:

- SIGKILL cannot be caught, so a handler never closes every kill.
- A clean SIGTERM or SIGINT path means unwinding the run so the guards drop.
  That is the `holds-until` condition of the `heavy.rs:698` note, which stays
  valid. A handler that only writes a row would leave the rest of the run
  (worktree, coordinator lease, ledger) as it is today.
- There is no observed need: 0 kills in 7 days.

Caveat: this evidence comes from the 300 s stall regime (relais 0.96.1).
t33's 1800 s window, which motivated the ticket, is unreleased. The kill check
above should run again in t34's count after that release.

Follow-ups (for the driver):

- t34: rerun the events-based kill check (a run whose last event is a
  host-slot `waiting_for_slot`) next to its `waits.jsonl` count.
- If kills appear: an `abandoned` row written by the crate in `live_tickets`
  when it removes a dead waiter's ticket. That covers SIGKILL for both tools.
  The row is written by another pid, and only when `remove_file` succeeds, so
  racing pollers do not duplicate it. It takes its identity from the ticket
  name (pid-seq) and `waited_ms` from the ticket's mtime. This is amont crate
  work, outside this ticket's `repos`.
- Outside t35: greengate shows 252 `admitted` and 42 `handed` against 245
  `released` in the same window. Some of those may be killed holders, or
  holders still running at the end of the window; not counted here.
