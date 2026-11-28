+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# `a_stdout_held_open_after_the_child_exits_is_a_failure_not_an_empty_answer` flakes on CI

## Question

On 2026-11-28 the greengate 6.1.0 release PR #557 (a version bump, no code change) failed `hooks (macos-latest)` on `git::probe_tests::a_stdout_held_open_after_the_child_exits_is_a_failure_not_an_empty_answer`; the rerun passed (host-slot-admission t25). What timing does the test depend on, and how is it made deterministic?

## Look at

- `git::probe_tests` in `crates/greengate-runtime` (search the test name).
- The failed job of PR #557's first CI run.

## Answer looks like

- The race named (a sleep, a pipe-close order, or a deadline), and a fix that does not depend on host load, merged through a PR; or the reason it cannot flake, with the run's log line.
