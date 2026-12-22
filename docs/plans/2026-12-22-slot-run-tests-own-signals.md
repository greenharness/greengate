---
status: done
branch: prog/follow-ups/f86-slot-run-fails-under-workspace-load
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f86-slot-run-fails-under-workspace-load
plan-id: p-01MAESETJCHXNGA86FD5NQG21Q
---
# f86: slot_run tests set their own signals

## Review panel

👉 **Decide:** none — approve if resetting SIGHUP and SIGINT per test child is the right seam.
📍 greengate · 1 phase · done, one PR. Panel: backend, lang:rust, tui, unix (sonnet), codex.
📄 Full reviews: `2026-12-22-slot-run-tests-own-signals.reviews.md`.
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

## Verification results

- `trap '' HUP INT`: expected 36 passed, got 36 passed (5 failed of 35 before).
- Plain, and `sh -c 'nohup … & wait $!'`: 36 passed each; the nohup and ignored-SIGINT tests passed in all three.
- `pre_exec` removed: the new test failed with `HUP: survived`; restored, it passed.
- Under 200 `yes` processes: 10 runs, 36 passed each, load 130 to 713.
- `cargo fmt --check` and `cargo clippy -p greengate --all-targets`: exit 0.
- The `nohup` command's exit status was 0.
- Wait limit: 5 full `it` runs, 1056 of 1056 passed each, load 35 to 360; the slowest of 155 `within_30s` waits took 1.6 s, so 30 s is over twice it.

## Implementation review

- implementation-review: approve-with-changes; 30 s measured, inferred cause worded as such, log, exit status, status: all fixed; 91k, 73 s.
- code-review lang:rust: approve, no findings; 52k, 31 s.
- code-review unix: approve, no findings; 49k, 46 s.
- Delta: approve; one optional comment wording, deliberate: wording, after the Delta; 42k, 27 s.

## Decision log

- Added from codex review: the queued-signal test holds the slot with `hold_the_slot`, not `sleep 6`, so the holder outlasts the waiter on a slow host.
- relais could not price its worker model (`native_unpriced`), so the change was made by hand.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=6273091f6d80 -->
