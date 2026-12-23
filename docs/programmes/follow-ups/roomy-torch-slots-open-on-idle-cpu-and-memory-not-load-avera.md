+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Slots open on idle CPU and memory not load average

## Question

A further slot opens only while `load1 < cores + 4 x holder jobs` (ADR-0022,
host-slot-admission t01), a limit of 14 with one holder. On macOS the load
average is not CPU use. On 2026-12-23 it read 705 to 803 while `top` showed
18% CPU idle, so 1 of 3 slots was held and 15 jobs waited, one of them for
over an hour. The holder had used about 1 minute of CPU in 83 minutes.

Judge a further slot on measured facts instead: CPU idle over a short window,
and memory (pressure, and swap being read back). Keep the physical-core cap
and the one-holder-per-minute ramp. Decide the thresholds from measurements,
the behaviour when a reading fails, and what Linux uses. ADR-0022 needs an
amendment or a successor.

## Look at

- `crates/greenharness-slots/src/lib.rs`: `LOAD_PER_JOB`, `load_limit`,
  `WaitReason::Load`, `RAMP`.
- `docs/programmes/host-slot-admission/` (done), t01 for the 2026-11-22
  figures; ADR-0022.
- `waits.jsonl` in the slot directory, for the before and after.
- relais links the same crate, so a change to `WaitReason` reaches its
  slots page. relais fleet-orchestrator curly-fudge uses the same signals.

## Answer looks like

- A test: load1 at 700 with idle CPU and free memory admits a second holder;
  no idle CPU, or heavy swap reads, refuses it.
- The queue line names the reading that refused, in place of `load N >= M`.
- One workday of `waits.jsonl` compared with 2026-12-23: slots held while jobs
  wait, and the median wait.
