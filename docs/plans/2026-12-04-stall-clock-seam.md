---
status: done
branch: prog/follow-ups/f11-stall-clock-seam
repos: [greengate, relais]
adrs: [ADR-0022, ADR-0075]
ticket: greengate:follow-ups/f11-stall-clock-seam
plan-id: p-01M90N43M60ECGGENXVQMW6KCV
---
# A clock seam for the slot line's stall

## Review panel

👉 **Decide:** none — approve if a crate `LineClock` trait, answered by relais's `Sleeper`, is the right seam for the stall clock.
📍 greengate, relais · 4 phases · 1 release · done. Panel: architect, backend, lang:rust, platform, po, tui, unix (sonnet), codex.
**Changed by review:** `LineClock` trait replaces a public `admitted_at` and `LineTime`; the clock rides `Sleeper`; Phase 3 waits for the registry.
**Verdicts:** round 2: 6 approve, 1 approve-with-changes; codex 1 high applied (`greenharness.toml`), backend re-approved; 12 carried; words 1075 → 1248 (×1.16); remove 0, merge 1.
📄 Full reviews: [2026-12-04-stall-clock-seam.reviews.md](2026-12-04-stall-clock-seam.reviews.md)

## Goal

relais's `a_stalled_line_ends_the_wait_and_the_row_says_so` test sleeps 20 ms
per poll through a 1 s real window (marked `holds-until` in
`relais/crates/relais/src/verify/heavy/tests.rs`), because the crate's wait
loop reads the real clocks. After this change relais drives the loop from its
own clock, the test runs on relais's `ManualClock` with no sleep, and the
`holds-until` note is gone.

The ticket's premise is corrected here: relais's `take()` never calls
`Stall::observe`. It calls `wait_in_line_paced` (relais `heavy.rs:1718`),
which builds its clock from `Instant`, `now_ms()` and the private
`admitted_at` inside the crate (`lib.rs:1078`). Calling `Stall::observe_at`
from relais would mean writing the loop again in relais, against ADR-0022's
"one loop every caller uses" (which `take()` cites). So the seam opened is
the loop's clock, which the crate already reads through one private closure
(`wait_in_line_with`, its test seam).

## Picture

```
greenharness-slots (greengate)
  trait LineClock { monotonic() -> Duration; wall_ms() -> u128 }  new
  wait_in_line_clocked(w, b, &clock, on, pause)                   new
    elapsed  = clock.monotonic().saturating_sub(at join)
    now      = clock.wall_ms()
    admitted = admitted_at(dir)        private, read by the crate
    -> wait_in_line_with (private seam, unchanged)
  wait_in_line_paced(w, b, on, pause)  unchanged signature
    = wait_in_line_clocked(w, b, &SystemClock, on, pause)

relais take()
  wait_in_line_clocked(w, b, &SleeperClock(sleeper), on, pause)
  Sleeper gains monotonic() and wall_ms(), defaulted to the real clocks;
  the test's Advancing sleeper answers them from its ManualClock
```

The crate opens its loop's clock as a two-method trait and keeps composing
the stall rule's inputs itself; relais answers the two methods from the
sleeper it already injects.

## Non-goals

- No published signature changes: `wait_in_line`, `wait_in_line_paced`,
  `Stall` and `Stall::observe` keep their signatures and behaviour.
- `admitted_at` stays private: relais never reads or parses the `admitted-at`
  file (ADR-0075: the crate owns the slot files' format), and the crate, not
  the caller, composes the stall rule's inputs.
- No change to the stall rule, its window, or what any wait journals; the
  stamp is still re-read on every clock read, never cached.
- relais's production clock stays monotonic for `monotonic()`: it is not moved
  to `BudgetClock`/`WallClock`, which would let a clock step or a laptop's
  sleep fake a stall.
- No new `HeavyAdmission` field: the clock rides the `sleeper` it already has.

## Code review

- greengate: backend, lang:rust (unix, tui and architect left out: no command line, output or file-format change; one additive trait and function)
- relais: backend, lang:rust (unix, tui and architect left out: a test seam inside `verify::heavy`, no output change)

## Behaviour

**Crate (`crates/greenharness-slots/src/lib.rs`), additive, a minor release:**

1. `pub trait LineClock { fn monotonic(&self) -> Duration; fn wall_ms(&self)
   -> u128; }`. Its rustdoc is the contract: `monotonic` is time since an
   origin of the implementor's own and never goes back (the stall rule's own
   marks rest on it, ADR-0022); `wall_ms` is milliseconds since the epoch,
   compared with the `admitted-at` stamp other processes write; a clock is
   read up to twice per poll (the stall check, then the ceiling) and must not
   advance on read.
