+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# `slot run` still times out while the line ahead of it moves

## Question

On 2026-12-10 (08:00 to 20:00 CET), 15 of 33 timeouts were `greengate slot
run` waits that ended at the caller's `--max-wait` (`end: ceiling`, mostly the
90 s default) while another job was granted during the wait (9 of 12 on 12-09,
2 of 8 on 12-08). The Bash tool kills a foreground command at 120 s, so
`--max-wait` stays a hard deadline (t11's Decision log). Which change ends
these: a detached wait (`slot run --detach` with a receipt, as `land --detach`
does), a stall rule instead of the ceiling when the caller is not a
foreground tool call, or a longer default where it is safe? Also: should a
`timeout` or `deferred` row carry why it was not admitted (full, load, ramp,
ahead), so t08's "slots fill whenever load allows" can be read rather than
inferred?

## Look at

- t08's Resolution (the counts and how a moving line was detected: a grant
  between `at_ms - waited_ms` and `at_ms`).
- `crates/greenharness-slots/src/lib.rs` (the wait loop and its ending) and
  greengate's `slot run` (`--max-wait`, `--now`).
- `amont land --detach` and its receipt, the pattern a detached wait would copy.
- ADR-0022 (waits end on a stalled line).

## Answer looks like

One chosen change with its reason, built and released, then a recount of a
workday: `slot run` timeouts with a grant during the wait, target 0.
