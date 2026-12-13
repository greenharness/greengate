+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["relais"]
+++
# relais's worker launch has no bound before a coordinator's first answer

## Question

[t40](t40-relais-cumulative-admission-budget.md) made the worker launch's
admission wait start at its first `Queued`, so time inside `gate.admit` before
that first answer is no longer charged to the admission budget (relais
v0.108.0, #847). A coordinator that never answers therefore has no bound at
the launch. Should the launch bound that time, and with what limit and reason,
or is the unbounded wait acceptable as it stands?

## Look at

- t40's Resolution (its Residual, rated low, carried from the plan's review).
- relais `crates/relais/src/runner/launch.rs` (the `gate.admit` loop) and
  `LazyWait` in greenlift-policy.

## Answer looks like

Either a bound on the pre-`Queued` time, its value and reason, built and
released in relais; or a recorded decision that none is needed, with the
reason, and the item closed.

## Resolution

gist: no new bound is needed: the time before the first `Queued` is one `gate.admit` call, already capped by the coordinator client's 5 s `REQUEST_TIMEOUT`, and a silent coordinator blocks the run `admission_unavailable` with nothing launched.

Evidence only, read on relais origin/main `9396b705f`; no code changes.

- The time before the first `Queued` is one call, not a loop. In
  `launch_admitted` (`crates/relais/src/runner/launch.rs`), every arm of the
  `gate.admit` loop except `Queued` and `WaitingForDisk` breaks or returns:
  `Granted` launches; `AlreadyAdmitted` and `Refused` end the run; `Err` blocks
  it. The first `Queued` starts the `LazyWait` (t40), and from then on the
  admission budget bounds the wait.
- That call is bounded. `RemoteGate::admit` (`coordinator/remote_gate.rs`)
  goes through `Client::request` (`coordinator/client.rs:50-63`). That function
  sets a read and a write timeout of `REQUEST_TIMEOUT` = 5 s on the stream
  (`coordinator/mod.rs:91`), because `RequestAdmission` is not one of the
  requests that get `WRITE_RESPONSE_TIMEOUT`. If the coordinator accepts but
  never answers, the read times out. The timeout becomes `CoordinatorError::Io`,
  then `GateError::Unavailable`, and `admission_block` (`launch.rs:579`) blocks
  the run as `admission_unavailable`. The request is kept and nothing is
  launched. The worst case is about one read timeout plus one write timeout.
  Before t40 that time was charged to the budget; now it is not.
- `LocalGate::admit` (greenlift-admission `local_gate.rs`) runs in the same
  process and does no I/O, so it has nothing to bound.
- No test pins "silent coordinator → `Unavailable` within 5 s". The bound
  rests on the constant and the code path above. A test was not built for an
  evidence-only closure.

Residuals, both low, and neither specific to the time before `Queued`, since
they apply to every coordinator call:
- On Unix, `Stream::connect` to a socket path has no timeout. The
  `CONNECT_TIMEOUT` doc in `ipc.rs` says it gates nothing there. If the
  coordinator's listen backlog is full, macOS refuses the connect at once, but
  a blocking connect on Linux can wait until the coordinator accepts.
- The read timeout applies to each `read`, not to the whole `read_line`. A
  coordinator that sent its reply a few bytes at a time, never ending the line,
  could stretch the call. The coordinator is relais's own daemon, which writes
  one whole line.

No follow-up filed.