2. `pub fn wait_in_line_clocked<B>(waiter, bounds, clock: &impl LineClock,
   on_wait, pause) -> Result<Lease, Ended<B>>`: `wait_in_line_paced` on the
   caller's clock. It takes `monotonic()` once at the start, then hands the
   private seam `(monotonic().saturating_sub(start), wall_ms(),
   admitted_at(&dir))` on each read. `wait_in_line_paced` becomes a call to it
   with a private `SystemClock` (an `Instant` origin and `now_ms()`), so its
   behaviour is unchanged.
3. Crate tests, through `wait_in_line_clocked` on a test clock with no real
   wait: the line stalls when the clock passes the window; a wall clock that
   jumps ahead while `monotonic` stays put does not fake a stall; a stamp
   ahead of `wall_ms` does not stall early.
4. A `changes/` fragment names the additions.

**relais (`crates/relais/src/verify/heavy.rs`):**

1. `Sleeper` gains two defaulted methods, `monotonic()` (since a process-wide
   `Instant` origin in a `OnceLock`) and `wall_ms()` (`greenharness_slots::
   now_ms()`), so `ThreadSleeper` and every construction site stay as they
   are.
2. `take()` calls `wait_in_line_clocked` with a small adapter over
   `admission.sleeper` that implements the crate's `LineClock`. `waited_ms`
   in the journal stays on the real `Instant` as today.
3. `Cargo.toml` requires the exact minor Phase 2 publishes (`"6.12"` if
   nothing else is released first), not `"6.2"`, which would still resolve
   6.11.0; `Cargo.lock` follows.

