+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["relais"]
+++
# relais takes the second host slot floor

## Question

greengate#870 (plan `docs/plans/2026-12-24-second-host-slot-floor.md`) admits a second host holder at 60 s after the last admission whatever `load1` says, unless memory pressure is above normal, and adds the switch `greengate.hostSecondSlot` (`GREENGATE_HOST_SECOND_SLOT=0` for one process). relais still applies the load test to a second holder, so a relais job at the head of the queue waits for the load and holds back those behind it. Update relais to the greengate crate that carries the floor: `Sizing::AutoLoad` ("automatic, every further slot takes the load test") is a new variant; `WaitReason`, `WaitedBy`, `Probe` and `Sizing` gain public members, and `Probe`, `WaitedBy` and `HostSizing` are `#[non_exhaustive]`. `doctor/machine.rs` matches `Sizing` twice and one `cli/slots` test builds a `Probe` literal (use `Probe::now()` and set fields). `relais slots` computes `shut` from the load by itself and must learn the floor, and show the switch's state the way greengate's `doctor` does.

## Look at

- greengate `crates/greenharness-slots` (`Sizing`, `Probe`, `WaitedBy`, `HostSizing`, `memory_pressure()`) and `docs/host-slots.md`
- relais `doctor/machine.rs` and `cli/slots`
- the plan's Decision log (the break and its ordering)

## Answer looks like

A merged relais change that builds against the greengate release carrying the floor, applies the floor in `relais slots` and in its queue, and passes relais's checks. It lands before the greengate release in stocky-thorn, since the new API breaks relais's build once that release resolves without `--locked`.
