+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate", "relais"]
+++
# A clock seam for `Stall`'s admitted-at term

## Question

`greenharness-slots` 5.0.0 already ships the injected-clock seam:
`Stall::observe_at(queue, elapsed, now_ms, admitted_ms)` takes every time it
needs. Only the convenience `Stall::observe` reads the real clocks and calls
the private `admitted_at(&waiter.dir)`, and `Stall::new` reads
`Instant::now()`. relais's `take()` calls `observe`, so its
`a_stalled_line_ends_the_wait_and_the_row_says_so` test sleeps 20 ms per poll
through a 1 s real window (marked `holds-until` in
`relais/crates/relais/src/verify/heavy/tests.rs`). Can relais's `take()` call
`observe_at` with values from its own clock, and does it then need the real
admission stamp, which would take a public `admitted_at(dir)` returning an
`Option`, not a bare `u128`? relais must not parse the `admitted-at` file
itself: the slots crate owns that format (ADR-0075). No published signature
changes.

## Look at

- `crates/greenharness-slots/src/lib.rs`: `Stall`, `observe`, `observe_at`,
  `admitted_at`.
- relais ADR-0015 and the plan
  `docs/plans/2026-11-23-admission-counts-holders-stalled-waits.md`, whose
  Decision log keeps relais's own `take()` loop and records the real sleep.

## Done when

relais's `take()` drives `Stall` from its own clock (with a public
`admitted_at` added in a minor crate release if it needs the stamp) and drops
the sleep and its `holds-until` note, or the ticket records why the real-clock
test stays.

Filed from the amont inbox (2026-11-24, session 9abffa07) at the t11 close.

## Resolution

gist: relais's `take()` waits in line on its `Sleeper`'s clock through `greenharness-slots` 6.12's `wait_in_line_clocked`; the stalled-line test runs on its manual clock (0.07–0.11 s, was about 1 s of real sleep) and its `holds-until` note is gone.

Yes, but not through `Stall::observe_at`: `take()` never called `observe`. It
calls the crate's one wait loop (ADR-0022), so the seam is that loop's clock.
The crate gained `LineClock` (`monotonic`, `wall_ms`) and
`wait_in_line_clocked` (greengate#635, released in 6.12.0 by #638). The crate
still reads the `admitted-at` stamp itself, so `admitted_at` stays private and
relais parses nothing (ADR-0075). No published signature changed. relais#715
requires 6.12 and lets the `Sleeper` (real time by default) answer the clock.
Its test asserts the stall came after 1–1.1 s of the manual clock, and that
assertion goes red (17930 ms) when `take()` is put back on the real-clock loop.

Plan: docs/plans/2026-12-04-stall-clock-seam.md (relais keeps a pointer).

Follow-up seen on the way: a release can wait on main's CI for its tagged
commit, and main's `cancel-in-progress` CI group drops that run whenever
another PR merges. v6.12.0 needed four re-runs before main's CI finished on
`8e181576`.
