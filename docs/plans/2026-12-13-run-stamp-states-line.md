---
status: approved
branch: prog/follow-ups/f185-greengate-warn-pass-machine-state
repos: [greengate, relais]
ticket: decisions:follow-ups/f185-greengate-warn-pass-machine-state
adrs: []
---
# run --stamp reports each gate's state as a machine line

## Problem

relais (v0.97.0, f167) counts exit 4 of `amont run --stamp` as a pass by
matching the prose `not stamped: passed under warn`; a `holds-until` comment
waits for a machine state. Any rewording of `report()` silently turns a warn
pass back into a failure.

## Phases

### Phase 1: greengate (this PR)

`run_stamp.rs`: a new `Ended::PassedUnderWarn(reason)` (prose unchanged), and
`report()` ends with `greengate-states {"<id>":"<state>",…}`. States:
`stamped`, `covered`, `failed`, `deferred`, `passed-under-warn`,
`not-stamped`. Integration test pins the line; a changelog fragment and the
help text name it.

### Phase 2: relais (separate PR, same ticket)

`passed_under_warn` reads the last `greengate-states` line when the log has
one (a gate is a warn pass iff its state is `passed-under-warn`, and any other
`not-stamped`/`deferred`/`failed` state of an argv gate still keeps exit 4 a
failure) and falls back to the prose for a greengate that predates it. The
`holds-until` comment goes.

## Decision: `warned`

A `warned` gate (a non-blocking finding) is `not-stamped`, never a pass: it
produced a finding a person should see, and only a gate that ran clean under
`warn` is a pass. f167 already kept it a failure.

## Verification

Input: `run --stamp pre-push-advice` on a passing gate set to `warn`.
Expected: exit 4 and the line `greengate-states {"pre-push-advice":"passed-under-warn"}`.
Observed: `cargo test -p greengate --test it run_stamp` passed (the warn-pass
test asserts the line); a unit test pins `state_word` over every `Ended`,
`NotStamped("warned")` giving `not-stamped`. The relais reader's tests are
owed by Phase 2 (its own plan).

## Code review

`lang:rust`
