+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = ["t19-count-after-5-1-1-install", "t11-build-admission-and-waits", "t12-build-relais-setup-lease", "t13-build-reorder", "t15-build-held-marker-lease"]
repos = ["greengate"]
+++
# Measure one workday of the queue after the builds

## Question

Once the builds these tickets lead to are released and installed, does one
workday of `waits.jsonl` meet the destination? The baseline is
2026-11-21 18:00 to 2026-11-22 06:00: 232 rows, 103 admitted, 38 timeout, 29
unqueued, and 1 of 3 slots held while 5 jobs waited at load 12.

## Look at

- `/tmp/greenharness-slots-501/waits.jsonl` (rows carry `at_ms`, `outcome`,
  `load1`, `waited_ms`, `cap`, `jobs`, `session`).
- `greengate slots --json`, sampled during the day.
- From greenharness-slots 4.13 ([t09](t09-journal-holders-and-hold-time.md),
  `docs/host-slots.md` "The journal"):
  - Count acquisitions on wait lines only:
    `jq -cR 'fromjson? | select(has("waited_ms"))'`. Release lines have no
    `waited_ms`.
  - An `admitted` or `handed` line's `holders` and `holder_jobs` include its
    own lease: subtract its `weight` and `jobs` for the k = 4 check.
  - A line without `holders` comes from an older writer (relais before its
    4.13 bump, a stale baked hook binary). Its occupancy is unknown, not 0;
    leave it out of occupancy, pairing and the k = 4 check. Count such lines
    by `tool` after each install; the target is 0.
  - A release pairs with the first `admitted` line of the same `pid` and
    `tool` at or after its `granted_ms`. A process holding several leases at
    once can pair ambiguously, and relais's release `session` is its run id,
    not the env session its wait lines carry.
  - An `admitted` line with `holders` and no release is an interrupted
    holder (killed, or `land` stopped by a signal), unless its `pid` is
    still alive at the window's end. `held_ms` is therefore censored toward
    short holds: report the unpaired count beside every hold-time figure.
  - Order lines by `at_ms`, not by line: a release is appended after its
    slot is freed.

## Answer looks like

For the workday: admissions per hour, the share of time with 3 slots held while
jobs waited, timeouts that happened while the line moved (target 0), unqueued
heavy runs (target 0), and every reorder with its reason. Each compared with the
baseline, and a verdict: destination reached, or the ticket it reopens.

## Resolution

gist: one workday meets the Destination except `slot run` timeouts in a moving line (t39); unqueued 0.

Measured 2026-12-11 on `~/.local/state/greenharness-slots/waits.jsonl` (the
journal moved out of `/tmp`; it now holds 2026-12-03 08:06 CET onward). The
workday is Thu 2026-12-10, 08:00 to 20:00 CET, the same 12 h length as the
baseline (2026-11-21 18:00 to 11-22 06:00). 12-08 and 12-09 were read beside it.

| | baseline | 12-10 | 12-09 | 12-08 |
|---|---|---|---|---|
| rows | 232 | 716 | 391 | 222 |
| admissions per hour (`admitted`+`handed` wait lines) | 8.6 | 27.8 | 15.8 | 8.6 |
| timeouts | 38 | 33 | 12 | 8 |
| timeouts while the line moved (a grant during the wait) | n/a | 15 | 9 | 2 |
| `unqueued` | 29 | 0 | 0 | 0 |
| `now` (explicit, journalled, t03) | n/a | 20 | 4 | 2 |
| `promoted` | n/a | 0 | 0 | 0 |
| `admitted` with no `holders` | n/a | 0 | 0 | 0 |

- **Slots fill when outside load allows.** Each wait end (`timeout` or
  `deferred`) was classed from its own row: 3 held, load at or over `cores + 4
  x holder_jobs`, or a grant in the 60 s ramp. 12-10: 26 full, 24 load, 13
  ramp, 2 not explained (both `deferred`); 12-09: 8, 14, 9, 0; 12-08: 29, 4,
  3, 0. So 2 of 132 wait ends saw a free slot with nothing in the way the row
  can show; a weight-2 relais head (all or none) explains some time like this
  (12-10 13:35 CET). Time-weighted over 12-10, waiters were present 5.4 h: 46%
  with 3 held, 16% load, 27% ramp, 12% unexplained, an upper bound, because the
  load between rows is unknown (on 12-09 a 10 min gap read free ended on a row
  at load 44). The baseline's "1 of 3 held while 5 waited at load 12" is gone.
- **No timeout while the line moves: not met for `slot run`.** All 15 on
  12-10 are `greengate slot run` ending at the caller's `--max-wait` (`end:
  ceiling`, mostly the 90 s default). Hook waits defer at their ceiling by
  design (t18). This is the detached-wait item that sat under Not yet
  specified, now measured: [t39](t39-slot-run-moving-line-timeouts.md).
- **Nothing heavy outside the queue:** 0 `unqueued` against 29; the `now` rows
  are the explicit up-front choice t03 decided.
- **Urgent moves:** the command exists (t13) and is unused: 0 `promoted` in 8
  days (t22).
- **relais alike:** relais writes `holders` on every row; its stalls are t34's,
  and its cumulative 1800 s budget is [t40](t40-relais-cumulative-admission-budget.md).

Verdict: the Destination is reached except for the moving-line timeouts of
`slot run`, which t39 takes. The refusal reason is not on a wait-end row, so
"slots fill whenever load allows" stays an inference from load and ramp; t39
also asks whether the row should carry it.
