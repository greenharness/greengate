---
status: done
branch: prog/follow-ups/f54-unit-tests-git-cwd-detector
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f54-unit-tests-git-cwd-detector
---
# f54: a unit test that spawns git in the inherited cwd fails

## Goal
A new unit test that spawns git through `git.rs` with neither `-C`/`current_dir` nor `crate::lock_cwd()` fails with a message naming the fix.

## Non-goals
- No change to production behaviour: the check is `cfg(test)`.
- Spawns outside `git.rs` are not checked.

## Behaviour
- `lock_cwd()` returns a `CwdLock` that bumps a thread-local count while held (`CwdMove` holds one).
- `git::guard_cwd(&Command)`, run before every cwd-inheriting spawn attempt in `git.rs`, panics unless the command has `current_dir`, a `-C` argument, or the thread holds a `CwdLock`.

## Phases
- [x] Phase 1 — detector, the one offender it found (`land_hook` f13 test), a negative control and a positive control in `git.rs`.

## Verification
- `cargo test --workspace`: green. Before the offender's fix the suite failed with `git hash-object --stdin spawned in the inherited cwd without `crate::lock_cwd()`: take ...` on `land_hook_seals_another_version_as_f13_measured`; `a_spawn_in_the_inherited_cwd_without_the_lock_fails` is the standing negative control.
