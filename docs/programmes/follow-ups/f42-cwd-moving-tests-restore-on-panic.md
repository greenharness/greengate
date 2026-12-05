+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: cwd moves are now a restore-on-drop guard (`crate::CwdMove`) under a poison-tolerant `crate::lock_cwd()`; land's and the cluster's `probe_remote_stdout` callers are reached by no unit test, and the 47 unit tests that spawn git in the inherited cwd take the lock.

- Gap 1: `crate::CwdMove::into(dir)` takes `TEST_CWD`, moves, and moves back in `Drop` before the lock field is released; a failed restore is a best-effort stderr line, never a panic. `in_repo` in `attest.rs` and `gate_stamp.rs` use it. The lock tolerates poisoning in one place, `crate::lock_cwd()`, which every holder now calls. `cwd_move::a_panic_inside_a_cwd_move_restores_the_cwd` panics inside a move and shows the cwd restored and the poisoned lock still taken; removing the restore, or panicking before the move, makes it fail.
- Gap 2, the named callers: `land.rs` `read_ref`/`prestage` run only from the land worker (land's unit tests are pure); `cluster/detached.rs` `advertised`/`advertised_at` sit behind `detach()`, which no unit test reaches. Neither needed a change.
- Gap 2, every other spawn, measured: a throwaway patch (not committed) added, after each cwd-inheriting `Command::new("git")` in `git.rs` (`stdout`, `stdout_piped`, `stdout_piped_raw`, `stdout_raw`, `stdout_raw_or_why`, `output`, `probe_run`, `succeeds`), a `#[cfg(test)]` call that logged the thread name and args whenever `TEST_CWD.try_lock()` returned Ok or Poisoned; the lib suite ran with `--test-threads=1`. 48 tests logged. These now take `crate::lock_cwd()`:
  - agents_md 17, content 4, dispatch 2, live 5 and host_slots 2 (all `git config` reads);
  - hooks::branch_protect 5, hooks::common 2, hooks::run_tests 1 and hooks::k8s 1 (config reads; k8s runs only with kustomize and kubeconform installed);
  - gate_identity 5 (`hash-object`), hooks::audit 1 (`ls-files`), pushed_tree 1 (config reads);
  - `attest_inputs::a_tree_git_cannot_list_opens_no_route`, which hands `.` to greensummit, out of the instrumentation's sight.
  The two other `pushed_tree` tests pass `-C` on every spawn and set their own directory. After the locks the instrumented run logged only those two.
- An earlier static audit (Explore agent) missed `live::Stage::begin`'s config reads, so the list is the measured one. A committed detector that flags a new unlocked spawn is filed from the repository inbox as a follow-up; until it lands, a new test that spawns git in the cwd is caught only by review, or by the next cwd flake.
- Plan: docs/plans/2026-12-05-cwd-moving-tests-restore-on-panic.md.
