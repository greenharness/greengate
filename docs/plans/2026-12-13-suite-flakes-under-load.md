---
status: done
branch: prog/follow-ups/f198-greengate-suite-flakes-under-load
repos: [greengate]
ticket: decisions:follow-ups/f198-greengate-suite-flakes-under-load
adrs: []
plan-id: p-01M9QGFR6ZJWDF258EJG36HZNP
---
# Two suite tests stop assuming an idle host

## Review panel

👉 **Decide:** none — approve if load-proof test waits, plus a margin and a filed follow-up for unreproduced flakes, answer f198.
📍 greengate · 1 phase · next: the test edits, then the loaded-host runs. Panel: backend, lang:rust, tui, unix (sonnet); codex: not run (drive session).
**Changed by review:** a drop guard reaps `yes` on every exit; a named load generator and old-vs-new red proofs; item 3's file scope.
**Verdicts:** round 1 4 approve-with-changes; round 2 3 approve-with-changes, 1 approve; 9 carried; words 777 → 990 (×1.27, high findings exempt).
📄 Full reviews: [2026-12-13-suite-flakes-under-load.reviews.md](2026-12-13-suite-flakes-under-load.reviews.md)

## Picture

none: two test edits, nothing with a shape to draw

## Context

decisions' follow-up f198 asks, for the tests that failed under host load
during the project-modes builds (2026-12-02 and 03, load 20 to 55) and in CI,
which are timing assumptions, which are real races, and what fixes each.

