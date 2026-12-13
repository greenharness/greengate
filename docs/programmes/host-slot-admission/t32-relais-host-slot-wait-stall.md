+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["relais", "greengate"]
+++
# Does relais's host-slot wait still end on a 300 s stall?

## Question

[t21](t21-slot-run-waits-past-a-stall.md) took the stall window out of
`greengate slot run` (greengate 6.1.0): it waits to its `--max-wait`. relais
0.96.1 still ends its own host-slot wait on one: t27's probe run
run-6615b3d77a443-1201 ended `blocked (admission_wait_exhausted)`, "the host
slot line made no progress for 300 s at position 1", right after
`slot promote` moved it to index 0 of the queue. Should relais's host-slot
wait also run to its budget, as t21 decided for `slot run`? And is "position
1" relais counting from 1, or did the promoted job lose the head?
([t16](t16-coordinator-queue-moving-line.md) asks the same of the
coordinator queue, a different wait.)

## Look at

- relais `crates/relais/src/runner/launch.rs` (the `gate.admit` loop) and
  where relais 0.96.1 calls `greenharness_slots` with a stall window (crate
  5.5, `GREENHARNESS_SLOT_STALL_S`).
- The relais ledger for run-6615b3d77a443-1201 and
  `waits.jsonl` rows for id `4609-0` (2026-11-28 ~20:34–20:40 CET).
- t21's Resolution and ADR-0022 (amended 2026-11-28).

## Answer looks like

- How relais's host-slot wait ends today (code reference), how many relais
  runs blocked `admission_wait_exhausted` on a host-slot stall in the last 7
  days, and whether the line was moving.
- A decision: drop the stall for relais too (a build ticket), or keep it with
  the reason; and the meaning of "position 1".

## Resolution

Yes, relais 0.96.1 still ends its host-slot wait on a 300 s stall. **Decided:
drop the 300 s window for relais too and stall at `admission_wait_seconds`
(default 1800 s) instead**, built by
[t33](t33-relais-stall-at-admission-budget.md). "Position 1" is 0-based (the
second in line): the promoted job did not lose the head, and the stall was a
different lease of the same run, 45 min after the promote.

How the wait ends today (relais origin/main, `greenharness-slots` 5.5.0):

- `crates/relais/src/verify/heavy.rs:1590` builds
  `WaitBounds { window: Some(admission.stall_window), ceiling: Duration::MAX }`
  for `wait_in_line_paced`; the window is `stall_window()` in
  `runner/engine.rs:1095`, which reads `GREENHARNESS_SLOT_STALL_S` and falls
  back to `greenharness_slots::STALL` (300 s). A stall maps to
  `LeaseStop::SlotLine(Stalled)` and the run ends `blocked
  (admission_wait_exhausted)`, candidate kept.
- `admission_wait_seconds` does not bound this wait: `Bound::Stall` in
  `policy/budgets.rs:278-319` counts time past the budget as overrun, charged
  to `total_seconds` only. The stall is the only thing that ends the wait
  before `total_seconds`.
- The `gate.admit` loop in `runner/launch.rs:188-232` is the model-work path
  (the coordinator queue, ended by `admission_wait_seconds`): t16's wait, not
  this one.
- The crate's `WaitBounds.window` is an `Option`; `None` is what t21 gave
  `slot run`. No crate change is needed.

Counts (relais ledger, `transitions.reason = 'admission_wait_exhausted'`,
2026-11-21 to 11-28): 78 runs. 48 were the old 1800 s coordinator budget, all
before 11-26. 30 were host-slot stalls, all after ADR-0015's stall rule landed
(11-25 22:16): 5 / 13 / 2 / 10 on 11-25 / 26 / 27 / 28. At the stall, 20 of
30 were at position 0 (the head), 3 at 1, 5 at 2, 2 at 3.

Was the line moving? By the rule, no admission anywhere for 300 s before each
stall, but it moved soon after. `waits.jsonl` keeps only about 36 h (from
11-27 11:22), with 12 relais `deferred`/`stalled` rows. The next admission by
anyone after each one came 53, 65, 88, 192, 308, 495, 531, 550, 901, 997, 2229
and 2642 s later (median about 513 s; 8 of 12 under 10 min; the two long ones
overnight with 3 holders). That is t21's picture: a full line behind long
holders, not a wedged one. The probe run (pid 4609) stalled at 21:19:14 CET
behind a 628 s cargo `slot run` holder (21:10:14 to 21:20:42); the next
admission came 88 s after relais gave up.

Position and promote: `Queue.position` is documented "0 is the head"
(`greenharness-slots` `lib.rs:631`), and relais prints it unchanged. The
promoted lease `4609-0` (promoted 20:34:42) was admitted at 20:37:23 and
released at 20:37:29. The run's blocked transition is at 21:19:20 CET, on a
later lease of the same run with no promote. t27 read two waits of one pid as
one.

Why the window becomes `admission_wait_seconds` rather than `None`: relais has
a second budget, `total_seconds` (hours), so `None` would let a wedged line
hold a run for hours. 1800 s is the old coordinator budget, so a run still
gives up on a dead line. A 300 s window ends runs waiting at the head behind
long holders, against the Destination ("a job never times out while the line
ahead of it is moving"), and each one costs a `kind: verify` rerun at the back
of the line.

Not settled here: the journal cannot tie a stall to its lease (the
`deferred`/`stalled` row has no `id`), only by pid and time; and its ~36 h
retention means a 7-day count must come from the relais ledger. Both are
listed under Not yet specified in the map.
