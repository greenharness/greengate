+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A unit test that spawns git in the inherited cwd fails

## Question

"Tests that move the cwd restore it on panic" (f42) found, with a throwaway patch, 47 unit tests that spawn git in the inherited cwd without holding `crate::lock_cwd()` (`crates/greengate/src/lib.rs:51`). Nothing stops a new one being added.

Add a committed `cfg(test)` detector in the git spawning path (`git.rs`) that makes such a test fail. A test that sets `current_dir` or holds the lock passes. Fix or exempt the existing offenders so the suite stays green.

## Look at

- f42's Resolution and PR #654: the measurement patch and the 47 offenders.
- `crates/greengate/src/git.rs`: where git is spawned.
- `crate::lock_cwd()` and `TEST_CWD`.

## Answer looks like

A merged PR in which a new unit test that spawns git with neither `current_dir` nor the lock fails with a message naming the fix. Show this with a negative control.

## Resolution

gist: a `cfg(test)` guard before every cwd-inheriting git spawn in `git.rs` fails a unit test that holds neither `crate::lock_cwd()` nor names a directory, and says how to fix it.

- `lock_cwd()` now returns `CwdLock`, which counts held locks on the thread; `git::guard_cwd` panics when a command has no `current_dir`, no `-C` and the thread holds none: "git <args> spawned in the inherited cwd without `crate::lock_cwd()`: take `let _cwd = crate::lock_cwd();` (or pass `-C <dir>` / `current_dir`)".
- The detector found one offender f42's measurement missed: `land_hook::tests::land_hook_seals_another_version_as_f13_measured` (`hash-object --stdin`); it now takes the lock. The rest of the lib suite was green with no other exemption.
- Negative control: `git::cwd_guard_tests::a_spawn_in_the_inherited_cwd_without_the_lock_fails` (`should_panic`); the lock, `-C` and `current_dir` pass in the test beside it. Before the land_hook fix the suite failed on that test with the message above.
- Limit: a spawn on a helper thread that the test's thread holds the lock for is not seen as locked; none exists today.
- Plan: docs/plans/2026-12-05-unit-tests-git-cwd-detector.md.
