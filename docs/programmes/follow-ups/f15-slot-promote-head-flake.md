+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `slot_run::a_session_moves_its_own_waiting_job_to_the_head` is flaky on macOS CI

## Question

On host-slot-admission t15's phase-1 PR (#536), the first attempt of the CI
run failed `hooks (macos-latest)` on
`slot_run::a_session_moves_its_own_waiting_job_to_the_head`
(`crates/greengate/tests/it/slot_run.rs`); the rerun passed, and the branch
did not touch `slot promote`. Does the test race the waiter it promotes (the
waiter not yet in line, or already granted, when `slot promote` runs), and
what does it wait on instead of a fixed pause?

## Look at

- Run 45959725785, attempt 1, job 140374603641 (2026-11-27).
- The test, and how it learns that its waiter has joined the queue before it
  promotes it.

## Answer looks like

A merged change after which the test passes 50 runs in a row under load, or
the race named and fixed.

## Resolution

gist: the race was the holder releasing before the waiter said its id line; #546 already fixed it, and this ticket (with f22, the same failure) adds the proof.

- **The race.** The test released the holder (and so granted the waiter) once its own steps were done. The waiter says `id <id>; move ahead: greengate slot promote <id>` only on a poll that finds the holder, and its first poll can answer an empty queue (it misses the admission lock that the test's `slots --json` calls hold). On a slow host the steps ended before its second poll, the holder was gone, the waiter was granted silently, and the test saw an empty stderr (the "printed nothing to stderr" of f22).
- **The fix.** greengate#546 (31e8d564, 2026-11-28) holds the holder on a release file until `Said::until` has read the id line from the waiter's stderr (`slot_run.rs`, `a_session_moves_its_own_waiting_job_to_the_head`). It waits on an observable state, not a sleep. Every sighting predates it: #536 run 45959725785 (2026-11-27) and #533 run 45892222916 (2026-11-26).
- **No sighting since.** The failed CI runs from 2026-11-28 to 2026-12-04 name other tests (`cluster_gates`, `ci_templates`, a Windows `t`), none this one.
- **Proof.** On origin/main af00a0a4, with four busy loops running (load average 23 to 115), `cargo test -p greengate --test it -- a_session_moves_its_own_waiting_job_to_the_head` passed 50 runs of 50.
- **f22** names the same test and failure with two more CI sightings (#533, #536); this resolution covers both. The driver closes f22 as a duplicate.
