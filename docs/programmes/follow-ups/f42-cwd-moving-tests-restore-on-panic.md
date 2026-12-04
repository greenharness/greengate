+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Tests that move the process cwd restore it on panic, and every git spawner holds the lock

## Question

f23 (greengate#620) found that `git::probe_tests` flaked because `attest` and
`gate_stamp` tests move the process cwd into a tempdir under
`crate::TEST_CWD`, and git spawned from that cwd after the tempdir is removed
exits 128. f23 made the probe tests take the lock. Two gaps remain, named in
its Resolution:

1. A panic inside a cwd-moving test skips its restore, so the process cwd
   stays a deleted directory for every later test. Should the move be a guard
   that restores on drop (and should the lock tolerate poisoning)?
2. The `land.rs` and `cluster/detached.rs` callers of `probe_remote_stdout`
   (and any other in-process git spawn that inherits the cwd) are reached by
   tests that do not take `TEST_CWD`. Which of them can overlap a cwd-moving
   test, and do they take the lock, or pass an explicit `current_dir` instead?

## Look at

- `docs/programmes/follow-ups/f23-probe-stdout-held-open-flake.md`, its
  Resolution.
- `crate::TEST_CWD` and every `set_current_dir` in `crates/greengate-runtime`
  tests.
- `probe_remote_stdout` in `crates/greengate-runtime/src/git.rs` and its
  callers in `land.rs` and `cluster/detached.rs`.

## Answer looks like

- A merged PR where every cwd move is a restore-on-drop guard, with a test that
  panics inside one and shows the cwd restored; and each in-process git spawn
  that tests reach either holds `TEST_CWD` or sets its own `current_dir`, listed
  in the Resolution.
