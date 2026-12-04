---
status: done
branch: prog/follow-ups/f23-probe-stdout-held-open-flake
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f23-probe-stdout-held-open-flake
plan-id: p-01M902V2N8NM7RHVBJY6G1VMAM
---
# f23: probe tests take the cwd lock

## Review panel

👉 **Decide:** none — approve if taking the existing cwd lock closes the `Exit(128)` flake.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** the first draft (a longer `sleep`) was dropped once the failed CI log showed `Exit(128)`, not a short hold.
**Verdicts:** round 1 four approve-with-changes on the first draft; round 2 on this body: backend only.

## Picture

```
cwd-moving test (holds TEST_CWD)     probe test (no lock)
  chdir(tempdir) ... drop tempdir      git spawned in cwd
  cwd now deleted ---------------->    git: exit 128
```

The probe test runs git while another test's cwd is gone; the lock serialises them.

## Goal
`git::probe_tests::a_stdout_held_open_after_the_child_exits_is_a_failure_not_an_empty_answer` (and the long-ls-remote test beside it) stop depending on which test last moved the process cwd.

## Non-goals
No change to `probe_run`; no new lock.

## Code review
- greengate: backend, lang:rust (unix, tui left out: one test, no output change)

## Behaviour
The failed first attempt of PR #557's `hooks (macos-latest)` job (run 46175897268, `make test`, 2026-11-28 18:38) reads `panicked at git.rs:693: Exit(128)`: git itself died, the held pipe never existed. `probe_remote_stdout` runs git in the process cwd; the `attest` and `gate_stamp` tests move that cwd into a tempdir under `crate::TEST_CWD`, and a deleted cwd makes git print `Unable to read current working directory` and exit 128 (reproduced by hand). The other probe test at `git.rs:523` already takes the lock for this reason; the two tests that did not now take it.

## Phases
- [x] Phase 1 — take `crate::TEST_CWD` in the two tests in `crates/greengate-runtime/src/git.rs`, and write the ticket Resolution.

## Verification
- A shell `cd` into a removed directory then `git -c alias.holdit='!(sleep 1 &); true' holdit`: expected exit 128, actual `fatal: Unable to read current working directory`, 128.
- `cargo test -p greengate-runtime probe_tests`: expected pass, actual 10 probe tests ok (7.2 s).
- `cargo test -p greengate-runtime` whole crate repeated: expected no `Exit(128)`, actual 3 runs all ok (67 s, 47 s, 51 s); the race needs a cwd-moving test to overlap, so the run count is recorded, not claimed as proof.

## Outcome
Both tests take `crate::TEST_CWD`. The root cause is read from CI log `git.rs:693: Exit(128)` (run 46175897268, attempt 1) and reproduced by hand; a green loop cannot prove it. Carried from review: a panic in a cwd-moving test skips its restore; the `land.rs` and `cluster/detached.rs` callers' tests were not checked (both named in the ticket Resolution).

## Implementation review
- implementation-review (opus): round 1 approve-with-changes (plan ticks, comments); delta approve-with-changes, one low gist wording fixed, plan ticks done here; candidates fine.
- code-review lang:rust (sonnet): approve, two low notes, none kept as changes.
- code-review backend (sonnet): approve-with-changes; finding 1 (land.rs and cluster/detached.rs callers) `deliberate: the CI failure names a probe test; land and cluster paths are driven by integration tests in their own processes, and the unchecked claim is stated in the ticket`; 2 (panic skips restore) and 3 (no regression test) `deliberate: named in the Resolution, out of the ticket's scope`.

## Decision log
- 2026-12-04 — a longer `sleep` and dropping the clock bound were the first draft; the CI log showed the failure was git's exit 128, so the draft was discarded unbuilt. The `elapsed < 4 s` bound is left as is: it is not what failed.

## Full reviews (reference)
Round 1 (first draft, sonnet): backend, lang:rust, tui, unix, each approve-with-changes, all about verification under load and the orphan sleep; moot after the redraft. Round 2 on the redraft: backend.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=f638de54b996 -->
