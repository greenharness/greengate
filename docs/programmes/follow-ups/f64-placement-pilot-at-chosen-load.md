+++
type = "task"
mode = "hitl"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A real hook run places a `platform=any` gate by the load

## Question

f63 (greengate#734) made the laptop's `load5 / ncpu` place a `platform=any` gate (ADR-0024): to the cluster at 0.75 or more, back below 0.5. Its unit tests cover `cluster::decide` on real files, and the integration harness pins the signal with `GREENGATE_PLACEMENT_RATIO`, but no real pre-commit or pre-push hook has been run at a chosen load, because that needs a trusted cluster configuration on the machine. Does a real hook, in a repository with `executor cluster`, place the gate on each side of the thresholds, print one stderr placement line, and keep a run already placed where it is?

## Look at

- `adr/0024-a-platform-any-gate-is-placed-by-load.md` and f63's Resolution.
- `cluster::{place, decide, place_this_run}` and `load::ratio5_milli`.
- The trusted cluster configuration (`greengate.cluster.kubeconfig`, `greengate.cluster.image`) the person has to provide; mode is `hitl` for that reason.

## Answer looks like

A Resolution with the commands run and their output: one hook run at a ratio at or above 0.75 that creates a Job, one below 0.5 that runs on the laptop with no Job, and one in between that holds the last place. If the real run disagrees with the tests, a merged fix with a test.

## Resolution

gist: A real `pre-commit` hook places a `platform=any` gate as ADR-0024 says: cluster at 0.9 and at the machine's real load, local at 0.4 and 0.3, and holding the last place at 0.6; no code change.

Run on 2026-12-14 from this branch's debug build (the installed greengate 6.17.0 predates f63), in a scratch repository whose trusted `greengate.conf` is `set executor cluster` plus `pre-commit placed-lint *.txt block platform=any true`, with the machine's real `greengate.cluster.*` keys (homelab kubeconfig, pinned image). Each run was `greengate --hooks-dir .git/hooks pre-commit` on a changed tree (so no cluster token was reused), with `GREENGATE_PLACEMENT_RATIO` set except the last, which read the real load. Every run exited 0, and all eight ran within a few minutes of each other (under the 10-minute memory age). The ratio is given in thousandths: `GREENGATE_PLACEMENT_RATIO=900 greengate --hooks-dir .git/hooks pre-commit`, for example; the last run unset it. A full pair of lines: `greengate: placement: cluster (load5/ncpu 0.600, holding previous placement)` then `placed-lint: running on the cluster`, and `greengate: placement: local (load5/ncpu 0.600, holding previous placement)` with no cluster line.

| Ratio (load5/ncpu) | Remembered | stderr placement line | Gate |
|---|---|---|---|
| 0.900 | none | `placement: cluster (load5/ncpu 0.900, set executor local to pin)` | `placed-lint: running on the cluster` |
| 0.400 | cluster | `placement: local (load5/ncpu 0.400, set executor local to pin)` | ran here, no cluster line |
| 0.600 | local | `placement: local (… 0.600, holding previous placement)` | ran here |
| 0.300 | local | `placement: local (… 0.300, set executor local to pin)` | ran here |
| 0.600 | local | `placement: local (… 0.600, holding previous placement)` | ran here |
| real, 60.103 (load 721 on 12 CPUs) | local | `placement: cluster (load5/ncpu 60.103, …)` | `running on the cluster` |
| 0.600 | cluster | `placement: cluster (… 0.600, holding previous placement)` | `running on the cluster` |
| 0.900 | cluster | `placement: cluster (…)` | `running on the cluster` |

- One placement line per hook process, `placement` in `.git/greengate/` held `cluster` or `local` accordingly, and `cluster.log` was never written (no fallback).
- A Job was observed on one run only: `kubectl get jobs -w` in `greengate-gates`, started for the last 0.9 run, showed `greengate-gate-slot-0` Running, then `Complete 1/1` after 11 s. The other cluster runs are inferred from the stderr `running on the cluster` line, and the local runs from its absence; `get jobs` listed no Job between runs (they are garbage-collected soon after).
- Not shown by a hook run: that a gate already placed never moves inside one hook process (a second `platform=any` gate in the same process). That stays covered by f63's unit tests; the scratch repository has one gate.

The real run agrees with the tests, so no fix was needed.
