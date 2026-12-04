---
status: done
branch: prog/follow-ups/f08-tree-run-zombie-survives-deadline
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f08-tree-run-zombie-survives-deadline
plan-id: p-01M906CMW63WDPW47TVMV403EA
---
# f08: the deadline test polls for the grandchild

## Review panel

👉 **Decide:** none — approve if a 5 s poll for the reaped grandchild closes the deadline flake without hiding a real survivor.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** `ps` taken only on timeout, survivor killed and temp dir removed before the assert; load, negative check and exit condition stated.
**Verdicts:** round 1 four approve-with-changes; round 2 three approve-with-changes, tui approve; 3 carried; words 377 → 574 (×1.52, fixes to unverifiable Verification rows); remove 0, merge 0.

## Picture

```
deadline: SIGKILL group          test, 100 ms later
  sh dies, sleep 30 killed  -->  kill(pid,0) == 0 ?
  init/launchd adopts sleep 30    reaped yet?   no -> "survived" (red)
  reaps it when scheduled         after: poll 20 ms, up to 5 s
```

A killed pid answers `kill -0` until its new parent reaps it; the test waits for that.

## Goal
`tree_run::tests::tree_run_timed_out_leaves_no_child_alive` stops reading a killed grandchild that has not been reaped yet as a survivor. It still fails on a grandchild that really lives past the deadline.

## Non-goals
No change to `run`, `kill_tree` or `group_alive`: production code never probes a single pid, and the group kill is not what failed. No `ps`-based pass condition.

## Code review
- greengate: backend, lang:rust (unix, tui left out: one test, no output change)

## Behaviour
The test kills a shell whose grandchild is `sleep 30`. The shell dies, so launchd adopts the grandchild, and launchd reaps it some time after SIGKILL. Until it is reaped, `kill(pid, 0)` still succeeds. The test checked once, 100 ms after the kill, and at load 40–60 that was too soon (2026-11-23: "grandchild 56132 survived the deadline").

After the change the test polls `kill(pid, 0)` every 20 ms for up to 5 s, like the sibling `run_output_kills_a_child_left_holding_the_pipe_and_keeps_the_answer` already does for its group. A `sleep 30` that really survived still fails, after 5 s. The loop mirrors the sibling: a deadline of `Instant::now() + 5 s`, then one `assert!`. On timeout, and only then, the test runs `ps -o stat=,ppid=,pgid=` for the pid, so the state shown is the survivor's, sends it SIGKILL and removes the temp directory, then fails with `grandchild {pid} still alive 5 s after the deadline kill; ps stat,ppid,pgid = [{ps}]` (an empty `ps` reads `gone`). A passing run spawns no `ps`. The poll relies on the orphan's new parent reaping it: launchd on macOS, and systemd on the `ubuntu-latest` CI runners, which are VMs.

## Phases
- [x] Phase 1 — revert the uncommitted instrumentation, then poll in the test in `crates/greengate-runtime/src/tree_run.rs`, and write the Resolution in `docs/programmes/follow-ups/f08-tree-run-zombie-survives-deadline.md`.

