---
status: done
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
**Changed by review:** atomic state file with 10-minute mtime age; one `OnceLock` placement per process; one stderr placement line.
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
  holding `local` or `cluster`. It is written by temp file and rename on every decision (so the 10-minute age, read from the mtime, counts from the last decision); it never takes a lock. A file that is absent,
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
  there is no signal.
- Signal unreadable (`getloadavg` below 2 values, `available_parallelism`
  failing, NaN): the old order (cluster), because no signal exists; no state is
  written then.
- Unchanged: the opt-ins; the detached lane (`--cluster` and
  `greengate.rehearse.cluster` are the pin and override the signal); reuse of
  an earlier cluster token (checked before `try_run`); `platform=x86_64-linux`
  gates (`try_run` never places them; ADR-0013's deferral and the Linux-only
  skip are untouched).
- Precedence, stated once: `--cluster` flag, then `greengate.rehearse.cluster`,
  then `set executor`, then `GREENGATE_PLACEMENT_RATIO` (thousandths, tests
  and reproduction), then the load signal, then the default.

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

Observed on the pushed tree (input → expected → actual):

- `place`: 749, 750, 600 from cluster, 500 from cluster, 499 from cluster, 600 with no state → local, cluster, cluster, cluster, local, local → as expected (`a_gate_leaves_at_750_returns_below_500_and_holds_between`).
- State file: 900 then 600 then 400 → cluster, cluster, local, file `cluster` then `local`; garbage, empty and missing read as absent → as expected; a file 10 minutes old reads as absent, a decision rewrites the file, which renews its age (`the_state_file_*`, `an_old_state_file_*`).
- One answer per run: a first read of 900 then a read that panics if called → cluster both times (`a_run_is_placed_once_and_never_moves`).
- Unreadable signal → cluster, no state file written; `ratio_milli(NaN)` is `None` (`an_unreadable_signal_*`, `load::` test).
- Line text for local, cluster-held and unreadable, under 80 columns (`the_placement_line_*`).
- An `x86_64-linux` gate under default settings → `try_run` returns false (`only_a_platform_any_gate_asks_for_a_placement`). That test cannot tell the platform guard from the executor guard, and no test observes that no placement was asked; the platform guard itself is `is_platform_any`, covered in `a_linux_gate_rides_the_lane_and_has_no_laptop_token`. `--cluster` is `wanted`, and `wanted` reads no load (`the_flag_pins_*`).
- A future mtime reads as absent and a failed rename leaves no staged file (`a_future_mtime_*`).
- CI fix (third delta): an idle CI runner kept every cluster test's gate local, so `cluster_gates`/`detached_cluster` failed on PR #734. `GREENGATE_PLACEMENT_RATIO=900` in the test harness places them on the cluster; `an_idle_laptop_keeps_a_platform_any_gate_and_says_where_it_ran` covers 310 → local, no Job, no `cluster.log` line. The placement line no longer goes to `cluster.log` (that file stays one line per fallback), and a machine with no cluster configured is not placed (`every_non_pass_reruns_the_gate_locally`'s mode with the kubeconfig key unset: says nothing; a kubeconfig path that does not exist is `Misconfigured` and is still placed). 81 cluster tests pass locally.
- Not done, said plainly: a real hook run at a chosen load (it needs a trusted cluster configuration and kubeconfig on this machine), and a test that a reused cluster token still skips under a local placement (visible in the code: `vouched` is checked earlier in `External::run`). `GREENGATE_PLACEMENT_RATIO` (thousandths) stands in for the host's load in the integration tests: `cluster_gates` runs at 900, and `an_idle_laptop_keeps_a_platform_any_gate_*` runs at 310 and checks the line, the local run and an empty `cluster.log`.

## Implementation review

- implementation-review (opus): round 1 approve-with-changes (tests, seam, `tmp`, same-line reason); delta approve-with-changes, its same-line reason, the platform test wording and the flag entry fixed here. 82k, 84 s.
- backend (sonnet): round 1 approve-with-changes (missing tests, seam, temp file, future mtime); delta approve-with-changes, the two fault-path tests added. 38k.
- lang:rust (sonnet): round 1 approve-with-changes (global in a test, `cfg!(test)`, repeated mapping); delta approve-with-changes, `ratio_milli` private and `placed` renamed. Deliberate: scratch dirs under the temp dir.
- Second delta (tree d2790a9): implementation-review approve-with-changes, deliberate: the platform test cannot separate the two guards, said in Verification; backend and lang:rust approve. 40k.

## Non-goals

No change to the detached lane, the pin, proofs, or notes; no config knob for
the thresholds.

## Code review

- greengate: backend, lang:rust (unix, tui left out: no new command or output beyond one placement line)

<!-- panel: repos=greengate adds=lang:rust reviewers=backend,lang:rust,tui,unix body-sha=5fe3924296d2 -->
