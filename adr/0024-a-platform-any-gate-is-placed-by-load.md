---
id: ADR-0024
status: accepted
decisions:
  - key: hooks.cluster-placement
    scope: hook-binary
    choice: "A trusted `platform=any` gate in a repository that says `set executor cluster` leaves the laptop for the cluster (ADR-0016's Job) only when the laptop's `load5 / ncpu`, read in the hook process on the laptop, is 0.75 or more, and runs there again below 0.5; between the two it stays where it last ran (a one-token file `placement` in the common git directory's `greengate/` directory, written by temp file and rename, counted absent when unreadable or older than 10 minutes by its mtime, which every decision renews). A hook process decides once and keeps the answer: a run already placed never moves. Below the threshold the gate runs on the laptop as after a cluster fallback, with no `cluster.log` fallback line; an unreadable signal keeps ADR-0016's order (cluster). Each hook process says its placement once, on stderr. The opt-in (`set executor cluster`, the pinned image) and the pinned choice (`--cluster`, `greengate.rehearse.cluster`: the detached lane never reads the signal) are unchanged, as are `platform=x86_64-linux` gates, which the laptop's load never places: they run on the lane and take ADR-0013's deferral (CI runs them) when it is unavailable. For `platform=any` gates this replaces ADR-0016's rule that `External::run` asks the cluster first; the rest of ADR-0016 stands"
    first: true
    reason: A Job has a start-up cost, a pod, a bundle and a wait for the pod, that an idle laptop does not pay for a lint or a type check; the cluster earns its place only while the laptop is the thing that is slow (relais's placement policy, homelab-offload t08, decided 2026-12-13). The two thresholds keep a load hovering near one value from moving the same gate back and forth
---
# 0024 — a `platform=any` gate is placed by the laptop's load

Plan: [`docs/plans/2026-12-13-placement-signal-supersedes-adr-0016.md`](../docs/plans/2026-12-13-placement-signal-supersedes-adr-0016.md);
ticket f61 of the follow-ups programme. The rules come from relais's
homelab-offload programme, ticket t08, its placement policy (agent-decided,
reopenable).

## Context

ADR-0016 sends every trusted `platform=any` gate to the cluster whenever
`set executor cluster` is on. That order was made when the laptop ran at a
load of 150–200 on 12 CPUs. t08 chose the laptop's own load as the signal:
the cluster is for the moments the laptop is slow, not for every gate.

## Decision

- **The signal.** `load5 / ncpu`, from `getloadavg` and the logical CPU
  count, on the laptop, never inside a container. In thousandths it is
  `avg5_milli / max(cores, 1)`; the constants are 750 and 500.
  `GREENGATE_PLACEMENT_RATIO`, a whole number in thousandths, stands in for
  it when set (tests, or reproducing a placement); any other value is ignored.
- **The rule.** At 750 or more the gate goes to the cluster; below 500 it
  runs here; between the two it stays where it last ran, and runs here when
  nothing is remembered.
- **The memory.** One token, `local` or `cluster`, in `placement` of the
  common git directory's `greengate/` directory. A temp file is renamed over
  it on every decision, so its age counts from the last decision. A file that is absent,
  empty, unparseable, unlocatable or older than 10 minutes counts as absent. A
  write failure warns and never fails a gate.
- **Only where a cluster is configured.** A machine with no
  `greengate.cluster.kubeconfig` or `greengate.cluster.image` is not placed:
  no placement line, no state, and its one fallback line as before.
- **Once per run.** The first `platform=any` gate of a hook process decides;
  every later gate of that process gets the same answer.
- **When there is no signal.** `getloadavg` giving fewer than two values, the
  CPU count unreadable, or a non-finite value: ADR-0016's order, cluster. No
  state is written.
- **What it says.** `greengate: placement: local (load5/ncpu 0.310, set
  executor local to pin)`, or `… holding previous placement)`, or
  `greengate: placement: cluster (load unreadable, using cluster)`, once per
  hook process on stderr.

## Not changed

- The three opt-ins of ADR-0016, the proof rules, the fallback order and the
  notes. A cluster fallback still re-runs the gate here.
- The pinned choice. `greengate rehearse --cluster` and
  `greengate.rehearse.cluster true` send the rehearsal's gates to the detached
  lane (ADR-0017) whatever the load; precedence: the flag, then the machine
  key, then `set executor`, then `GREENGATE_PLACEMENT_RATIO`, then the load
  signal.
- A cluster token reused for an unchanged tree skips the gate before a
  placement is asked.
- `platform=x86_64-linux` gates: the laptop's load does not place them. They
  run on the lane, and when it is unavailable they take ADR-0013's deferral
  (no stamp, CI runs them) and never run on the laptop; where `onBusy` is not
  `defer` the push waits for the lane as it does today.

## Consequences

- On an idle laptop a `platform=any` gate no longer pays for a Job. It
  stamps and attests as a local pass.
- Off switches are unchanged: `set executor local`, or unset the kubeconfig.
- Reopen by writing a record that replaces this one; the thresholds are
  constants, not configuration.
