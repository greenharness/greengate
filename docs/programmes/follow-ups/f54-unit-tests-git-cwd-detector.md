+++
type = "task"
mode = "afk"
status = "open"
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
