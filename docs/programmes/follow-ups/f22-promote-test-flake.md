+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# `a_session_moves_its_own_waiting_job_to_the_head` flakes on CI

## Question

`slot_run::a_session_moves_its_own_waiting_job_to_the_head` failed on
`hooks (macos-latest)` in PR #536, run 45959725785 (2026-11-27). The waiting
job printed nothing to stderr (`slot_run.rs:719` at the time). The same test
failed on `hooks (ubuntu-latest)` for docs-only PR #533, run 45892222916
(2026-11-26). Is the test racing the promote against the waiter's
registration, as f14 found for `cluster_gates`? What makes it deterministic?

## Look at

- `crates/greengate/tests/it/slot_run.rs`, the test: the wait between the
  spawn and the promote.
- The two CI runs' logs (`gh run view 45959725785 --log-failed`,
  `gh run view 45892222916 --log-failed`).
- f14's fix for `cluster_gates` and #546's fault-injection fix for f15.

## Answer looks like

- The race, named with the line it lives on, and a fix that waits on an
  observable state (the ticket in the queue, or the waiter's first stderr
  line) instead of a sleep. Run the test 20 times through `greengate slot run`
  to show it passes every time.
