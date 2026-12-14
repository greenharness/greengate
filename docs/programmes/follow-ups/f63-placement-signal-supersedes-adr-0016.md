+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# greengate places a `platform=any` gate by the laptop's load and supersedes ADR-0016's order

## Question

relais's placement policy (homelab-offload t08, decided 2026-12-13, agent-decided
and reopenable) has the laptop's load decide where a `platform=any` gate runs.
Today greengate sends such a gate to the cluster whenever `executor cluster` is
set (ADR-0016: `External::run` asks the `cluster` module first), so the signal
does not exist here. The policy overturns that order for these gates, which
needs a superseding record in greengate, not an edit to ADR-0016.

The decided rules, from t08 (relais, `docs/programmes/homelab-offload/t08-placement-policy.md`):

- The signal is the laptop's `load5 / ncpu`, read on the laptop, never inside a
  container. A `platform=any` gate in a repository that set `executor cluster`
  leaves the laptop only when the signal is at 0.75 or more; it returns below 0.5.
  A run already placed never moves.
- Below the threshold the gate runs on the laptop, as today's local path does.
- `platform=x86_64-linux` gates are not affected: they always run on the lane,
  and when the lane is unavailable they take ADR-0013's deferral (no stamp, CI
  runs them) and never run on the laptop. Where `onBusy` is not `defer`, the push
  waits for the lane as it does today.
- The `executor cluster` opt-in and the pinned choice (`--cluster`,
  `amont.rehearse.cluster`, which overrides the signal for that run) stay as they are.

## Look at

- `crates/greengate-runtime/src/cluster.rs` and `cluster/detached.rs`
  (`detached.rs:56-58` chooses the detached lane).
- The records ADR-0013 (acceptance adapters, deferral) and ADR-0016 (executor
  order) in this repository's decision records. t08 could not open them and
  followed t21's quotes of them, so read the records themselves first.
- relais's `docs/programmes/homelab-offload/t21-remote-runner-owner.md` and
  t08's Resolution, for the order and the reason codes greengate reports.

## Answer looks like

A superseding decision record for ADR-0016's executor order, scoped to
`platform=any` gates (the order stays for everything else the record covers),
and a change in greengate that reads the laptop's signal for those gates and
sends them to the cluster only above the threshold. The x86_64-linux deferral
is checked against ADR-0013. The change is a PR merged on green, with the
threshold values, the hysteresis and the opt-in covered by tests.

## Resolution

gist: ADR-0024 (`hooks.cluster-placement`) places a `platform=any` gate by the laptop's `load5 / ncpu` (leave at 0.75, return below 0.5), and `cluster::try_run` obeys it.

- Record: `adr/0024-a-platform-any-gate-is-placed-by-load.md` supersedes ADR-0016's "cluster first" for `platform=any` gates only; ADR-0016 is not edited. ADR-0013 was read: it carries the busy-policy deferral, and `platform=x86_64-linux` gates never reach `try_run`'s placement (they are not `platform=any`), so their lane and deferral are unchanged.
- Code: `load::ratio5_milli`, and `cluster::{place, decide, place_this_run}` with a `placement` state file (temp file and rename, mtime-aged 10 minutes), one answer per hook process, one stderr placement line (`cluster.log` keeps one line per fallback); a machine with no cluster configured is not placed. `GREENGATE_PLACEMENT_RATIO` (thousandths) stands in for the load in tests. The pinned choice (`--cluster`, `greengate.rehearse.cluster`) stays on the detached lane, which never reads the signal.
- Tests: thresholds and hysteresis, state file (hold, garbage, age), unreadable signal, line text, non-`platform=any` gates not placed; the integration harness places cluster tests at 900, and an idle laptop (310) keeps the gate with no Job.
- Not done: an end-to-end hook pilot at a chosen load (the unit tests cover `decide` on real files; a hook run needs a trusted cluster configuration).
- PR: greengate#734.
