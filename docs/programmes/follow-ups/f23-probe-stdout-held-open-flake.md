+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `a_stdout_held_open_after_the_child_exits_is_a_failure_not_an_empty_answer` flakes on CI

## Question

On 2026-11-28 the greengate 6.1.0 release PR #557 (a version bump, no code change) failed `hooks (macos-latest)` on `git::probe_tests::a_stdout_held_open_after_the_child_exits_is_a_failure_not_an_empty_answer`; the rerun passed (host-slot-admission t25). What timing does the test depend on, and how is it made deterministic?

## Look at

- `git::probe_tests` in `crates/greengate-runtime` (search the test name).
- The failed job of PR #557's first CI run.

## Answer looks like

- The race named (a sleep, a pipe-close order, or a deadline), and a fix that does not depend on host load, merged through a PR; or the reason it cannot flake, with the run's log line.

## Resolution

gist: a deleted process cwd, not the held pipe: git exited 128 because a concurrent cwd-moving test had moved the process cwd into a tempdir that was then removed; the two probe tests now take `crate::TEST_CWD`.

- The race: the failed first attempt of PR #557's `hooks (macos-latest)` job (gh run 46175897268, attempt 1, `make test`, 2026-11-28 18:38) logs `git.rs:693: Exit(128)`, not a short hold. `probe_remote_stdout` spawns git in the process cwd; `attest` and `gate_stamp` tests move it into a tempdir under `TEST_CWD`, and git run from a deleted cwd prints `fatal: Unable to read current working directory` and exits 128 (reproduced by hand). The held-open test (and the long `ls-remote` test) did not take the lock; the third probe test already did.
- Fix: both tests take `crate::TEST_CWD` (`crates/greengate-runtime/src/git.rs`). Every test that calls `probe_remote_stdout` directly now holds it; the `land.rs` and `cluster/detached.rs` callers are reached by tests that were not checked. A panic inside a cwd-moving test skips its cwd restore and would still leave a stale cwd; not fixed here.
- Not proved by a repeated run: the overlap needs a cwd-moving test, so a green loop is weak evidence; the proof is the log line plus the by-hand reproduction.
- Plan: docs/plans/2026-12-04-probe-held-stdout-deterministic.md.
