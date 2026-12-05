---
status: done
branch: prog/follow-ups/f42-cwd-moving-tests-restore-on-panic
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f42-cwd-moving-tests-restore-on-panic
plan-id: p-01M92M9HNC5PBJS99A3YQB3VGB
---
# f42: cwd moves restore on panic

## Review panel

👉 **Decide:** none — approve if a restore-on-drop guard plus the lock on 47 measured tests closes both gaps.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** the 46+1 test count; the instrumentation and a one-spelling grep in Verification; the restore message names directory and error.
**Verdicts:** round 1 four approve-with-changes; round 2 four approve; codex approve-with-changes; 5 carried; words 740 → 814 (×1.10); remove 0, merge 0.
📄 Full reviews: [2026-12-05-cwd-moving-tests-restore-on-panic.reviews.md](2026-12-05-cwd-moving-tests-restore-on-panic.reviews.md)

## Picture

```
before                           after
in_repo(dir):                    in_repo(dir):
  lock TEST_CWD                    _m = CwdMove::into(dir)  // lock, chdir
  chdir(dir)                       f()
  f()  -- panics --> unwind        -- panics --> unwind
  chdir(prev)  (skipped)             Drop: chdir(prev), then unlock
  cwd stays `dir`: later git       cwd is `prev` for every later test
  runs in a fixture or a
  deleted directory
```

The move becomes a guard whose drop restores the cwd, so a panic no longer strands it.

## Goal
A panic inside a test that moves the process cwd no longer leaves the cwd in that test's fixture, and every in-process git spawn a unit test reaches either holds `crate::TEST_CWD` or names its own directory.

## Non-goals
- No change to production code: `probe_run` and the git helpers keep spawning in the process cwd.
- No change to integration tests under `crates/*/tests/`: each spawns the binary in its own process with its own directory.
- No new lock: `crate::TEST_CWD` stays the one lock.
- No lock inside the git helpers: a mover holds the lock for its whole closure, so a thread it spawns that runs git would deadlock against it. A committed detector that flags a new unlocked spawn is a follow-up, not this ticket.

## Code review
- greengate: backend, lang:rust (unix, tui left out: test-only change, no output)

## Behaviour
- `crates/greengate-runtime/src/lib.rs` gains, under `#[cfg(test)]` next to `TEST_CWD`:
  - `lock_cwd()`: takes `TEST_CWD`, tolerating poison (`unwrap_or_else(|p| p.into_inner())`), the one spelling every holder uses. A poisoned lock means only that a holder panicked; the guard below has already put the cwd back, so the data it protects is sound.
  - `CwdMove::into(dir)`: takes the lock, records the current dir, moves into `dir`. Its `Drop` moves back to the recorded dir before the lock guard (a field) is released, and never panics (a panic in drop during unwinding aborts the test binary); a failed restore is printed with `eprintln!`, naming the directory and the OS error (`CwdMove: could not restore cwd to <prev>: <err>`).
- `attest.rs` and `gate_stamp.rs` `in_repo` become `let _cwd = crate::CwdMove::into(dir); f()`.
- The existing lock holders (`git.rs` probe tests, `hooks/common.rs`) call `crate::lock_cwd()` instead of spelling the poison handling.
- Gap 2: `land.rs`'s callers of `probe_remote_stdout` (`read_ref`, `prestage`) are reached by no unit test (land's tests are pure parsing and formatting; `land()`/`land_tag()` run only from the worker binary). `cluster/detached.rs`'s `advertised`/`advertised_at` sit behind `detach()`, which no unit test calls (`rehearsal.rs` tests do not reach `plan()`/`detach`).
- Gap 2, every other spawn, measured rather than read off a call graph (a static audit by an Explore agent missed `live::Stage::begin`'s config reads): each cwd-inheriting spawn in `git.rs` (`stdout`, `stdout_piped`, `stdout_piped_raw`, `stdout_raw`, `stdout_raw_or_why`, `output`, `probe_run`, `succeeds`) was instrumented, uncommitted, to log the test thread when `TEST_CWD` was free (poisoned counts as free), and the lib suite ran with `--test-threads=1`. 48 tests showed up, most of them `git config --get` reads (the worktree's own `.git/config` carries `greengate.*` keys the fixtures do not). 46 take `crate::lock_cwd()` at their top: agents_md 17, content 4, dispatch 2, gate_identity 5 (`hash-object`), hooks::audit 1 (`ls-files`), hooks::branch_protect 5, hooks::common 2, hooks::k8s 1 (runs only with kustomize and kubeconform installed), hooks::run_tests 1, host_slots 2, live 5, pushed_tree 1. The two other `pushed_tree` tests pass `-C <dir>` on every spawn and are left alone. `attest_inputs::a_tree_git_cannot_list_opens_no_route` also takes the lock: it hands `.` to greensummit, which the instrumentation cannot see.

