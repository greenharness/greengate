+++
type = "task"
mode = "afk"
status = "open"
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