The local logs of those builds are gone with their worktrees. CI history,
2026-11-29 to 2026-12-13 (610 runs, every failed attempt's own log), names:

| Test | CI failures | Cause | Status |
|---|---|---|---|
| `busy_defers::a_commit_never_defers_behind_its_own_checks` | 2, ubuntu, 12-04, both green on rerun | a first check's grant not yet visible when `slotWait` ended (admission-lock miss); greengate f47 reproduced it | mitigated by #644 (f28) and #661 (f48), merged 12-04/05; none since. f47 holds the policy question |
| `busy_defers::a_rehearsal_hands_its_slot_to_the_next_heavy_gate` | 0 (local, load 128) | a `took < 9 s` clock | fixed by #644: proved by journal events |
| `git::probe_tests::a_stdout_held_open…` | 5, macOS and ubuntu, 12-03/04 | a real race: a concurrent test moved the process cwd into a tempdir that was then deleted, git exited 128 | fixed by #620 (f23), #654 and #665 (f42); every failing head predates #620; none since |
| `rehearsal::stop_cancels_the_worker_and_removes_its_snapshot` | 0 (local) | a fixed 2 s gate could finish before `--stop` | fixed by #634 (f16) |
| `staged_only` (Windows) | 0 | not a failure: `the_second_signal_flag_is_disarmed_when_the_guard_drops` prints a caught panic line in every green log | nothing to fix |
| `tree_gates` (local) | 0 | see Phase 1 | this plan |
| `proctree` (local) | 0 | see Phase 1 | this plan |
| `cluster_gates::interrupted`, a kubectl timeout (local) | 0 | not named: no log kept | this plan reproduces or files |
| `flows::declared::the_declared_journey` (180 s, local) | 0; "running for over 60 seconds" on Windows and macOS | one flow of about seventy hooked commits; no 180 s bound exists in greengate's suite, so the timeout was the caller's | no change |

## Phases

- [x] Phase 1 — the two tests: `crates/greengate-runtime/src/proctree.rs`, `crates/greengate/tests/it/tree_gates.rs`; item 3 is an investigation that edits `crates/greengate/tests/it/cluster_gates.rs` only if a failure is reproduced and its fix is test-only

1. `proctree::tests::the_platform_sees_a_burning_child_and_its_reaped_time`
   (renamed `the_platform_carries_a_reaped_childs_cpu`) runs `yes` for one
   fixed second of wall time and asserts the reaped child carried at least
   500 ms of CPU. At load 55 on 12 cores, a second of wall gives `yes` about
   a fifth of a core: a timing assumption. The child is now a perl loop
   that exits once its own `times` (the kernel's rusage, no proctree
   conversion) reads 700 ms of CPU; the test waits for it to exit (200 ms
   polls, 120 s cap, silent until then) and keeps the 500 ms and 60 s
   assertions, so a mach-ticks-as-ns bug still fails. The child sits behind
   a drop guard that kills and reaps it on every exit path. Its snapshots
   use a 30 s walk deadline: the shipped 500 ms deadline can return
   `Partial` on a loaded Linux host, which says nothing about the time
   units under test.
2. `tree_gates::a_gate_runs_behind_a_long_check_and_is_skipped_when_nothing_covers_it`
   covers a 2 s gate with a 3 s check, at clock scale 0.25: 0.25 s of real
   headroom before the 1 s slack, which a loaded host's late start uses up
   ("still running when the commit was ready", unstamped). Its sibling
   `an_unmeasured_covering_check_counts_as_cover` failed the same way and
   #546 widened its cover to 6 s; this one is widened to match. The wider
   cover is a margin, not a fix: scaled time still races the scheduler
   (ADR-0040), and the proper fix is f18's. This is
   greengate f18's first suspect; f18 stays that programme's to close.
3. `cluster_gates::interrupted`: run the module repeatedly on this host
   while it is loaded, keeping each failure's output. A failure reproduced
   gets its cause and fix here; none reproduced goes to the inbox as a
   follow-up naming the suspects (the 30 s `Held::start` wait, the 4 s
   `ends_by` after a second signal, the 20 s `CALL_SECS` on a fake that
   sleeps 8 s) and asking for the next failing run's output, with the command to run: `cargo test -p greengate --test it cluster_gates::interrupted -- --nocapture`, keeping stdout and stderr.

## Verification

- Load: busy-loop processes numbering at least 4 times the core count, with
  the load average recorded before and after each batch.
- Red proof for item 1: 10 runs each of the old and the new test under that
  load. The old one fails its 500 ms assertion in k of 10 (k recorded); the
  new one passes 10 of 10. Recorded as input → expected → actual.
- Item 2: `tree_gates::a_gate_runs_behind` with the 3 s cover and with the 6 s
  cover, 10 runs each under the same load; the 6 s cover passes 10 of 10.
- Item 3: `cluster_gates::interrupted` 10 runs under load; result recorded.
- After a forced failure of item 1 (cap lowered to 1 s, reverted) and after
  item 3's runs, `pgrep -x yes` and `pgrep -f FAKE_KUBE` find no stray
  process the tests started.
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all --
  --check` are clean; `git diff --stat origin/main` names only the two test
  files (three if item 3 reproduced a fix) and this plan.

### Results (input → expected → actual)

Host: 6 cores, 12 threads. "Old" is main's code (a prebuilt test binary of
another worktree on main's version of both tests); "new" is this branch.

- Item 1, old, host load 120–128 → fails → 10 of 10 failed, reaped 127–345 ms.
- Item 1, old, 48 busy loops, load 106–209 → fails → 10 of 10 failed,
  reaped 108–164 ms. New, same batch → passes → 10 of 10, 5–8 s each.
- Item 1, first version (stop on proctree's reading), load 41–52 → passes →
  10 of 10, 1–2 s each. Cap forced to 0 s (not the planned 1 s: it fails on
  the first poll, the same path) → the message and no `yes` left → "`yes`
  reached only 0 ms of CPU …"; `pgrep -x yes` 0 before, 0 after.
- Item 1, final version (the child stops on its own clock, see the
  Decision log), 48 busy loops, load 56–160 → passes → 10 of 10, 6–7 s each;
  `pgrep -x perl` 0 after.
- Item 1, final version with a unit bug injected (`to_ns` divided by 24,
  as mach ticks read as ns on Apple Silicon; restored after) → fails →
  "reaped child CPU only 29 ms".
- Item 1, renamed `the_platform_carries_a_reaped_childs_cpu`, once → passes
  → ok, 0.85 s. Its cap path was not forced on the perl version; the guard
  is the one the forced `yes` run proved.
- Item 2, old, host load 165–240 → fails at least once → 1 of 10 failed at
  `tree_gates.rs:575`: "slowish — still running when the commit was
  ready", unstamped. This names one of greengate f18's two tests.
- Item 2, 48 busy loops, load 195–355 → new passes → new 10 of 10, old
  10 of 10 in the same batch. New at load 41–52: 10 of 10.
- Item 2 wall time → about +2 s → median 19.9 s new against 17.2 s old.
- Item 3, old = new code, load 190–235 → recorded → `interrupted::` alone
  10 runs, 40 of 40 tests pass, 11–12 s each; the whole `cluster_gates::`
  module 3 runs, 29 of 29 each, 140–151 s. Not reproduced: filed to
  greengate's inbox with the suspects and the command to keep the output.
  `pgrep -f FAKE_KUBE` 0 after the runs.
- `cargo fmt --all -- --check` → clean → exit 0. Clippy on the two crates
  this touches, not the whole workspace: `cargo clippy --locked -p
  greengate-runtime -p greengate --all-targets --features
  greengate-runtime/test-hooks -- -D warnings` → clean → exit 0, and again
  on `greengate-runtime` after the final version → exit 0. CI runs the
  workspace.
- Builds and runs went through `greengate slot run`; three small
  single-crate builds used `--now` while the queue waited on stalled
  holders at host load 13–28.
- `git diff --stat origin/main` → the two test files and this plan, with its
  `.reviews.md` sidecar → as expected.

### Decision log

- 2026-12-13, implementation review round 1 (blocking): stopping the burn on
  proctree's own reading of the child made the test blind to a unit bug,
  since target and reaped total shrink together. The child is now
  `perl -e '1 while do { my @t = times; $t[0] + $t[1] } < 0.7'`: it stops on
  the kernel's rusage, with no proctree conversion, so item 1's "a
  mach-ticks-as-ns bug still fails" holds (proved by the injected bug
  above). Item 1's polling of the child's CPU is gone; the 120 s cap now
  bounds the wait for the child to exit.

## Implementation review

- implementation-review (opus): rework → approve-with-changes → approve. Fixed: the burn stopped on proctree's own reading (blocking); same-line discard reasons; plan item 1; rename. 54k+32k+26k, 134+47+56 s.
- code-review lang:rust (sonnet): approve ×3. Fixed: `try_wait` errors panic; no `unwrap_or(0)`; guard moved to the top. 32k+15k+14k.
- Carried: the perl version's cap path is not forced (the guard is unchanged from the forced `yes` run).

## Non-goals

- greengate f47's admission-policy question (ADR-0022): the person's.
- Splitting `flows::declared::the_declared_journey`: it has no wall bound of
  its own and never failed in CI.
- Closing greengate's f18 ticket: its Handoff asks for a failing run's
  test names, and this plan does not reproduce them.

## Code review

- greengate: lang:rust (backend, unix, tui left out: two test files, no shipped code, output or CLI change)

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=d0e7cc96d391 -->