## Verification
- An instrumented copy of the test (not committed), run 30 times under load made by `yes > /dev/null` on every core (`uptime` read before and after, expected 40 or more): it logs the `ps` state of the grandchild whenever it is still there at 100 ms, and `gone_after_ms`. Expected: every `gone_after_ms` under 5000; record the maximum. Actual: run as the test binary with `--exact --nocapture`, under 48 `yes` workers on 12 cores, load 52 rising to 238: gone by 100 ms in 30 of 30, so no `gone_after_ms` was measured.
- Negative check: with the grandchild made to survive (a `setsid` grandchild that ignores the kill), the fixed test must fail after about 5 s, with the `ps` line in its message. Actual (carried finding: SIGKILL cannot be ignored and macOS has no `setsid`, so the scratch script ran `perl -e 'setpgrp; sleep 30' &`): failed in 8.09 s (3 s deadline + 5 s) with `grandchild 2910 still alive 5 s after the deadline kill; ps stat,ppid,pgid = [SN 1 2910] (a stat Z is a zombie its new parent never reaped, not a process the kill missed)`; `pgrep -lf setpgrp` found nothing after.
- Exit condition of the instrumented run: at least one run shows the grandchild alive at 100 ms and gone before 5 s. If none does, raise the load or the run count before trusting the fix. Actual: not met. Raised both: 10 whole-suite runs of the binary (load 161 falling to 10), 200 concurrent instances (load about 10), 200 concurrent instances under 48 `yes` workers (load 66 to 90 at launch): gone by 100 ms in all 440 instrumented runs.
- The fixed test, run 20 times at load 40 or more (measured with `uptime`): expected 20 passes. Actual: 20 of 20, the test binary run from the crate directory with `--exact`, under 48 `yes` workers, load 68 rising to 170 read before each run.
- `cargo test -p greengate-runtime tree_run`: expected pass. Actual: `cargo test -p greengate-runtime --lib` 981 tests ok (57 s); `--lib tree_run` 7 ok on the final tree.

## Decision log
- 2026-12-04 — poll rather than count state `Z` as gone, because a polled wait also covers a grandchild that is signalled but not yet scheduled to exit, and needs no `ps` spawn under load. Limit: where PID 1 does not reap (a container with no init), the zombie stays and the test fails with stat `Z` in its message.
- 2026-12-04 — the exit condition was not met after raising both load and run count (440 runs, none alive at 100 ms), and the fix ships anyway: the poll only tolerates more (slow reaping, slow signal delivery), the negative check shows a real survivor still fails, and the failure message now records the `ps` state, so the next red run answers the ticket's open question. The Behaviour's zombie mechanism is the hypothesis, not a finding.

## Outcome
The test polls for 5 s and, on a survivor, names its `ps` state, kills it and removes its directory before failing. Whether the 2026-11-23 grandchild was an unreaped zombie or still running is unknown: 440 loaded runs never caught it at 100 ms. The message as shipped adds `(a stat Z is a zombie its new parent never reaped, …)`, `ps unavailable: <error>` and `gone by the time ps ran, ps <status>` (review fixes).

## Implementation review
- implementation-review (opus): round 1 approve-with-changes (tick, exit condition record, negative-check record, kill reason); delta approve-with-changes, kill reason moved to its line; delta 2 approve (36k, 22 s); candidates fine.
- code-review backend (sonnet): round 1 approve-with-changes (Z hint, `gone` wording, ps status), all fixed; delta approve.
- code-review lang:rust (sonnet): round 1 approve-with-changes (`ps` error dropped), fixed; delta approve.
## Full reviews (reference)
Round 1 (sonnet): backend approve-with-changes (17k, 13 s): pid reuse (rejected: the `ps` line tells it apart), verification shape (applied), 5 s vs measured max (rejected: max recorded), revert instrumentation (applied), init/launchd (applied). lang:rust approve-with-changes (16k, 17 s): Linux reaping (applied), mutation check (duplicate of backend's negative check), exit condition (applied), loop shape (applied). tui approve-with-changes (14k, 12 s): message text, `ps` after the poll (applied), `--nocapture` and load generator (duplicates/recorded). unix approve-with-changes (14k, 17 s): `ps` after timeout, SIGKILL and cleanup (applied), EPERM (rejected: same-user sleep), reaping limit (applied).
Round 2 (sonnet): backend approve-with-changes (22k, 10 s), lang:rust approve-with-changes (19k, 8 s), tui approve (17k, 7 s), unix approve-with-changes (18k, 10 s). Carried into implementation: SIGKILL cannot be ignored, so the negative check uses a grandchild that leaves the group (no `setsid` on macOS: `perl -e 'setpgrp; sleep 30'`); a `ps` that fails to spawn reads `ps unavailable`; write the exact verification command in the result.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=7ff83bb80079 -->
