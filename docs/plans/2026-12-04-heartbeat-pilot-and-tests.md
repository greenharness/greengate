---
status: done
branch: prog/follow-ups/f21-heartbeat-pilot-and-tests
repos: [greengate]
adrs: [ADR-0022]
ticket: greengate:follow-ups/f21-heartbeat-pilot-and-tests
plan-id: p-01M90MZWF4KK3DDTAPWZH78TFM
---
# f21: heartbeat pilot and tests

## Review panel
👉 **Decide:** none — approve if a real transcript line, one arms test and two stream-released stderr tests close f21.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** holder released on the beat line read from stderr; redacted pilot line with session id; exact seam expression.
**Verdicts:** round 2: 2 approve, 2 approve-with-changes; codex approve-with-changes; 6 carried; words 744 → 921 (×1.24); remove 0, merge 0.
📄 Full reviews: [2026-12-04-heartbeat-pilot-and-tests.reviews.md](2026-12-04-heartbeat-pilot-and-tests.reviews.md)

## Picture

```
t20 (#547) left                     this branch
live pilot: not run         --->    a real queued hook's line (2026-12-01,
                                    greengate 6.10.0) in t20's Outcome
WayOut::for_snapshot arms   --->    one unit test: true -> Withheld,
  untested                          false -> Offered
heartbeat stderr through    --->    two busy_defers tests: a held slot, a
  Stage::begin untested             queued gate, the beat on stderr, with
                                    and without GREENGATE_REHEARSAL
first beat at 60 s real     --->    first beat at scaled(60 s) in the test
  in every build                    build only (15 s at scale 0.25)
```

Each of the three gaps the ticket names, before and after, and the one seam
the stderr tests need.

## Goal

