+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# a check that passes its limit is killed by pid, leaving its descendants running

## Question

When a hook check passes its `greengate.timeout` limit, `wait_within` kills
only the check's own pid, so a child the check started keeps running, reparented
to pid 1. Filed from greenspotter#108 (gentle-charm), which reproduced it with
greengate 6.24.0: `greengate.timeout` 5, a `greenspotter cli-probe` check with a
`sleep 90` build. The check was reported "killed at the ceiling" and the `sleep`
was still running afterwards with parent pid 1. Should the limit stop the whole
process group or tree of the check?

## Look at

- `crates/greengate-runtime/src/hooks/common.rs`, `wait_within`: it calls
  `child.kill()` (read at greengate 3923286a6).
- Whether the check's spawn already sets its own process group (a group kill
  needs one), and how the wait reaps the child.

## Answer looks like

- At the limit, the whole process group or tree of the check is stopped, and a
  test proves a grandchild started by the check is gone after the limit.
- A test where the check exits within its limit is unchanged.

