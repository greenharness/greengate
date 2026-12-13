---
status: active
branch: prog/follow-ups/f61-placement-signal-supersedes-adr-0016
repos: [greengate]
ticket: greengate:follow-ups/f61-placement-signal-supersedes-adr-0016
adrs: [ADR-0016, ADR-0013, ADR-0024]
plan-id: p-01M9RRRZ26AWRNDNDXC9FF5ZCZ
---
# A platform=any gate is placed by the laptop's load

## Review panel

👉 **Decide:** none — approve if a platform=any gate may stay on the laptop below 0.75 load, under a new ADR.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** atomic state file with 10-minute mtime age; one `OnceLock` placement per process; one stderr and `cluster.log` placement line.
**Verdicts:** round 1 four approve-with-changes; round 2 two approve, two approve-with-changes (pilot entry and a one-clause `OnceLock` note carried into implementation); words 416 → 748 (×1.80, review-driven fixes); remove 0, merge 0.
📄 Full reviews: [docs/plans/2026-12-13-placement-signal-supersedes-adr-0016.reviews.md](2026-12-13-placement-signal-supersedes-adr-0016.reviews.md)

## Picture

none: one decision function and one call site.

## Problem

ADR-0016 sends every trusted `platform=any` gate to the cluster whenever
`set executor cluster` is on (`External::run` asks the `cluster` module
first). relais's placement policy (homelab-offload t08, decided 2026-12-13)
says the laptop's load decides: a Job has a start-up cost, and an idle laptop
runs a lint faster than a pod does.

## Decision

A new record (ADR-0024, `hooks.cluster-placement`, citing t08's figures for the
thresholds) overrides ADR-0016's "asks the cluster first" for `platform=any`
gates only. ADR-0016 is not edited; every other part of it (opt-ins, proof
rules, fallback order, notes) stays.

- The signal is `load5 / ncpu`, read in the hook process on the laptop:
  `ratio_milli = avg5_milli / max(cores, 1)` in u64, thresholds 750 and 500
  as constants.
- A gate leaves the laptop at 750 or more and comes back below 500. Between
  the two the placement stays what it was last time, kept in the file
  `placement` of the common git directory's `greengate/` state directory,
  holding `local` or `cluster`. It is written by temp file and rename when the placement changes; its mtime
  is touched on every other decision (so the 10-minute age, read from the mtime,
  counts from the last decision); it never takes a lock. A file that is absent,
  empty, unparseable, unlocatable or older than 10 minutes counts as absent:
  local. A write failure warns and the run goes on.
- One hook process places once and keeps the answer in a process-wide
  `OnceLock` that every `try_run` call reads (gates may run in parallel): a
  run never moves. The load read and the state file sit behind a seam so a
  test can show two calls under different loads return the first answer.
- Below the threshold the gate runs here, as after a cluster fallback, with no
  `cluster.log` fallback line (it is a placement, not a failure).
- One line per hook process, to stderr, plain text, no colour: `greengate: placement:
  local (load5/ncpu 0.310, set executor local to pin)`, the figure being `ratio_milli` printed as `{}.{:03}` in integer maths (749 prints `0.749`; a test covers it), with `holding previous
  placement` between the thresholds and `load unreadable, using cluster` when
  there is no signal. The same line goes to `cluster.log`.
- Signal unreadable (`getloadavg` below 2 values, `available_parallelism`
  failing, NaN): the old order (cluster), because no signal exists; no state is
  written then.
- Unchanged: the opt-ins; the detached lane (`--cluster` and
  `greengate.rehearse.cluster` are the pin and override the signal); reuse of
  an earlier cluster token (checked before `try_run`); `platform=x86_64-linux`
  gates (`try_run` never places them; ADR-0013's deferral and the Linux-only
  skip are untouched).
- Precedence, stated once: `--cluster` flag, then `greengate.rehearse.cluster`,
  then `set executor`, then the load signal, then the default.

## Phases

### Phase 1: one PR

- `load.rs`: `ratio5_milli()` reads the 5-minute average from one
  `getloadavg` call (the non-linux, non-macos stub stays `None`); the `Load`
  struct is not touched.
- `cluster.rs`: pure `place(ratio_milli, previous) -> Place`, the state file,
  the `OnceLock`; `try_run` asks it after the `platform=any` and
  `executor cluster` checks and returns `false` for `Place::Local`.
- `adr/0024-a-platform-any-gate-is-placed-by-load.md`, the `.adr.yaml` key,
  `adr/HEADS.md` via `greentopo heads --write`; ADR-0016 gets no edit.
- `docs/configuration.md`: the placement paragraph and precedence beside
  `executor`.
- A `changes/` fragment.

## Verification

- Unit tests of `place`: 749 stays local, 750 leaves, 600 from cluster stays on
  the cluster, 500 from cluster stays, 499 returns local; no previous state
  means local below 750.
- Pin tests: at load 300 with `executor cluster`, `--cluster` and `greengate.rehearse.cluster` still send a gate to the cluster (the detached lane never reads the signal).
- Tests: `place` is not consulted for `x86_64-linux` or a non-cluster
  executor; two calls under different loads in one process give the first
  answer; an unreadable signal goes to the cluster and writes no state; a
  corrupt, empty or 10-minute-old `placement` file reads as absent; a local
  placement writes no `cluster.log` fallback line; a gate with a reused cluster
  token still skips when placed local; the placement line text for local,
  cluster, holding and unreadable.
- `cargo test -p greengate-runtime cluster::` and `cargo test -p
  greengate-runtime load::` (one filter per run), and the repository's gates at
  commit.

## Non-goals

No change to the detached lane, the pin, proofs, or notes; no config knob for
the thresholds.

## Code review

- greengate: backend, lang:rust (unix, tui left out: no new command or output beyond one placement line)

<!-- panel: repos=greengate adds=lang:rust reviewers=backend,lang:rust,tui,unix body-sha=5fe3924296d2 -->