## Phases
- [x] Phase 1 — `lock_cwd` and `CwdMove` in `lib.rs` with a test that panics inside a move and shows the cwd restored and the lock still usable; `in_repo` in `attest.rs` and `gate_stamp.rs` use the guard; existing holders use `lock_cwd`; the 46 measured tests and `attest_inputs`'s one take the lock; ticket Resolution written.

## Verification
- `cargo test -p greengate-runtime cwd_move`: expected the new test passes: a `catch_unwind` around a `CwdMove` into a scratch dir that panics leaves `current_dir()` equal to the cwd read before, and `lock_cwd()` is still taken afterwards. Actual: 1 passed; it also asserts the cwd seen inside the move and the poison.
- The same test with the `Drop` restore removed by hand (not committed): expected it fails on the cwd assertion, so the test is shown to catch the bug. Actual: failed, `left: …/cwd-move-8084`, `right: …/greengate-runtime`; a second mutant panicking before the move failed with `left: None`.
- The instrumented lib suite with `--test-threads=1` (a throwaway patch logging the thread name whenever `TEST_CWD.try_lock()` succeeds or is poisoned; record the patch in the ticket Resolution), run again after the locks: expected only the two `-C` `pushed_tree` tests left in the log. Actual: 48 tests before the locks, only those two after.
- `cargo test -p greengate-runtime`: expected the whole crate passes, with no hang (a test taking the lock twice would hang; the lock is not reentrant, so this run is the only guard against a mover nested in a lock holder). Actual: 999 passed, 1 ignored, no hang (46.8 s; 149 s on the last run, under host load).
- `rg 'TEST_CWD\.lock' crates`: expected only `lock_cwd` itself, so the poison-tolerant spelling is the only one. Actual: one hit, `lib.rs:52`.
- `cargo clippy -p greengate-runtime --all-targets -- -D warnings`: expected clean. Actual: clean.

## Outcome
Every cwd move in a unit test is a `CwdMove` guard, restored on drop, a panic's unwinding included; `lock_cwd()` is the one poison-tolerant spelling of the lock. The 47 tests measured to spawn git in the inherited cwd take it. land's and the cluster's `probe_remote_stdout` callers are reached by no unit test. A committed detector for new unlocked spawns is filed in the repository inbox.

## Decision log
- 2026-12-05 — Codex's two medium findings were carried into the code: the `Drop` writes with `writeln!` and discards the result (`eprintln!` panics when stderr fails), where the Behaviour says `eprintln!`; the test records the cwd seen inside the move.
- 2026-12-05 — implementation review: `CwdMove::into` became `CwdMove::enter` (it shadowed `Into::into` and hid the lock); the Picture and Behaviour keep the reviewed name.
- 2026-12-05 — CI (#654, windows) failed the new test: Windows reports the cwd with 8.3 short names and canonicalizes to a verbatim `\\?\` path, so the cwd seen inside the move is canonicalized too.

## Implementation review
- implementation-review (opus): round 1 approve-with-changes, two errors.never-swallowed reasons fixed; delta approve-with-changes, plan ticks and results here; candidates fine (59k+64k, 50 s+15 s).
- code-review lang:rust (sonnet): round 1 approve-with-changes, `into`→`enter` and doc wording fixed; comment on measured tests `deliberate: each was measured to spawn git`; delta approve (29k+33k).
- code-review backend (sonnet): approve; loud restore failure and scratch cleanup `deliberate: low, pid-named`; detector deferral now names its ceiling (41k, 30 s).
- CI fix (Windows path form): implementation-review, lang:rust and backend re-ran as a delta on the new tree.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix,codex body-sha=7d3ac792a01b -->
