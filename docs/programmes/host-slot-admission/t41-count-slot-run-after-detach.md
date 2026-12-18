+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = ["t42-release-slot-run-detach"]
due = "2026-12-18"
+++
# Count `slot run` ceilings and detached runs after the detach release

## Question

A week after the greengate release that carries `slot run --detach` (t39:
greengate 6.16.0, installed here 2026-12-11 14:16 +0100, t42),
count one workday (08:00 to 20:00 CET) of `~/.local/state/greenharness-slots/waits.jsonl`:
foreground `slot run` rows with `end: ceiling` and a grant between `at_ms -
waited_ms` and `at_ms` (t08's test; 15 on 2026-12-10, target 0 for callers that
now detach), detached workers' outcomes (`<slots dir>/detached/*.log` ending
`exited 0` / `75` / `143`, or no exit line), and the `why` values on `timeout`
rows. The agent judges, on request. Decides: whether callers (agents,
greenbelay's advice) need to be pointed at `--detach`, and whether 1800 s fits
the wait times seen.

## Look at

- t08's Resolution (the recipe), t39's Resolution, and `waits.jsonl`.

## Answer looks like

A table beside t08's, a verdict on the Destination's "never times out while the
line moves", and follow-ups filed for what is left.

## Resolution

gist: not met: 9 foreground `slot run` ceilings in a moving line (15 before); callers run `now`, not `--detach`; 1800 s ended a moving detached wait.

Measured 2026-12-18 on `~/.local/state/greenharness-slots/waits.jsonl`, the
workday Thu 2026-12-17 08:00 to 20:00 CET (a week after the 6.16.0 install;
6.17.0 has run since 2026-12-13), beside t08's Thu 2026-12-10. The recipe is
t08's: a grant is an `admitted`, `handed` or `now` wait line (t08 counts `now`;
queue admissions alone give 12 on 12-10 and 6 on 12-17), "in the wait" is
`at_ms - waited_ms <= grant < at_ms`; a wait end (`timeout` or `deferred`) is
full (`holders` 3), load (`load1 >= cores + 4 x holder_jobs`), ramp (a grant in
the 60 s before it) or unexplained. This recipe gives t08's 12-10 figures
exactly. A detached worker's row is the `slot run` row whose wait started
within 5 s of its log's timestamp.

| | 12-10 (t08) | 12-17 |
|---|---|---|
| rows | 716 | 760 |
| admissions per hour (`admitted`+`handed`) | 27.8 | 21.9 |
| foreground `slot run` ceilings | 33 | 19 |
| of which a grant in the wait (target 0) | 15 | 9 |
| detached worker timeouts (1800 s) | n/a | 1, in a moving line |
| `slot run` `now` rows | 20 | 87 |
| all `now` rows | 20 | 98 |
| ceiling then `now` from the same session or repo within 60 s | 11 | 7 |
| wait ends full / load / ramp / unexplained | 26 / 24 / 13 / 2 | 2 / 137 / 7 / 3 |
| admitted waits over 1800 s | 3 of 333 | 4 of 263 |
| admitted wait p95 / max | 593 s / 2222 s | 1498 s / 2043 s |
| `unqueued` / `promoted` | 0 / 0 | 0 / 0 |

Other weekdays, same test: 12-14 2 of 9 ceilings, 12-15 1 of 2, 12-16 4 of 11.

- **`why` on the 12-17 timeouts** (20): `N ahead` 16 (1 to 12 ahead), `load
  48.6 >= 14` 1, `one new holder per minute` 1, none 2. Hook `deferred` rows
  carry none (t39 left `host_slots.rs` out).
- **Detached workers** (every log under `/tmp/greenharness-slots-501/detached/`,
  12-12 18:39 to 12-17 17:55; older ones are pruned at 7 days): 15 runs, 9
  `exited 0` (waits 0 to 1166 s), 4 `exited 143` (journalled `orphaned`, killed
  by their caller after 303 to 1710 s), 2 `exited 75`, none without an exit
  line. One ran on 12-17, none on 12-16. Of the two 75s, 12-13 23:44 was a
  stalled host (`load 735.8 >= 14`); 12-17 17:55 to 18:25 (relais-wt-f213)
  ended at `1 ahead` while 6 hook waits were admitted during its wait, each
  after 1500 to 1950 s in line: a moving line, held to one holder by load 20
  to 50.
- **Callers do not detach.** 15 detached runs in 7 days against 87 `slot run
  now` rows on 12-17 alone. A foreground ceiling still ends the wait at the
  caller's 90 s, and 7 of 19 were followed within a minute by a `now` from the
  same session or repo: the queue is skipped, explicitly and journalled (t03),
  instead of joined in the background. The rerun hint t39 added (`rerun with:
  greengate slot run --detach -- <cmd>`) becomes `rerun: <the exact command>`
  in bounded-waits t12 (decisions repo), so the pointer to `--detach` has to
  live in greenbelay's advice and the skills.
- **The line is load-bound, not slot-bound.** 137 of 149 wait ends on 12-17
  were at `load1 >= cores + 4 x holder_jobs` with one or two holders; 12-10 had
  26 with 3 held. The `now` runs add load the queue then waits on.

Verdict: the Destination's "a job never times out while the line ahead of it
is moving" is not met: 9 foreground ceilings and 1 detached worker timed out
with a grant in their wait on 12-17 (15 and none on 12-10). The decisions:

1. Callers must be pointed at `--detach`: yes. Agents answer a 90 s ceiling
   with `now`, not with a detached wait.
2. 1800 s does not fit: admitted waits reached 2043 s on 12-17 (4 of 263 over
   1800 s), and the one detached worker that met the ceiling in a moving line
   lost its place at `1 ahead`. A detached worker has no caller to outlive, so
   t02's rule fits it: end after 300 s with no admission and no position
   change, the ceiling raised to a safety bound (3600 s).

Follow-ups (filed 2026-12-18 by the driver: the greengate one as follow-ups
f70, the greenbelay one as greenbelay follow-ups
t74, the fog in this map's Not
yet specified; the hook `why` was already there):

- greenbelay: after a `greengate slot run` exit 75, and on a heavy command run
  with `now`, advise `greengate slot run --detach -- <cmd>` (and the skills that
  teach `slot run` say the same). Recount: `slot run` `now` rows and
  ceiling-then-`now` pairs on a workday after its install.
- greengate: a detached `slot run` worker ends on the stalled-line rule (t02),
  not at a fixed 1800 s; its ceiling becomes 3600 s.
- fog: `now` runs rose 4.4x (20 to 87 `slot run`, 98 in all) and load, not
  slots, now refuses 92% of wait ends. Whether `now` runs should count toward
  the admission load term, or be capped, is not yet a question this data
  states.
- Hook `deferred` rows carry no `why` (t39's leftover).
