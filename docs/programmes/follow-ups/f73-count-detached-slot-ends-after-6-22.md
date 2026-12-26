+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
due = "2026-12-26"
+++
# Count detached slot-run ends a week after 6.22.0

## Question

f70 made a detached `slot run` worker end on a stalled line (300 s with no admission and no position change) or at a 3600 s safety bound, where it was a fixed 1800 s. In the week after greengate 6.22.0 (2026-12-19), how many detached rows in `waits.jsonl` ended `"stalled"`, how many `"ceiling"`, and how often did the same session rerun a stalled worker (the t21 pattern)? Keep if few workers end `"ceiling"` and reruns after `"stalled"` are rare; otherwise file a ticket naming the window or the ceiling to change.

## Look at

- `f70-detached-slot-run-ends-on-stall.md`, its Resolution (the `end` values, `GREENHARNESS_SLOT_STALL_S`).
- `~/.local/state/greenharness-slots/waits.jsonl`, rows from 2026-12-19 on.
- host-slot-admission t21 and t41.

## Answer looks like

Counts of detached rows by `end` with the command that produced them, the rerun count, and a verdict: keep, or a fix ticket.

## Resolution

gist: change the window: 85 detached waits ended `stalled`, none at the 3600 s bound, and 71 of the 85 were followed by another `slot run` from the same session within 30 min; recommends 300 s -> 900 s.

Measured 2026-12-26 04:08 on `waits.jsonl`, from 2026-12-19 11:05 (the 6.22.0 release commit) to 2026-12-26 04:08 CET. Only a detached worker has a stall window, so every `slot run` row with `"end":"stalled"` is a detached one.

```sh
jq -r 'select(.tool=="greengate slot run" and .at_ms>=1797674705000 and .outcome=="timeout")
  | [.end, (.waited_ms>=3590000)] | @tsv' ~/.local/state/greenharness-slots/waits.jsonl | sort | uniq -c
```

| | count |
|---|---|
| detached waits ended `stalled` | 85, in 43 sessions (69 up to 12-23, 16 from 12-24) |
| ended at the default 3600 s bound | 0 (longest timed-out wait: 1656 s) |
| `slot run` rows with `ceiling`, any `--wait` | 187, all at a shorter `--wait` |
| followed by a same-session `slot run` within 30 min | 71 of 85 (14 of the 16 from 12-24) |
| of those, with another `stalled` end in the 30 min | 31 |

- **What the 187 `ceiling` rows are.** A row does not say whether its run was detached, so a detached run given a short `--wait` cannot be told apart in the journal. The worker logs (`/tmp/greenharness-slots-501/detached/`) can tell, but a reboot on 12-23 17:21 emptied them. The 74 workers logged since then: 20 exited 75, all `stalled`, none `ceiling`; 53 were admitted or orphaned with an exit line, 1 has no exit line.
- **What "followed" means.** A `slot run` row of the same session whose wait starts within 30 min of the stall. The journal has no command for a wait that ended, so some of the 71 may be a different command. In the same repository it is 67; the first of these was `stalled` 24 times, `now` 21 (the queue skipped), `ceiling` 11, `admitted` 10, `orphaned` 1.
- **The bound fits.** No worker reached 3600 s. The longest admitted waits were 2086 to 2353 s (5 over 1800 s), which the old 1800 s would have ended for a detached worker.
- **The window is too short.** At a stall the last admission was 300 s old, by the rule, and the host admitted somebody within the next 300 s in 47 of 85 cases and within 600 s in 71. The line was slow, not wedged. The median load at the stall was 262 (336 up to 12-23, 14 from 12-24), so the busy days explain most of the count but not the reruns.

Replaying each of the 85 waits against the admissions that did happen, up to its 3600 s bound, and asking whether a gap longer than the window occurs:

| window | still ends `stalled` |
|---|---|
| 300 s | 85 |
| 600 s | 76 |
| 900 s | 30 |
| 1200 s | 22 |
| 1800 s | 13 |

This is an estimate: it ignores position changes, which also reset the window, and some of the admissions it counts were the reruns themselves. A wait that no longer stalls is not shown to be admitted, only to keep its place.

### Verdict

Not kept. Few workers end at the ceiling (none), but reruns after `stalled` are the usual case, so the t21 pattern is back for detached workers. The value to change is the **window, 300 s to 900 s, for the detached worker only**; the 3600 s bound stays. 900 s is where the replay drops most. It costs a worker behind a wedged line 10 more minutes before it says so, and no caller is held meanwhile.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f73-count-detached-slot-ends-after-6-22.md

The fix is a ticket of its own, filed by the fold: `wait_bounds` in `crates/greengate-runtime/src/slot_cmd.rs`, its tests, `docs/host-slots.md`, and an amendment to ADR-0022 and ADR-0028, which name 300 s. The second host slot floor (6.26.0, not installed here on 12-26) admits without the load test and may lower the count by itself, so the recount after the change belongs with the dandy-creek ticket's measure.