**relais test:** `Advancing` answers `monotonic()` and `wall_ms()` from its
`ManualClock` (reads never advance it; only `sleep` does). A new
`ManualClock::at_wall_now()` starts the manual clock at the real `now_ms()`
(`ManualClock::new()` keeps 1 000 000 for the other tests): the other
holder's `admitted-at` stamp is real wall time, and a clock at 1 000 000 ms
would make `now - admitted` saturate to 0, so the line would never stall. The
stalled-line test uses it, asserts with a message naming that cause ("the
manual clock must start at the real now_ms(): admitted-at stamps are wall
time"), and drops the 20 ms sleep and its `deliberate`/`holds-until` comment.

## Phases

- [x] Phase 1 — crate seam (greengate PR): `crates/greenharness-slots/src/lib.rs`,
  a fragment under `changes/`, this plan.
- [x] Phase 2 — release greengate (next minor) with the `tag-release` skill:
  `CHANGELOG.md`, `Cargo.toml` (the workspace version and the internal
  path-dependency pins), `Cargo.lock` and `greenharness.toml` (the extension
  version, which the release guard checks against the tag). First read `git log v6.11.0..main`
  and `changes/`: the tag ships everything on main. The tag publishes
  `greenharness-slots` (`release.yaml` `publish-crates`). Exit check: the run's
  `conclusion` is `success` and `cargo info greenharness-slots@<new>` answers
  from the registry. Rollback: `cargo yank` and a patch release, never a
  retag.
- [x] Phase 3 — relais PR (pointer plan there; starts only after Phase 2's
  exit check): `crates/relais/Cargo.toml`, `Cargo.lock`,
  `crates/relais/src/verify/heavy.rs`, `crates/relais/src/verify/heavy/tests.rs`:
  the dependency bump, the `Sleeper` clock methods, `take()` on
  `wait_in_line_clocked`, the test without the sleep.
- [x] Phase 4 — close the ticket (greengate PR):
  `docs/programmes/follow-ups/f11-stall-clock-seam.md` (its Resolution,
  `status = "closed"`, a `gist:` line) and this plan, `done`.

## Decision log

- 2026-12-04 — Seam at the loop, not at `Stall`. `take()` uses the crate's one
  loop (ADR-0022); swapping `observe` for `observe_at` would mean a second
  loop in relais. The crate already reads its clocks through one closure;
  letting the caller answer that clock is the smallest change.
- 2026-12-04 — A `LineClock` trait, not a public `admitted_at` and a
  caller-built `LineTime` (architect review): the crate keeps composing
  `elapsed` and the admission term, so the stamp's semantics (ADR-0075) do
  not leak into each caller, and relais needs no stamp at all. The ticket's
  public `admitted_at` was conditional ("if it needs the stamp"); it does not.
- 2026-12-04 — The clock rides relais's `Sleeper` (backend review): the test
  already drives one `ManualClock` through it, so the two cannot drift, and no
  struct literal changes.
- 2026-12-04 — Why not keep the real-clock test (the ticket's other exit): it
  spends a 1 s real wait against `tests.no-real-waits`, and the seam is
  additive and keeps one loop.
- 2026-12-04 — Version: a minor bump of the workspace (additions only).
- 2026-12-04 — `wait_in_line_clocked` takes `&(impl LineClock + ?Sized)`, a
  widening of the planned `&impl LineClock` so a caller can pass a trait
  object (lang:rust code review). A fourth crate test, the ceiling from the
  caller's own start (Codex, carried), was added.

## Verification

- Crate, Phase 1 (observed on the pushed tree): `cargo test -p greenharness-slots`
  130 passed on the final tree. The four new tests, each through
  `wait_in_line_clocked` on a hand clock with a full one-slot line:
  - stall: 1 s per pause, stamp at the start → expected `Stalled { 10 s, 0 }`
    after 10 pauses, at most 2 reads a poll; observed: so, in 0.01 s.
  - wall jump: 1 s and 1 h per pause, stamp 1 h back → expected the caller's
    own break after 5 pauses; observed: so. With `elapsed` computed from the
    wall clock instead (a throwaway edit), it went red with `Stalled`.
  - stamp ahead: stamp 1 h ahead, 1 s per pause → expected the caller's break
    after 20 pauses; observed: so.
  - ceiling: origin a day back, no window, 30 s ceiling → expected
    `Ceiling { waited: 30 s }` after 30 pauses; observed: so.
  `cargo clippy -p greenharness-slots --all-targets -D warnings` and
  `cargo fmt --check` clean; `cargo doc -D warnings` fails only on three
  pre-existing private links (f24). `cargo test -p greengate --test it
  slot_run` 17 passed.
- Phase 2, observed: v6.12.0 tagged on `8e181576` (#638). Release run
  47365319482 attempt 2 concluded `success` once main's CI on that commit
  finished (four re-runs; the first three were cancelled by later merges under
  `cancel-in-progress`). Expected: the registry answers for 6.12.0; observed:
  the crates.io API (`/api/v1/crates/greenharness-slots`) listed 6.12.0
  first, and relais's `cargo update` resolved it from the registry.
- Phase 3, observed in relais#715 against the registry crate (its pointer
  plan has the detail), expected → observed:
  - the stalled-line test passes in under 100 ms → passed in 0.07–0.11 s over
    four runs (one at 0.11 s, under load average 7–11; about 1 s of real
    sleeping before). deliberate: the bound was a target, not a gate; the
    order-of-magnitude drop is what the ticket asked for.
  - the stall comes on the manual clock → the test asserts 1.0–1.1 s of it,
    and with `take()` put back on `wait_in_line_paced` it fails at 17930 ms.
  - with `ManualClock::new()`, the 600 s budget ends the wait, not `Stalled`,
    with no hang → failed in 39 s with `Exhausted(Total)` and the
    clock-origin message.
  - `verify::heavy` passes; clippy and fmt clean → 71 passed; clean.
- Rollback trigger: a production wait that stalls where it did not, or the
  reverse, reverts the relais PR; the crate additions can stay.

## Implementation review

- Phase 1, implementation-review (opus): round 1 approve-with-changes, 1 blocking (`d` → `dir`) fixed, 3 plan-record findings fixed here; delta approve (55k+27k, 113+52 s).
- backend (sonnet): approve; 3 lows kept deliberate: read counting covers `monotonic` (the bound the doc states), the retry path is the shared loop's own tests, test wording (45k, 29 s).
- lang:rust (sonnet): approve; 2 lows: the read note, and the `?Sized` widening now in the Decision log (39k, 20 s).

<!-- panel: repos=greengate,relais adds=contract reviewers=architect,backend,lang:rust,platform,po,tui,unix,codex body-sha=0799943503bc -->
