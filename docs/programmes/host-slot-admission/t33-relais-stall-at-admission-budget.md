+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = ["t32-relais-host-slot-wait-stall"]
repos = ["relais"]
+++
# relais's host-slot wait stalls at `admission_wait_seconds`, not 300 s

## Question

[t32](t32-relais-host-slot-wait-stall.md) decided that relais's host-slot wait
should end on a stall only after the run's `admission_wait_seconds` (default
1800 s, floor 300 s), not the crate's 300 s `STALL`. Build it: should
`GREENHARNESS_SLOT_STALL_S` stay as an override (the 1 s test seam uses it),
and what does ADR-0015 say once amended?

## Look at

- relais `crates/relais/src/runner/engine.rs:1070,1095` (`stall_window()`),
  `crates/relais/src/verify/heavy.rs:641,733,1590` and its tests
  (`tests.rs:171,1571,1716`), `crates/relais/src/policy/budgets.rs:278-319`.
- relais `docs/SPEC.md` §9 and §24, ADR-0015 under `.adr/records/`, and
  `docs/host-slots.md` "When a wait ends" ("Only relais keeps the stall
  rule"), which needs an amend.
- amont ADR-0022 (amended 2026-11-28) and t21's Resolution for the wording
  `slot run` uses.

## Answer looks like

- A relais PR: `stall_window()` returns the run budget's `admission_wait`
  (floor 300 s) unless `GREENHARNESS_SLOT_STALL_S` is set; ADR-0015 and
  `docs/host-slots.md` amended; a heavy test where a line with no admission
  for longer than 300 s does not end the wait under the default and does end
  it at the budget. The 1 s seam test keeps passing.
- Released with relais's next release (whoever cuts it). After the install, a
  follow-up count on one workday of the ledger: no run blocked `host slot line
  made no progress` at position 0 with another job admitted within the next
  10 min.

## Resolution

Built. relais's host-slot wait now ends on a stalled line after the run's
`admission_wait_seconds` (1800 s by default, at least 300 s), not the crate's
300 s. `GREENHARNESS_SLOT_STALL_S` still overrides the window as given (the 1 s
test seam; the pilot knob). A wait with no run around it (an unbounded budget)
keeps the crate's 300 s, so a dead line still ends it. The window is `max`,
not `None`: `total_seconds` is hours, and a wedged line must still end a run.

- What changed: relais `stall_window_for` (verify/heavy.rs) and the engine's
  wiring (runner/engine.rs); relais ADR-0015 amended (choice text, items 1 and
  3, and an `## Amendment 2026-11-28`); SPEC §9 sentence; CHANGELOG Unreleased;
  this repository's `docs/host-slots.md` and an ADR-0022 amendment paragraph.
- PR: [fredericrous/relais#657](https://github.com/fredericrous/relais/pull/657), plan
  `docs/plans/2026-11-28-relais-stall-at-admission-budget.md`.
- Seen: relais PR #657 merged with every required check SUCCESS (lint, msrv, plugin, test on macOS, Ubuntu and Windows); `cargo test -p relais --lib` 2814 passed, `install::` 87 passed, clippy clean, and the wiring test failed when reverted.
- Tests: the resolver cases (unset 1800 → 1800 s; unset 60 → 300 s; `1` → 1 s;
  bad or unbounded → budget default or 300 s with a complaint); a line with no
  admission past 300 s is not stalled at 301, 900 or 1799 s and is at 1800 s
  (crate `Stall::observe_at`); the engine's wiring test; the existing 1 s
  stall-row test unchanged.
- Ships with relais's next release. Not released by this ticket.
- Follow-up count (after the install, one workday of the ledger): no run
  blocked `host slot line made no progress` at position 0 with another job
  admitted within 10 minutes.
- Follow-ups (filed by the driver): a next-step hint in the stall reason
  (`greengate slots`); the SIGINT end-row gap for killed waiters (longer waits
  raise its exposure).
