---
status: done
branch: prog/follow-ups/f31-slot-run-exits-with-its-parent
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f31-slot-run-exits-with-its-parent
plan-id: p-01M916D6XWCXNGADEX76HAX14F
---
# f31: a slot run ends with its parent

## Review panel

👉 **Decide:** none — approve if a run that polls its own ppid and traps SIGTERM/SIGHUP is the right owner of its lifetime.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** SIGTERM/SIGHUP to the run take the same stop path; every post-wait write ignores EPIPE; known limits and exit codes stated.
**Verdicts:** round 1 four approve-with-changes; round 2 unix approve, three approve-with-changes; 13 carried; words 1080 → 1582 (×1.46, mostly the two high findings); remove 0, merge 0.
📄 Full reviews: [2026-12-04-slot-run-exits-with-parent.reviews.md](2026-12-04-slot-run-exits-with-parent.reviews.md)

## Picture

```
parent (test, hook, shell)        greengate slot run           command
        |  spawns                     | ppid0 = getppid()          |
        X  SIGKILL                    | poll: child done? ppid?    |
                                      | ppid != ppid0 --> SIGTERM -->X
                                      |   2 s, then SIGKILL; reap
                                      | lease drop: "released" row
                                      | exit (child's status)
                                      | waiting: ppid changed -> leave line,
                                      |   journal "orphaned", exit 129
```

The run watches its own parent while the command runs; when the parent is gone it stops the command, frees the slot and exits.

## Goal
A `greengate slot run` whose parent process exits stops its command, frees
its slot and exits, so no caller's cleanup is the only thing between a kill
and a holder that loops forever (2026-11-26: two holders of the
`a_session_moves_its_own_waiting_job_to_the_head` fixture lived five days
under pid 1). A run that waits in line when its parent exits leaves the line
and runs nothing.

## Non-goals
- No kill of the command's own children: the signal goes to the direct child
  only. Moving the child into a process group of its own would take it out of
  the terminal's foreground group, so Ctrl-C would no longer reach it. A
  command that leaves grandchildren after its own death is a follow-up.
- No change to `greenharness-slots`: its `WaitEnd` enum is public API; the new
  journal word is an outcome string, like `now` and `promoted`.
- No change to hooks or `land`: they do not use `slot run`.

## Code review
- greengate: backend, lang:rust, unix, tui

## Behaviour
"Parent gone" means `getppid()` differs from the value read at the top of
`slot_command`, before any other work. A subreaper (systemd user, tmux)
adopts an orphan under its own pid, so the test is "changed", never "is 1".
Known limit: a parent that dies before that first read is not detected (the
baseline is already 1 or the subreaper's pid); the window is the binary's
start-up, microseconds.
The watch is off when the run starts with ppid 1 (started by init or
launchd directly), and when it starts with SIGHUP ignored: `nohup greengate
slot run -- …` keeps its POSIX meaning of "outlive the session". The
disposition is read with `signal(SIGHUP, SIG_IGN)` and put back at once,
since `posix_signal` avoids `sigaction`'s platform-varying struct; the probe
runs before any child or thread exists, so a SIGHUP lost in between is
harmless. `libc_signal` discards the previous handler today, so a sibling
wrapper returns it; `SIG_ERR` counts as "not ignored". A harness that starts
the run with SIGHUP ignored turns the watch off silently: a known gap,
named in the module doc and `slot run`'s entry in `greengate help`.

- **Running.** `spawn` keeps its three launches (held, inherited, unqueued):
  an orphaned command loops the same whether or not it holds a slot. Instead
  of `cmd.status()` it spawns, then polls `try_wait`, sleeping 1 ms doubled
  up to 50 ms between polls, and reads `getppid()` on each poll. Cost: a
  command's exit is seen at most 50 ms late (a 3 ms command, at most about
  4 ms); polling after the child is reaped never happens, so no pid is
  reused under the signal. When the parent is gone it sends SIGTERM to the
  child, polls up to 2 s, then `Child::kill` (SIGKILL) and reaps it. The run
  then returns the child's status (128 + signal), the lease drops as today
  and journals its `released` row (`spawn` returns the code plus the orphan
  note, and `run` prints it after `drop(lease)`), and only then one line
  goes to stderr: `greengate: parent <pid> exited; stopped '<label>' (killed
  by SIGTERM, exit 143)`, the signal and code as they happened, no backticks
  in the message. A command that traps SIGTERM and exits 0 makes the run
  exit 0; the stderr line is then the only sign of the stop. On the held
  side the journal keeps the crate's plain `released` row: a reason field
  would change `greenharness-slots`' public `Lease`, so the stderr line is
  the only trace of why (accepted).
