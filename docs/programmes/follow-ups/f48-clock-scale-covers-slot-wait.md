+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `GREENGATE_TEST_CLOCK_SCALE` scales `slotWait`

## Question

`slotWait` is read in real seconds, and `GREENGATE_TEST_CLOCK_SCALE` doesn't scale it. So f28's margin on `a_commit_never_defers_behind_its_own_checks` (`sleep 5` against `slotWait 3`) costs about 6 real seconds per run. That works against `tests.no-real-waits`.

Should the test clock scale also scale `slotWait`, so the test's sleep and wait can shrink while keeping their ratio? If so, make the change. If scaling it would break a test that relies on real seconds, say which test and why.

## Look at

- Where `GREENGATE_TEST_CLOCK_SCALE` is read, and the durations it scales today.
- Where `slotWait` is parsed and turned into a wait.
- `crates/greengate/tests/it/busy_defers.rs` around lines 544–620.

## Answer looks like

A merged PR in which `slotWait` follows the test clock scale and the busy_defers tests take less wall time, with an unchanged pass rate. Or a closed ticket that names the test that needs real seconds.

## Resolution

gist: `slotWait` follows `GREENGATE_TEST_CLOCK_SCALE` in a `test-hooks` build; no test needs real seconds, though `a_commit_never_defers_behind_its_own_checks` keeps a 1.5 s scaled allowance for load.

`host_slots.rs` parses `greengate.slotWait` through `clock::scaled`, so a shipped binary is unchanged. `a_commit_never_defers_behind_its_own_checks` now sleeps `secs(10.0)` against the scaled `slotWait 6` (`sleep` and `slotWait` keep their 5:3 ratio; `slotWait 6` and `secs(10.0)` give a 1.5 s allowance at scale 0.25, since 0.75 s sat below the 1 s that flaked under load, so the test runs about 6.4 s instead of 10 s or more). The one-wait test compares `waited_ms` with the scaled wait, and the host_slots unit test expects the scaled value. All of `busy_defers` passes. Plan: docs/plans/2026-12-05-clock-scale-covers-slot-wait.md.
