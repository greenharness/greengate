+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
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

## Resolution

gist: `slot run --detach` queues a worker that keeps its place (max wait 1800 s) and logs to a file; a timeout row carries `why`.

Chosen: the detached wait. A stall rule or a longer default cannot help a
caller the Bash tool kills at 120 s, and the 15 timeouts of 2026-12-10 were all
that caller re-queueing at the back after exit 75. `greengate slot run --detach
[--weight N] [--max-wait S] -- cmd` (Unix) creates
`<slots dir>/detached/<ts>-<pid>.log` (mode 0600), starts the same run under a
small `sh` wrapper in its own process group (stdin `/dev/null`, SIGHUP ignored
so the parent watch is off), prints the log path alone on stdout and exits 0.
The log starts `slot run queued` and ends `slot run exited <code>` (75 on a
timeout, 143 after `kill <pid>`, which leaves the line); logs older than 7 days
are pruned. A foreground timeout now says `rerun with: greengate slot run --detach -- <cmd>`. The worker's
`--max-wait` defaults to 1800 s.

The refusal reason: a `slot run` `timeout` row carries `"why"` (the last poll's
`slots full 3/3`, `load …`, `ramp`, `N ahead`), absent when no poll decided one.
Hook rows (`host_slots.rs`) do not carry it yet.

Plan: [slot-run-detach](../../plans/2026-12-11-slot-run-detach.md). Release and
the workday recount (target: 0 foreground ceilings with a grant in the wait,
once callers use `--detach`) follow: the recount is
[t41](t41-count-slot-run-after-detach.md).

Follow-ups: callers (agents, greenbelay's advice) must learn to pass
`--detach`; the 1800 s default is a plan estimate, recheck against a detached
workday's wait times.
