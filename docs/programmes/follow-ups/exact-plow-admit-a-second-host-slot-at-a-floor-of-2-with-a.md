+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Admit a second host slot at a floor of 2 with a memory guard

## Question

Decided by agent (ADR-0080), taking the recommendation of grey-tent-outside-load-starves-host-slots-2-and-3 (option 1): admit a second holder whenever one slot is held and the 60 s ramp has passed, whatever `load1` says, unless the host's memory pressure is above normal. The third holder keeps `load1 < cores + 4 x holder jobs`; the cap of 3 stays. Build it, with a `git config` switch that turns the floor of 2 off, docs in `docs/configuration.md`, and tests. Memory pressure is read the way obtuse-zephyr journals it.

## Look at

`docs/programmes/follow-ups/grey-tent-outside-load-starves-host-slots-2-and-3.md` (Resolution); the slot admission code in `crates/`; `docs/configuration.md`

## Answer looks like

A merged change: the floor of 2 with the memory guard, its `git config` off switch, docs and tests.

## Resolution

gist: automatic host slots admit a second holder 60 s after the last admission whatever the load, unless memory is under pressure; `greengate.hostSecondSlot 0` turns it off.

Built as decided (option 1 of grey-tent), decided-by: agent (ADR-0080). The plan is `docs/plans/2026-12-24-second-host-slot-floor.md`; the rule is an amendment of ADR-0022 and is written in `docs/host-slots.md`.

- The floor applies when the grant makes at most 2 held slots, 60 s have passed since the last admission and memory pressure reads `normal`. The third holder keeps `load1 < cores + 4 × holder jobs`; the cap stays.
- Memory pressure is `greenharness_slots::memory_pressure()`: macOS's `kern.memorystatus_vm_pressure_level`, Linux's `/proc/pressure/memory`. Where it cannot be read the load test decides. obtuse-zephyr can journal this same reading.
- The switch is `git config --global greengate.hostSecondSlot 0`, or `GREENGATE_HOST_SECOND_SLOT=0` for one process. The environment can only turn it off.
- Driven at load 30 with a limit of 12: the second job started 58 s after it asked; with the switch at 0 it exited 75 after 90 s, naming the load.

It takes effect in the greengate release after 6.25.0. relais keeps the load test until it takes that crate: `Sizing` gains `AutoLoad`, and `Probe`, `WaitedBy` and `HostSizing` are `#[non_exhaustive]`, so relais needs an edit in the same update.
