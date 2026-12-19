---
status: done
branch: prog/follow-ups/f70-detached-slot-run-ends-on-stall
repos: [greengate]
adrs: [ADR-0022, ADR-0028]
ticket: greengate:follow-ups/f70-detached-slot-run-ends-on-stall
plan-id: p-01MA6MCG2QFJNPZWGG32E0429Y
---
# A detached slot run ends on a stalled line

## Review panel

👉 **Decide:** none — approve if a worker behind one long, quiet holder may end at 300 s and be rerun.
📍 greengate · 2 phases · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** the trade-off stated in Goal; every 1800 site listed; unit cases for `--wait 200`, a bad seam and distinct end messages.
**Verdicts:** round 2: 2 approve, 2 approve-with-changes; codex approve-with-changes; 8 carried; words 724 → 1026 (×1.42, kept in a drive: each addition names a test); remove 0, merge 0.
📄 Full reviews: [2026-12-19-detached-slot-run-ends-on-stall.reviews.md](2026-12-19-detached-slot-run-ends-on-stall.reviews.md)

## Picture

```
slot run --detach          worker (GREENGATE_SLOT_DETACHED=1)
      |                         |
      v                         v  wait_bounds(worker=true)
  returns 0, log path      window 300 s, ceiling 3600 s
                                |
          +---------------------+----------------------+
          |                     |                      |
   line moves (an         no admission, no      3600 s reached
   admission, a place     move for 300 s        (safety bound)
   change): keeps         -> exit 75,           -> exit 75,
   waiting, past 1800 s   "end":"stalled"       "end":"ceiling"

slot run (foreground): wait_bounds(worker=false) -> window none,
                       ceiling --wait (90 s default, cap 570)
```

The picture shows the one choice this plan adds: a detached worker's wait
takes the stall rule and a 3600 s bound, and a foreground wait does not.

## Goal

host-slot-admission t41 (2026-12-18) found a detached `slot run` worker that
ended `exited 75` at its fixed 1800 s ceiling at `1 ahead` while 6 hook waits
were admitted during its wait: the line was moving. Admitted waits reached
2043 s on 2026-12-17 (4 of 263 over 1800 s). A detached worker has no caller
at a terminal to outlive, so the crate's stall rule (t02: no admission anywhere
and no change of the waiter's place for 300 s) fits it, with a safety ceiling
of 3600 s. The cost, taken on purpose: a detached worker behind one long
holder, with no admission anywhere, now ends at 300 s instead of 1800 s, and
its caller reruns it (t21 saw that pattern on the foreground path). A
post-release count of detached rows by `end` is a follow-up ticket.
Foreground `slot run` keeps no stall window and waits to its
`--max-wait` (t21, ADR-0022 amendment 2026-11-28).

## Phases