- **Waiting.** `run` moves from `wait_in_line` to `wait_in_line_paced`
  (ADR-0022's loop, with the caller's pause): the pause sleeps 200 ms as
  today, then breaks when the parent is gone. The waiter leaves the queue, the
  wait is journalled with outcome `orphaned` (no `end`) by the same
  `record_wait_named` call that writes `now` and `timeout`, and the run exits
  129 (128 + SIGHUP), running nothing, after one stderr line `greengate:
  parent <pid> exited; left the line for '<label>', nothing ran`. `run`
  matches `Ended::Caller` apart from `Ended::Line`. The journal's readers
  select by outcome (`reorder.rs` keeps `promoted` only; release rows lack
  `waited_ms`), so an unknown word is skipped, not miscounted. After admission and before the spawn,
  the parent is read once more: gone, the lease drops and nothing runs.
  ADR-0022 lists the ways a wait ends (ceiling, stall, failed poll); this is
  not a new one: a waiter whose caller is gone is the waiter of a killed
  process, which already leaves the line with no `end`. So no amendment, and
  the row carries no `end` field.
- **Signals to the run itself.** SIGTERM and SIGHUP handlers, installed
  through `posix_signal`, only store the signal in an atomic. The poll loop
  and the wait pause read it and take the "parent gone" path: forward that
  signal to the command, 2 s, then SIGKILL; the lease drops and the run
  exits 128 + the signal. Today such a signal ends the run with no
  `released` row and leaves its command running. A SIGHUP ignored at start
  stays ignored. SIGINT is left as it is: Ctrl-C reaches the whole
  foreground group, the command included.
- **Writes after the parent died.** Its stderr is often a pipe nobody reads;
  `eprintln!` panics on EPIPE. Every line `run` writes after it starts to
  wait (the "behind" line and its pointers, the end and refusal lines, the
  orphan lines) goes through one helper that ignores write errors. The workspace keeps `panic = "unwind"`
  (`Cargo.toml`), so the lease drop runs either way.
- **Callers checked.** No caller relies on `slot run` outliving its parent:
  in this repository only tests start it (`busy_defers.rs`, `slot_run.rs`);
  relais and greenbelay sources name no `slot run`.

Exit codes, listed in the module doc and the changelog fragment: the command's status; 75 at --max-wait; 129 orphaned while waiting; 128 + signal when the command was stopped. The stderr line tells a stop from the command's own exit.

## Phases
- [x] Phase 1: `posix_signal.rs` gains `getppid`, `kill`, `SIG_IGN`,
  `SIG_ERR` and a `signal` wrapper that returns the previous handler;
  `slot_cmd.rs` gets the parent watch, the SIGTERM/SIGHUP flag handlers, the
  paced wait, the error-ignoring writer with its unit test, its module doc
  and `slot run`'s entry in `greengate help` (`main.rs`); six integration tests in
  `crates/greengate/tests/it/slot_run.rs`; a changelog fragment under
  `changes/`; the ticket's Resolution.

## Verification
- New test, held side: a `sh` parent starts `slot run -- sh -c '<writes its
  pid>; while :; do sleep 0.1; done'` in the background and prints its pid;
  once `slots --json` shows `"held":1`, the test SIGKILLs the parent. Expected,
  polled with a 10 s deadline: the slot-run pid and the command's pid answer
  `kill -0` no more, `slots --json` shows `"held":0`, `waits.jsonl` has
  exactly one `"outcome":"released"` row. A Drop guard SIGKILLs both pids if
  the test fails. Actual: `a_run_ends_with_its_parent_while_it_holds` passes.
- New test, waiting side: a holder holds the one slot (released by file); a
  second `slot run` waits under a `sh` parent that is SIGKILLed once
  `"waiting":1`. Expected within 10 s: `"waiting":0`, one `"outcome":"orphaned"`
  row, its command never ran (its marker file absent). Actual:
  `a_waiting_run_leaves_the_line_with_its_parent` passes.
- New test, dead stderr: the held-side test again, with the run's stderr a
  pipe whose read end the test closes before the SIGKILL; expected the same
  journal rows. A unit test writes through the helper to a closed pipe and
  expects no panic. The run's own exit status cannot be read (its parent is
  dead), so the unit test is what proves the EPIPE path. Actual:
  `a_run_with_a_dead_stderr_still_frees_its_slot` and the unit test
  `a_line_to_a_closed_pipe_is_dropped_without_a_panic` (a `BrokenPipe`
  writer) pass.
- New test, signal: `kill -TERM` to a holding `slot run`; expected its
  command gone and one `released` row within the 10 s deadline. Actual:
  `a_signalled_run_stops_its_command_and_frees_its_place` passes, with a
  second case for a waiting run (`"waiting":0`, one `orphaned` row).
- New test, nohup: the same parent with `trap '' HUP` before it starts `slot
  run`; after the SIGKILL the run shows `"held":1` on every poll for 2 s (the test fails on the first `0`), and ends
  when its release file is written. Actual: passes.
- Mutation check: with the watch made to return "parent here" always, the
  held-side and waiting-side tests fail; with the SIGHUP probe forced to "not ignored", the nohup test fails. Actual: `slot_run` with the parent check made
  `filter(|_| false)`: 3 failed (held, waiting, dead stderr); with
  `hangup_ignored` forced false: 1 failed (nohup); with `STOPPED_BY` never
  read: 1 failed (signal). Source restored, `cmp` identical.
