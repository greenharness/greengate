---
status: active
branch: prog/follow-ups/f86-slot-run-fails-under-workspace-load
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f86-slot-run-fails-under-workspace-load
plan-id: p-01MAESETJCHXNGA86FD5NQG21Q
---
# f86: slot_run tests set their own signals

## Review panel

👉 **Decide:** none — approve if resetting SIGHUP and SIGINT per test child is the right seam.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** the ticket records six verdicts; a regression test for the reset; a non-interactive `nohup` check.
**Verdicts:** round 1: 4 approve-with-changes; round 2: 4 approve; codex approve-with-changes; 2 carried; words 503 → 756 (×1.50, verdict recording and regression test).

## Picture

```
f81:  nohup cargo test &      SIGHUP, SIGINT ignored
        it (test binary)      inherits both
          greengate slot run  parent watch off, SIGINT stays ignored
                              5 tests wait for a stop that must not happen

after: configure() resets both signals to default in each child
```

The launcher's ignored signals reach the tests today and stop at
`configure` after the change.

## Goal

Ticket f86: each of the six `slot_run::` failures of f81 gets a verdict, and the tests that failed for a test-side reason are fixed in the tests. No product code changes.

## Findings (measured 2026-12-22, `85b3f6167`)

- f81 started the suite as `(nohup cargo test … &)`. `nohup` ignores SIGHUP; a `&` job of a non-interactive shell ignores SIGINT.
- `slot run` turns its parent watch off when SIGHUP is ignored (`Watch::start`), and leaves an ignored SIGINT ignored. Both are intended.
- `(trap '' HUP INT; <it binary> slot_run::)`: 5 failed of 35, with f81's messages. Without the trap: 35 passed at load 640, and the whole `it` binary passed 1054 of 1054 at load 600.
- Inherited signals: `a_run_ends_with_its_parent_while_it_holds`, `a_run_with_a_dead_stderr_still_frees_its_slot`, `a_waiting_run_leaves_the_line_with_its_parent` (HUP); `a_signal_while_queued_exits_130_or_143_with_the_rerun_line`, `sigint_after_admission_is_not_a_stopped_wait` (INT).
- Load: `a_signalled_run_stops_its_command_and_frees_its_place`. f81's log says `not within 10 s: the slot is held`, the first wait, before any signal. It passes with HUP and INT ignored. It did not fail in 40 more runs under 200 `yes` processes (load 190 to 418), so it is not reproduced; the verdict rests on f81's message. The ticket's Resolution quotes that message, says which log it came from, and marks this verdict as inferred, not reproduced. `until_held` bounds the same state at 30 s.

## Phases

- **Phase 1**: in `crates/greengate/tests/it/slot_run.rs` (the only code file), the tests set their own signals and wait 30 s; `docs/programmes/follow-ups/f86-slot-run-fails-under-workspace-load.md` records the verdicts.
  - The ticket's Resolution gets one verdict and its evidence for each of the six tests.
  - `configure` (shared by `amont()` and the `sh` parent) adds a `pre_exec` that sets SIGHUP and SIGINT to `SIG_DFL` in the child. It declares `extern "C" { fn signal(sig: i32, handler: usize) -> usize; }` inside `configure`'s body (the module already has a `fn signal` helper), as `install.rs` declares `geteuid`; no new dependency. A `SIG_ERR` (`usize::MAX`) return becomes `Err(std::io::Error::last_os_error())`. The closure makes only that async-signal-safe call. A test that wants a signal ignored still says `trap ''` inside its own `sh`, which runs after. A run started by `start_parent_with` gets SIGHUP at default, but `sh` ignores SIGINT again for its `&` job (POSIX XCU 2.11), so no test may send INT to such a run.
  - `within_10s` becomes `within_30s` with a 30 s deadline and message, matching `until_held` and `until_waiting`. A passing run is no slower: it polls.
  - A new test, `a_configured_child_gets_default_signals`, re-runs `std::env::current_exe()` as `sh -c "trap '' HUP INT; exec \"$0\" --exact slot_run::a_configured_child_gets_default_signals"`, with an env var marking the inner run. The inner run starts `sh -c 'kill -HUP $$; echo survived'` and the INT equivalent through `configure`, and asserts each ends by signal 1 and 2. The outer run asserts success and `1 passed` in the output, since a filter that matches nothing also exits 0. Without the `pre_exec` it fails from any launcher.

## Non-goals

- No change to `slot run`, the slot queue or their signal rules.
- No change to other test modules: f81 and today's runs show no failure there.

## Code review
- greengate: lang:rust, unix (backend left out: a test-only change with no new interface; tui left out: no output change)

## Behaviour

No user-visible change. `cargo test` gives the same `slot_run` result whether it is started from a terminal, under `nohup`, or as a background job.

## Verification

- `(trap '' HUP INT; cargo test -p greengate --test it -- slot_run::)`: 5 failed of 35 before (observed), 36 passed after.
- `cargo test -p greengate --test it -- slot_run::` without the trap: 36 passed.
- With the `pre_exec` removed, `a_configured_child_gets_default_signals` fails.
- `sh -c 'nohup cargo test -p greengate --test it -- slot_run:: >"$1" 2>&1 & wait $!' sh <log>` (a non-interactive shell, so SIGHUP and SIGINT are both ignored): exit 0 and `<log>` shows 36 passed.
- `a_nohup_run_outlives_its_parent` and `an_ignored_sigint_stays_ignored_for_the_command` pass in all three.
- Under 200 `yes` processes, `cargo test -p greengate --test it -- slot_run::` run 10 times: expected 36 passed each time; record the load and the actual counts. This checks for no regression under load; it does not prove the 30 s bound fixes f81's failure, which was not reproduced.

## Full reviews (reference)

- backend: round 1 approve-with-changes (ticket verdicts, inferred load verdict, loaded run, nohup command), 41k, 63 s; round 2 approve, 34k, 114 s.
- lang:rust: round 1 approve-with-changes (regression test, extern placement), 38k, 91 s; round 2 approve, 49k, 22 s.
- unix: round 1 approve-with-changes (nohup command, SIGINT `&` limit), 41k, 80 s; round 2 approve, 28k, 39 s. Carried: the re-run test passes `current_exe()` as the `sh` `$0` operand.
- tui: round 1 approve-with-changes (nohup log), 18k, 15 s; round 2 approve, 15k, 6 s.
- codex: approve-with-changes. Carried: the queued-signal test holds the slot with `hold_the_slot` (released after the assertions), not `sleep 6`.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=6273091f6d80 -->