The queued heartbeat (t20, #547) shipped with three checks missing. After this
branch, t20's plan Outcome holds a real queued hook's heartbeat line instead
of "live pilot: not run", each arm of `WayOut::for_snapshot` has a test, and
an integration test reads the heartbeat line off a real queued hook's stderr,
in a rehearsal snapshot (way out withheld) and outside one (way out offered).

## Non-goals

- No change to what the heartbeat says, nor when it beats in a release build.
- The per-check wait bound is f20's (open on its own branch). The new tests
  assert only the fragments f20 keeps: `for a host slot (greengate.hostSlots
  1)`, `defers to CI in at most`, and the skip clause's presence or absence.
  They never assert `(greengate.timeout)` or the time left.
- No changelog fragment: the beat moves only under `test-hooks`.
- No new scratch pilot that holds the machine's real host slots: other
  sessions' suites queue on them.

## Code review

- greengate: lang:rust, backend (backend for the test-build cadence seam; unix and tui left out: no flag, output or text changes)

## Behaviour

1. **Live pilot.** Session transcripts on this machine carry real queued
   hook lines since greengate 6.x (which contains 7aa8f87e). Only its `still running:` line
   (never an announce line, which carries a log path) is pasted into the t20
   plan's Outcome, any home path or user name redacted as `<redacted>`, with
   its provenance (date, repository, check, greengate version, transcript
   session id, not the transcript's path), and its Verification row "Live pilot: not run" is
   replaced by what it shows: a first beat with the kill rule before the way
   out, as the plan said.
2. **Arms.** A unit test in `live.rs`: `WayOut::for_snapshot(true)` is
   `Withheld` and `for_snapshot(false)` is `Offered` (by `matches!`; no
   derive added). It sits beside the `WayOut::Withheld` test, away from
   `a_queued_note_counts_down_to_the_ceiling`, which f20 edits.
3. **Cadence seam.** `heartbeat` compares `ran >= clock::scaled(Duration::from_secs(s.next_beat))`
   instead of `elapsed >= s.next_beat`, like `ANNOUNCE_SECS` three lines
   above it. `next_beat` stays in unscaled seconds (60 × n), so first-beat
   detection (`next_beat == HEARTBEAT_SECS`) is unchanged, and the row's
   `elapsed` stays real seconds (a test-build first beat reads `15s`). `clock::scaled` is the identity outside the
   `test-hooks` feature, so a release build beats at 60 s as before. The
   `.cargo/config.toml` comment and the `clock.rs` doc list the beat among
   the scaled waits.
4. **Stderr tests** in `crates/greengate/tests/it/busy_defers.rs`, on its
   `Holder`, `slot_dir` and `hook` fixtures: one slot, held; a `block heavy`
   pre-push gate with `set onBusy wait` and `set timeout 600`; the hook's
   stderr read line by line on a thread, and the holder dropped once a
   `still running:` line naming `for a host slot` arrives, or at a deadline
   of `common::scaled` 90 s (22.5 s at scale 0.25), never a literal. The
   `Holder` drops by RAII on every path, a panic included; `release_after`
   and its 3 s stay as they are for their callers. Each test has its own
   `slot_dir`, so the two run in parallel: about 15 s each at scale 0.25,
   80 s were the scale unset, so a test whose `common::scaled(60 s)` exceeds
   30 s fails at once. Assertions print the captured stderr, and assert no
   elapsed text.
   - with `REHEARSAL` (`GREENGATE_REHEARSAL=1`, `GREENGATE_ON_BUSY=wait`):
     stderr has a `still running:` line with `for a host slot
     (greengate.hostSlots 1)` and `defers to CI in at most`, and no `skip
     the queue`;
   - without it (no `GREENGATE_ON_BUSY` set): the same line ends with `; skip the queue: rerun with
     GREENGATE_ON_BUSY=now`.
   Both exit 0 once the slot frees.

## Phases

- [x] Phase 1: the pilot line in t20's plan, the arms test, the cadence seam,
  the two stderr tests, the ticket's Resolution. Files: `crates/greengate-runtime/src/live.rs`, `crates/greengate-runtime/src/clock.rs`, `.cargo/config.toml`, `crates/greengate/tests/it/busy_defers.rs`, `crates/greengate/tests/timing.rs` (added after CI, see Decision log), `docs/plans/2026-11-27-queued-heartbeat-names-ceiling.md`, `docs/programmes/follow-ups/f21-heartbeat-pilot-and-tests.md`.

## Verification

- Pilot: the pasted line equals the transcript's line byte for byte at the
  commit, apart from marked `<redacted>` spans → observed: extracted by
  script from session `e435bd0c` (2026-12-01 04:27 UTC) and pasted as is; it
  holds no path or user name, so nothing is redacted.
- Arms: `cargo test -p greengate-runtime --lib way_out` passes; swapping the
  two arms in `for_snapshot` fails it (checked once by hand, then restored)
  → observed: pass; with the arms swapped,
  `the_way_out_is_withheld_in_a_snapshot_and_offered_elsewhere` failed on
  `matches!(WayOut::for_snapshot(true), WayOut::Withheld)`.
- Stderr: `cargo test -p greengate --test it busy_defers::a_queued` passes
  both tests; with the cadence seam reverted they fail on the missing beat
  → observed: both pass in about 20–24 s together; with the seam reverted,
  both failed with `no queued heartbeat` (at the 90 s deadline and again at
  160 s).
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
  warnings` on the pinned toolchain; `busy_defers` and the `live` unit tests
  pass whole → observed: rustc 1.94.1, fmt clean, clippy clean.
- The seam moves the beat in every `test-hooks` build: `cargo test --workspace`
  passes whole, and a grep of `crates/greengate/tests` for stderr assertions
  (`stderr` with `is_empty` or a line count) finds none that a beat at 15 s
  real time could break → observed: `cargo test --workspace` passed (959 s);
  the grep found no assertion on heartbeat absence or exact stderr. Both miss
  `#[ignore]`d tests: CI's `load` job found one (Decision log).
- `make test-load` (`cargo test -p greengate --test timing -- --ignored`):
  the load set passes with a beat inside the 15 s chatty run → observed:
  pass, 113 s, after the `timing.rs` fix.

## Decision log

- 2026-12-04 — the pilot is a real line from a session transcript, not a
  scratch run on held slots: it is what the ticket asks for, and holding the
  real slots would stall other sessions.
- 2026-12-04 — from review: the fixture sets `timeout 120`, not 600, so a
  regression fails within two minutes (Codex's completion bound); the beat
  deadline is a scaled 160 s, not 90 s, since the release follows the beat
  line and the wider deadline costs nothing on a pass (backend, 40 s real,
  still under the 60 s real beat of a reverted seam); the gate writes a
  marker and the tests assert it ran and did not defer (Codex).
- 2026-12-04 — CI's `load` jobs (#640) caught what the stderr-assertion grep
  missed: `timing::a_chatty_check_outlives_the_idle_budget` (ignored locally,
  run by `make test-load`) runs 15 s, so the scaled first beat now prints in
  it, and its `!says("killed")` matched the beat's kill rule. It now asserts
  the kill's own words, `printed nothing`; `make test-load`'s set passes
  locally (113 s).

## Implementation review
- implementation-review (opus): approve after three rounds and a rebase delta; then, on the CI-fix tree, approve-with-changes; fixed: Verification rows for ignored tests and `make test-load`, `timing.rs` named in Phase 1. 200k, 180 s in all.
- lang:rust (sonnet): approve-with-changes, then approve (delta, rebase, CI-fix tree); fixed: `clock.rs` reflow, bounded stderr hand-over, `Queued` struct; deliberate: the narrower `printed nothing` assert, since `run.passed()` is asserted beside it. 109k, 50 s.
- backend (sonnet): approve, then approve-with-changes on the CI-fix tree; deliberate: lossy-UTF-8 read (greengate's stderr is sanitized text), timeout-vs-EOF in the panic text, and the elapsed-figure comment (the plan's Behaviour 3 states it). 93k, 54 s.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=f276df688b06 -->
