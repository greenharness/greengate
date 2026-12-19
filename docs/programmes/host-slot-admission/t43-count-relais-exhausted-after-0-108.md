+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
due = "2026-12-18"
repos = ["relais"]
+++
# Count relais's exhausted admission waits a week after v0.108.0

## Question

[t40](t40-relais-cumulative-admission-budget.md) fixed a moving host-slot
line spending relais's whole admission budget (relais v0.108.0, #847;
installed here 2026-12-11 13:38Z). Seven days after that install, over
`~/.local/state/relais/runs/*/events.jsonl` files modified in those days,
take the runs whose `phase` `blocked` event has reason
`admission_wait_exhausted`, and count those that also carry a `decision`
event with `what = "admission_overrun"`. Target 0. A run that ends
`admission_wait_exhausted` there with host-slot waits only is a miss of the
fix. The baseline is small (2 exhausted in the 7 days to 2026-12-11, 1 with
an overrun), so a 0 is weak evidence: read each remaining exhausted run's
`waiting_for_slot` class (`heavy_local` is a real coordinator queue, not this
bug). The agent judges, on request.

## Look at

- t40's Resolution (the defect and the recipe).
- `~/.local/state/relais/runs/` and `relais --version` (0.108.0 or later).

## Answer looks like

The count beside the baseline, one line per remaining exhausted run with its
class, a verdict on the Destination's "a job never times out while the line
ahead of it is moving" for relais, and follow-ups filed for what is left.

## Resolution

gist: 1 exhausted run in the 7 days after the v0.108.0 install (2026-12-11 13:38Z to 2026-12-18 13:38Z), and it carries an overrun; the exhaustion was a 1800 s stall at the head, not a moving line spending the budget, so the fix holds.

Count: 1 `admission_wait_exhausted` run, 1 of them with an `admission_overrun` decision (target 0; baseline 2 exhausted, 1 with an overrun, in the 7 days to 2026-12-11). relais 0.115.0 is installed. Read from `phase` `blocked` events by their `at` time, not file mtimes. Of 804 run dirs, the exhausted ones around the window:

- `run-662d71cd648e8-1294`, 2026-12-17 19:01Z, class `host_slot` (216 waits, none `heavy_local`), 8 `admission_overrun` rows (241 s up to 2890 s past the budget, "charged to the total only"), then "the host slot line made no progress for 1800 s at position 0". The line moved for about 1.7 h without ending the run; only the 1800 s stall at the head ended it. That is the t33 stall rule working, not a miss of the t40 fix.
- Outside the window (before the install, 12-05 and 12-10): not counted.
- Outside the window (after it, 2026-12-19 00:13Z, four runs: `run-662f158cfe8ac-4e40`, `run-662f1447d6077-11877`, `run-662f143fe68ac-108eb`, `run-662ef4f0f06f7-13b91`): all four end "the host slot line could not be read 3 times in a row: No such file or directory (os error 2)". A new cause, the slot journal or line directory vanishing under live waiters at one instant. `/tmp/greenharness-slots-501` exists again now (mtime 04:02).

Verdict on "a job never times out while the line ahead of it is moving", for relais: holds. No run in the window ended with host-slot waits that were still moving; the one exhaustion followed a stalled head line. A 1 is a weak signal against a baseline of 2, and the literal target of 0 was missed only by a legitimate stall that also had earlier overruns. The 00:13Z ENOENT cluster is a separate defect (filed from this ticket's report).

decided-by: agent (ADR-0080)
