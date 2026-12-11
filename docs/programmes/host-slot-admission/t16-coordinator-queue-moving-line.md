+++
type = "task"
mode = "afk"
status = "closed"
due = "2026-12-02"
blocked_by = ["t11-build-admission-and-waits"]
repos = ["relais"]
+++
# relais's coordinator queue: does a moving line still time out?

## Question

t11 applies the stall rule to relais's host-slot wait only. relais's
coordinator queue for model work (`runner/launch.rs:133`, and `heavy.rs:779`
for a heavy command's coordinator lease) also charges
`admission_wait_seconds`, and it still ends a wait when that budget is spent,
even while the line is moving. That queue writes no `waits.jsonl` line.

Two questions. First, do runs end `admission_wait_exhausted` in the
coordinator queue while other dispatches are being granted? Second, if they
do, should that queue take the same stall rule?

## Look at

- `crates/relais/src/runner/launch.rs` (the `gate.admit` loop) and
  `crates/relais/src/verify/heavy.rs` (`Queue::charging`, the coordinator
  lease).
- The relais ledger: runs blocked `admission_wait_exhausted`, and whether
  their last event names the coordinator queue or the host slot
  (`admission_queue_ended`, "still queued at position N").
- relais's own record, `execution.resource-budgets`, as t11's Phase 5
  amends it.

## Answer looks like

A count, over 7 days after the relais t11 release, of coordinator-queue
exhaustions during which a grant happened, with the rule to apply. That is
either the crate's `Stall` on the coordinator's position and grants, or
"no change", with the reason.

## Resolution

gist: no change; the one moving-line exhaustion is the cumulative host-slot budget, filed as a follow-up.

Counted 2026-12-11 over `transitions` (`admission_wait_exhausted`, 2026-11-30
on): 2 on 11-30, 2 on 12-01, 1 on 12-02, 1 on 12-05, 1 on 12-10. After the
t11 release (7 days, 12-04 on): 2. Neither is the coordinator queue: both
carry `waiting_for_slot` class `host_slot` events.
- 12-10 `run-66245057471a5-7c68`: "no progress for 1800 s at position 1"; the
  last admission before it was 1821 s earlier, all three slots held by long
  jobs. A real stall, not a moving line.
- 12-05 `run-661e815b8df8c-1329d`: "queued for a lease for 1800 s, the whole
  admission wait budget". The run waited through many checks (118
  `waiting_for_slot` events, position moving 2, 0, 2, 1, 0, with admissions
  around it), and the 1800 s is cumulative across them. That is the moving
  line ending a run on the budget the stall rule was meant to lift.
Verdict: the coordinator queue shows no exhaustion with grants, so no change
there. The 12-05 case is a new question: should the budget count only time
not moving, across a run's waits? Filed as a follow-up in the inbox.
