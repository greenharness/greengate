---
status: done
branch: prog/follow-ups/f16-rehearsal-stop-flake
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f16-rehearsal-stop-flake
plan-id: p-01M90EGNXSWZQ3PEPCA0PV4GYH
---
# f16: the stop test holds its gate on a release file

## Review panel

👉 **Decide:** none — approve if a release-file gate plus a drop guard closes the 2 s race.
📍 greengate · 1 phase · next: Phase 1 is done, verify and push. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** a drop guard releases the gate on panic; Verification gains a race proof and a load recipe; the sleep is named a margin.
**Verdicts:** round 1 four approve-with-changes; round 2 approve ×1, approve-with-changes ×3; 7 carried (JS path escaping, guard grace, pgrep scope); words 185 → 304 (×1.64, fixes to unverifiable checks); remove 0, merge 0.

## Goal
`rehearsal::stop_cancels_the_worker_and_removes_its_snapshot` (`crates/greengate/tests/it/rehearsal.rs`) failed once under load with "no rehearsal is running in this worktree". Its gate waited a fixed 2 s (`Atomics.wait … 2000`) after `phase=running`; under load the 2 s can pass before `--stop` runs, so the worker has already finished and `--stop` finds nothing. The gate now polls for a release file (50 ms steps, 120 s cap against a leaked process); the test releases it only after `--stop` and the status check, which keeps the "killed suite never logged" assertion meaningful. A drop guard releases the gate and removes the file when the test ends, panic included, so a failed assertion leaks no waiting process. The 1.5 s sleep after the release is a deliberate negative-assertion margin (30 poll steps of 50 ms), not a race.

## Non-goals
No production change. The other gated-suite tests (`a_newer_commit_cancels…`, `a_push_waits…`) keep their 3 s waits: they are not in the ticket.

## Code review
- greengate: backend, lang:rust (unix, tui left out: a test-only change, no output or process-control code)

## Phases
- [x] Phase 1 — hold the gate on a release file: `crates/greengate/tests/it/rehearsal.rs`

## Verification
- `rehearsal::stop_cancels_the_worker_and_removes_its_snapshot`, 10 runs in a row on an idle host. Expected 10 passes. Actual: 10 of 10.
- Race proof: with a temporary 3 s sleep before `--stop` (past the old 2 s wait), the old fixed-2 s gate fails and the release-file gate passes. The sleep is removed afterwards. Actual: the old gate failed at the `runs == 0` assertion ("the killed suite never reached its log line", left: 1), the new gate passed.
- Under load (one `yes >/dev/null` per core) 50 runs. Expected 50 passes. Afterwards `pgrep -f gate.js` finds nothing. Actual: 50 of 50 with 12 busy loops; no `gate.js` process left.

## Implementation review
- implementation-review (opus): round 1 approve-with-changes, delta approve; fixed the three `let _ =` reasons (blocking) and the "runs was 1" wording.
- lang:rust (sonnet): round 1 approve-with-changes, delta approve-with-changes; fixed the guard's needless sleep and `///`; `deliberate: the guard comment's rustfmt placement is cosmetic`; `{:?}` path quoting carried (ASCII temp paths).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=96e0610ed633 -->