- [x] Phase 1 — the worker's bounds and their tests: `crates/greengate-runtime/src/slot_cmd.rs`, `crates/greengate/tests/it/slot_run.rs`, `crates/greengate/src/main.rs`
  - `DETACHED_MAX_WAIT` becomes 3600 s.
  - A new `fn wait_bounds(caller: Caller, max_wait: Duration, stall: Option<&str>) -> (WaitBounds, Option<String>)`:
    a worker (`Caller::DetachedWorker`, from `GREENGATE_SLOT_DETACHED`) gets `window: Some(..)` from
    `greenharness_slots::Stall::window_from(stall)` (300 s, or
    `GREENHARNESS_SLOT_STALL_S` as the test seam, its warning printed once);
    a foreground run keeps `window: None`. `run` calls it with
    the variable read with `var_os` and `to_string_lossy` (a non-UTF-8 value warns), and prints the returned warning with `say_err`; a foreground run returns `None`. `run` computes `Caller::here()` once and shares it with the `--wait` cap check. A unit case covers a bad setting: 300 s plus a warning naming the variable.
  - The `Stalled` arm stays exit 75 with the `rerun:` line; its comment and
    `end_message`'s ("cannot happen") are corrected. The journal row already
    records `"end":"stalled"` through `end.end()`.
  - A worker's `Ceiling` message keeps `no host slot within --wait {n}s` and
    appends ` (detached default)` only at `DETACHED_MAX_WAIT`; both worker end
    lines stay under 80 columns and the integration test asserts them.
  - The module doc (line 14), the comments at lines 269, 417 and 942, and
    the `--detach` help text in `main.rs` ("max wait 1800") say: a detached
    worker ends after 300 s with no line movement, or at 3600 s. The
    `rerun` unit test at line 1944 moves to 3600. `grep -w 1800` in the
    changed files is clean.
  - A user's own `--detach --wait S` still sets the ceiling; the window
    applies only when it is shorter than that ceiling (the crate's rule).
    Precedence, stated once: `--wait` flag, then `GREENHARNESS_SLOT_STALL_S`
    (stall window only, a test seam), then the 300 s / 3600 s defaults. A unit
    case: a worker with `--wait 200` ends `Ceiling` at 200 s, no stall. An
    invalid seam value falls back to 300 s with one warning in the log.
  - Exit 75 covers both `stalled` and `ceiling` (retry later); the log line
    and the journal `end` tell them apart, and `end_message` differs for each.
    `docs/host-slots.md` says so.
  - Unit tests in `slot_cmd.rs`, on a real slot directory (`Sizing::Fixed(1)`,
    one holder) and a hand-moved `LineClock` through
    `greenharness_slots::wait_in_line_clocked`, with the bounds `wait_bounds`
    returns for a worker at `DETACHED_MAX_WAIT`: a stalled line (no
    admission, no move) ends `LineEnd::Stalled` at 300 s; a moving line (the
    `admitted-at` stamp rewritten every 60 s of the clock) is still waiting
    past 1800 s and ends `LineEnd::Ceiling` at 3600 s; a foreground run
    (`Caller::Foreground`) has `window: None`.
  - Integration test in `slot_run.rs`: a detached worker behind a 30 s
    holder with `GREENHARNESS_SLOT_STALL_S=2` logs `no progress in the host
    slot line for 2s`, ends `exited 75` while the holder still holds its slot
    (checked by state, not a wall-clock bound), journals
    `"end":"stalled"`, and prints the foreground `rerun:` line, with no `--wait 3600` in it. The
    foreground test `a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall`
    stays as is. The integration test is the only guard on `run`'s wiring:
    reverting `run` to `window: None` must fail it (checked once).
- [x] Phase 2 — the records and docs: `adr/0022-waits-end-on-a-stalled-line.md`, `adr/0028-slot-run-keeps-the-wait-contract.md`, `adr/HEADS.md`, `docs/host-slots.md`, `changes/detached-slot-run-stalls.md`
  - Amended in place as t21 did (ADR-0022's 2026-11-28 amendment): ADR-0022's
    `hooks.host-concurrency` choice says a detached worker takes the stall
    rule, with a dated amendment section citing t41's evidence; ADR-0028's
    exception (2) reads "a detached worker ends on a stalled line (300 s) or
    at 3600 s". `greentopo heads --write`.
  - `docs/host-slots.md` lines on `--detach` (1800 s) updated; a changelog
    fragment.

## Non-goals

- Foreground `slot run` gets no stall window (t21 stands).
- relais's stall window and the hook path do not change.
- No new flag (`--stall`).

## Verification

| Check | Input | Expected | Actual |
|---|---|---|---|
| unit | `cargo test -p greengate-runtime slot_cmd` | stalled ends at 300 s; moving line passes 1800 s and ends at 3600 s; a worker with `--wait 200` ends `Ceiling` at 200 s; a bad seam value gives 300 s and a warning; foreground has no window; the stalled and ceiling messages differ | 26 passed, 0 failed, on the final tree (the five new tests among them) |
| integration | `cargo test -p greengate --test it slot_run::a_detached` | stalled worker logs the stall line, `exited 75`, `"end":"stalled"`; reverting `run` to `window: None` makes it fail; `cargo test -p greengate --test it slot_run` shows `a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall` passing | `slot_run`: 36 passed, 0 failed. With `run` reverted to a foreground window, `a_detached_worker_ends_on_a_stalled_line` failed: no exit line in its log within the 30 s deadline, the worker still queued |
| piloted | real `greengate slot run --detach` behind a held slot with `GREENHARNESS_SLOT_STALL_S=3` | log ends `slot run exited 75` after about 3 s with the stall line | 3 s; the log reads `no progress in the host slot line for 3s`, `rerun: greengate slot run -- echo ran`, `slot run exited 75`; `greengate slots` still showed the holder at 1 of 1 held; the journal row is `"outcome":"timeout","end":"stalled"` |
| lint | `cargo clippy --locked --workspace --all-targets -- -D warnings` | clean | clean (the commit gate deferred clippy on a busy host, so it ran by hand) |

## Code review

- greengate: backend, lang:rust, unix, tui

## Implementation review

- implementation-review (opus): round 1 approve-with-changes, delta approve-with-changes. Fixed: the `Caller` enum replaces the bool flags, and the plan records results. 98k tokens, 89 s.
- lang:rust (sonnet): approve-with-changes, then approve. Fixed: `Caller`, lossy seam read. Deliberate: explicit `--wait 3600` also reads "detached default" (the worker cannot tell); temp-dir cleanup on entry; `cfg(unix)` style. 45k, 21 s.
- backend, unix, tui (sonnet): approve. Deliberate: "line" in the stall message (ADR-0022's and the journal's word); the seam is already documented as a test seam. 137k, 61 s.

## Decision log

- 2026-12-19: ADR-0022 and ADR-0028 amended in place, as t21 did, not replaced by a new record.
- 2026-12-19: a non-UTF-8 `GREENHARNESS_SLOT_STALL_S` now warns and falls back to 300 s in a worker; before, it read as unset.
- 2026-12-19: the `--detach` rerun line stays the foreground form (ADR-0028), so tui's round-1 finding was rejected.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix,codex body-sha=85bc26290e8c -->