- New test, a command that ignores the stop (code review, after the
  rebase): the command runs `trap '' TERM`, then `kill -TERM` to the run;
  expected the command still alive at 500 ms, then the run and the command
  gone, `"held":0` and one `released` row within 10 s. Actual:
  `a_command_ignoring_the_stop_is_killed_after_the_grace` passes; with
  `child.kill()` removed from `stop_child` it fails ("not within 10 s: the
  run and its command are gone"). Source restored. `Watch::start` now also
  resets `STOPPED_BY`.
- `cargo test -p greengate --test it slot_run` and `cargo test -p
  greengate-runtime --lib slot_cmd` pass; clippy clean. Actual: 22 and 11 passed
  before the rebase, 23 for `slot_run` after it; `cargo clippy --workspace
  --all-targets -D warnings` and `cargo fmt --check` clean; `cargo clippy -p
  greengate-runtime --target x86_64-pc-windows-gnu -D warnings` clean after the
  `cfg(unix)` gates (it failed with 3 errors before them). relais's checks
  (fmt, clippy, cargo-test, no-deps) passed on its candidate.
- Piloted: in a terminal, `sh -c 'greengate slot run -- sh -c "while :; do
  sleep 1; done" & sleep 1; kill -9 $$'`, then `kill -0` on the command's recorded pid fails
  within a second and `greengate slots` holds nothing. Actual (built
  binary, scratch slot dir, command pid written to `/tmp/f31.pid`): command
  gone, `"held":0`, rows `admitted` then `released`, stderr `greengate:
  parent 63726 exited; stopped 'sh -c echo $$ > /tmp/f31.pid; while :; do
  sleep 1; done' (killed by SIGTERM, exit 143)`.
- Piloted, waiting side (implementation review): a holder takes the one
  slot; `sh -c 'greengate slot run -- touch /tmp/f31.ran & sleep 3; kill -9
  $$'`. Actual: `"waiting":0`, rows `admitted` (the holder) then
  `orphaned`, `/tmp/f31.ran` absent, stderr `greengate: parent 6955 exited;
  left the line for 'touch /tmp/f31.ran', nothing ran`.

## Decision log
- 2026-12-04: the run owns its lifetime (the ticket's first answer), not the
  caller: a caller killed with SIGKILL runs no cleanup, so a watch in the
  child is the only place the rule can live.
- 2026-12-04: poll `try_wait` with a backoff rather than a watcher thread
  beside a blocking `wait`: a thread's SIGTERM can race the reap and hit a
  reused pid; the backoff costs at most 50 ms on a long command.
- 2026-12-04: SIGHUP ignored at start turns the watch off, so `nohup` stays
  the way to detach a run on purpose.
- 2026-12-04: implemented through relais (run-661d37036a983-856d, sonnet,
  2 attempts, accepted). The candidate did not build for Windows, a CI
  target (`posix_signal` is `cfg(unix)`); fixed by hand: the watch, the
  probe, `kill` and `signal_of` are `cfg(unix)`, elsewhere the watch is off
  and the exit-code numbers are local constants.
- 2026-12-04: round-2 carried findings applied in code: the signal path's
  line names the signal (`got SIGTERM; …`), a signalled wait journals
  `orphaned` and exits 128 + signal, the helper takes `&mut impl Write`,
  the signal test has a waiting case.

## Outcome
A `slot run` ends with its parent and with SIGTERM or SIGHUP: running, it
stops its command and frees the slot (`released`); waiting, it leaves the
line (`orphaned`) and runs nothing. `nohup` and a ppid-1 start keep the old
lifetime. The command's own children are not signalled (non-goal).

## Implementation review
- implementation-review (opus): round 1 approve-with-changes, kill(2) discard explained (blocking) and waiting side piloted, fixed (102k, 111 s); delta approve-with-changes, plan wording fixed; same-line comment deliberate: the reason sits on the line above inside the same `unsafe` (45k, 67 s); candidates fine.
- backend (sonnet): round 1 approve-with-changes, failed `try_wait` now kills and reaps, pipe and race notes added (43k, 35 s); delta approve (14k, 9 s).
- lang:rust (sonnet): round 1 approve-with-changes, pid cast, docs and `# Safety` fixed; tuple and literals 2/9 deliberate: printed once, `posix_signal` is unix-only (37k, 25 s); delta approve (15k, 10 s).
- unix (sonnet): round 1 approve-with-changes; trapped-signal exit 0 and grace deliberate, per the plan (37k, 29 s); delta approve-with-changes, exit codes deliberate: listed in `greengate help` and the module doc (15k, 10 s).
- tui (sonnet): round 1 approve-with-changes, usage error trimmed; hint, label order and help density deliberate: plan wording (29k, 16 s); delta approve (14k, 7 s).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=8cb6730426d6 -->
