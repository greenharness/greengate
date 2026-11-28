+++
type = "task"
mode = "afk"
status = "open"
blocked_by = ["t25-release-after-6-0-0"]
due = "2026-11-29"
repos = ["amont"]
+++
# Count `slot run` stalls 24 hours after the t21 release install

## Question

24 hours after [t25](t25-release-after-6-0-0.md)'s install, does
`waits.jsonl` show 0 `slot run` rows ending `"end":"stalled"`? And did
same-session retries within 30 minutes fall from t21's 36 of 37?

## Look at

- `/tmp/greenharness-slots-501/waits.jsonl`, wait rows
  (`has("waited_ms")`) with `tool` `greengate slot run`, from the install time
  t25 records.
- [t21](t21-slot-run-waits-past-a-stall.md)'s baseline (37 stalls, 300 to 998 s,
  median 391 s; 36 retried).

## Answer looks like

- Rows by `outcome` and `end` for `slot run`. Pass: 0 `stalled`.
- `timeout`/`ceiling` rows, with `waited_ms` against each row's `--max-wait`
  if the row carries it. Same-session re-queues within 30 minutes after a
  timeout.
- A verdict: held, or what it reopens.
