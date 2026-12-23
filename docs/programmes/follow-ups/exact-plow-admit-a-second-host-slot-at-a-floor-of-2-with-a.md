+++
type = "task"
mode = "afk"
status = "open"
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
