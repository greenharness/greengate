---
status: active
plan-id: p-01M9DCXWSTFT31PPZV3SES94JJ
branch: feat/slot-replay-reason
repos: [greengate]
adrs: []
---
# Host slots: stop cheap checks queueing like heavy ones

## Review panel

📄 Full reviews: [`2026-12-09-host-slots-light-lane.reviews.md`](2026-12-09-host-slots-light-lane.reviews.md)

👉 **Decide:** none — approve if the bet is that Phase 0's replay (30% saving, gated per phase) may stop the plan before any behaviour changes.
📍 greengate · 3 phases · 1 PR each · next: Phase 0 in a worktree. Panel: architect, backend, rust, po, tui, unix (all sonnet).
**Changed by review:** lease capacity is `cores` with heavy-queue fallback; `setpriority` replaces a `taskpolicy` wrapper that does not exist; `costs.json` written atomically, rollback switches and numbers added.
**Verdicts:** 6 approve-with-changes in both rounds; 17 round-2 findings carried into implementation; words 1148 → 1540 (×1.34, above ×1.25: each addition fixes a wrong or unverifiable statement or adds a rollback number); remove 0, merge 0.

## Picture

```
 today                               after this plan
 -----                               ---------------
 setup:make (0.4 s) --ticket-->      setup:make --known light--> run now
 [ behind cargo test, 60 s ramp ]    cargo test --ticket--> [ slots ]
        |                                         ^
        v                                  CPU busy sampled
  waits minutes                            (ramp 2 s, not 60 s)
```

A cheap check used to queue behind a ten-minute test and wait out a 60 s ramp; after this plan its learned cost sends it past the queue, and the ramp shrinks to about two seconds.

Repo: greengate (`crates/greenharness-slots`, consumers: greengate hooks, `greengate slot run`, relais). Worktree from origin/main, one PR per phase. No relais runs for this work (the person's instruction).

## Context

Slot journal (`~/.local/state/greenharness-slots/waits.jsonl`, last 14 days, 2,098 admissions, cap 3 on 6 cores): 2,719 min waiting; median admit wait 0.04 s, p90 234 s, 512 admissions waited >= 60 s. A third of acquisitions (615 of 1,888) hold the slot under 10 s, and together they hold 25 min of ~6,800 min held. relais's own ledger shows ~749 min of slot wait on 388 sub-10 s checks since 2026-11-25.

Cause (lib.rs `Waiter::poll_with`, ~l.858-905): only the head ticket may be admitted; admission needs a free slot, `load1 < cores + 4 x holder_jobs` (ADR-0022) and 60 s since the last grant (`RAMP`, `admitted-at`). A 0.4 s `setup:make` takes a full slot, waits its turn behind a 10-minute `cargo test`, and rewrites `admitted-at`, delaying the next waiter. `weight` is a slot count (>= 1), so there is no cheaper class. The 60 s ramp exists because `load1` lags (ADR-0014).

Not known: the journal does not record why an admission waited (behind / slots full / load / ramp), so the split of the 2,719 min is unmeasured. Phase 0 measures it.

Prior art used: Slurm EASY backfill (a job that cannot delay the head may jump it), Ninja `.ninja_log` / Bazel learned action cost (classify by history, not declaration), `make -l` and instantaneous CPU sampling instead of a lagging average, `nice` for work not worth gating, GNU jobserver tokens (deferred, out of scope).

Overlap: worktree `amont-wt-queue-estimate` (plan "Hand off before a long queue: predict the wait", 2026-11-23) predicts waits from the same journal; read it before Phase 0 and reuse its reader, do not fork a second one.

## Phase 0 - measure (one PR, ships first)

Files: `crates/greenharness-slots/src/lib.rs`, `crates/greenharness-slots/src/reorder.rs`, `crates/greengate/src/main.rs`.

1. Journal line gains `reason` (`behind|full|load|ramp|none`) taken from the `WaitReason` the poll already computes (`Queue::reason`), recorded on `admitted`/`handed` lines as the reason of the last non-admitting poll. Phase 1 adds `lane=light|heavy`. Readers (`reorder.rs`, the pinned relais crate, `amont-wt-queue-estimate`) must ignore unknown fields (tested).
2. Offline replay tool (`greengate slots replay --since 14d [--json]`, read-only, std-only; logic in `reorder.rs` on the existing journal reader, thin CLI in `main.rs`; plain table of at most 80 columns led by a one-line verdict against the gate; diagnostics on stderr; a bad `--since`, missing journal or empty window each name the cause and next command; BrokenPipe is a quiet exit 0; exit 0 ok, 2 usage, 1 unreadable journal, `--check` exits 1 on a failed gate): feeds journal `at_ms`/`waited_ms`/`held_ms` through candidate rules and prints total and p90 wait per rule: (a) today; (b) commands with p90 held < 10 s skip queue+ramp and no longer rewrite `admitted-at`; (c) ramp 60 s -> 2 s; (d) both. Pairing admitted to released lines by pid + command key, same as the analysis done by hand.
3. Gates, one per phase on its own rule: Phase 1 only if (b) saves >= 30% of wait minutes, Phase 2 only if (c) does; if (c) wins, ship Phase 2 first. Replay ignores knock-on effects and the CPU test: an upper bound. The gate uses only the existing `at_ms`/`waited_ms`/`held_ms`; `reason` serves the later split.

## Phase 1 - learned light lane (ADR-0023, replaces ADR-0022's hooks.host-concurrency; answers ADR-0014's "a queue only some jobs join protects nobody" with a counted lease and demotion; ADR-0024 replaces it in turn)

Files: `crates/greenharness-slots/src/costs.rs` (new), `crates/greenharness-slots/src/lib.rs`, `adr/0023-cheap-checks-skip-the-queue.md` (new).

- Command key = the normalised full command line (as `label` does), never the program name alone.
- State: `<state dir>/greenharness-slots/costs.json`, per key a bounded ring of recent `held_ms` (last 20) written on release under the slot-dir flock (temp file, rename; a corrupt file reads as empty and never aborts a release; at most 256 keys, oldest evicted); p90 over >= 5 samples. Read-only callers (sandbox) fall back to heavy. A test releases 50 times in parallel and loses no sample.
- Light = p90 < 10 s and no ring sample over 60 s (constant `LIGHT_MAX`; env `GREENGATE_SLOT_LIGHT_MS`, then git `greengate.slotLightMs`; `0` disables). Unknown or stale (> 14 d) key = heavy, so the default is today's behaviour.
- A light waiter does not join the ticket queue, does not write `admitted-at`, and takes a lease: a per-holder file with its own flock, counted by scanning live files (a SIGKILL cannot leak it), capacity `cores`. At capacity it falls back to the heavy queue. Light leases count in `holder_jobs`/`own_held` for heavy admission (tested; the (cores+1)th light waiter queues). `greengate slots` marks holders `light`/`heavy` in words and shows `light n/capacity` (tested under `NO_COLOR` and piped). `slot run` runs the child at raised niceness through `setpriority` (reuse `greengate-runtime/src/tree_run.rs`; there is no `taskpolicy` wrapper today and `taskpolicy -b` also throttles I/O); exit code and signal pass through (`sh -c 'exit 3'` returns 3); hook checks take the lane without the priority change.
- Safety: a light key whose latest held_ms > 4 x p90 is demoted to heavy for 24 h. `slot run` prints one stderr line when it takes the light lane or a key is demoted (not under `--quiet`); `greengate slots` shows the demotion expiry.
- Consumers: greengate hooks and `slot run` get it free via `acquire`; relais links the crate, so it picks it up on its next crate bump (note in the PR; no relais edit here).

## Phase 2 - instantaneous utilisation instead of the 60 s ramp (ADR-0024)

Files: `crates/greenharness-slots/src/lib.rs`, `adr/0024-admission-reads-cpu-not-load-average.md` (new).

- `platform::cpu_busy()` reads CPU ticks as a delta against the previous sample kept in a small timestamped file in the slot dir (no sleep, never inside the admission lock; macOS `host_processor_info` + `vm_deallocate` as hand-declared extern with SAFETY comments, Linux `/proc/stat`), injectable through `Probe` for tests; falls back to `load1` when unavailable (so behaviour degrades to today's).
- Admission for Auto sizing: `busy_cores + reserve < cores`, where `reserve` = sum over grants made in the last `RAMP_RESERVE` (default 5 s) of `weight x width` (the new holder's load has not shown yet). `RAMP` constant drops to 2 s; the ADR-0022 `holder_jobs` allowance is kept only for the `load1` fallback.
- `Sizing::Fixed` unchanged. The `own_held` sibling skip (`lib.rs` ~l.896) survives (tested). Rollback: `greengate.slotCpuAdmission=false` restores the ramp and `load1` test. ADR-0024 shows the reserve arithmetic (weight x width against 6 cores); week one measures peak concurrent holders against cores.

## Phase 3 (noted, not planned here)

Backfill for narrower heavy waiters (six weight-2 jobs in 14 days: not worth it); jobserver tokens in place of static width (own programme ticket).

## Non-goals

- No change to relais itself here (a follow-up ticket covers its crate bump and a re-measure of its own ledger), no jobserver tokens, no backfill of heavy waiters, no change to `Sizing::Fixed`.

## Files

- `crates/greenharness-slots/src/lib.rs` (`poll_with`, `record_wait_named`, `RAMP`, `load_limit`), `src/platform` section for `cpu_busy`, new `src/costs.rs` (Phase 1), `src/reorder.rs` (journal reader - update for `reason`).
- `crates/greengate/src/main.rs` + `greengate-runtime` (`slots` subcommand `replay`, `slot run` priority wrapper).
- `adr/0023-*.md`, `adr/0024-*.md`, `adr/HEADS.md`, `.adr.yaml`, `CHANGELOG.md`; run `amont agents-md` in the worktree and stage it (AGENTS.md generated block).

## Verification

- Unit tests beside existing ones in `lib.rs` (they fake `probe.now_ms` and use `Sizing::Fixed`/`scratch` dirs): light key skips queue and does not touch `admitted-at`; unknown key stays heavy; demotion on slow run; Phase 2 reserve blocks a second grant within 5 s and admits after; fallback to `load1` when `cpu_busy` is `None`.
- `cargo test -p greenharness-slots`, then the repo's pre-push gates (heavy tests may flake under load: f10/f18 - rerun alone before judging).
- End to end on this machine: `greengate slots replay` before/after against the real journal; start `greengate slot run -- true` behind a held `sleep 120` heavy slot and show it runs immediately once its key is learned; confirm `greengate slots` lists it. Pass: it starts in under 2 s.
- Re-measure after one week against the baseline (2,098 admissions, p90 234 s, 512 long waits). Pass: p90 <= 90 s and under 150 long waits per 14 days. Roll back (`slotLightMs=0`, `slotCpuAdmission=false`) if heavy-job held time rises over 20% or `load1` passes 2 x cores during a light admission. A 12-way burst of `true` keeps `load1` under that bound.

## Code review
- greengate: backend, lang:rust, unix (tui left out of code review: the CLI output change is small and covered by the tested rendering; architect left out: no new crate; the journal change touches `reorder.rs`, shared with `amont-wt-queue-estimate`)

## Decisions left to the person

None blocking. Defaults chosen: light threshold 10 s, ring of 20, ramp 2 s, reserve 5 s; each is a constant with a git-config override and can be tuned from the Phase 0 replay.

## Decision log

- 2026-12-09, Phase 0 gate. Replay of the 14-day journal (2,100 admissions) with the queue re-simulated: today's rules (load test off) reproduce 783 of 2,733 recorded wait minutes (29%), p90 58 s against 235 s, so the replay cannot rank alternatives. Gate (b), the learned light lane, saves 6% against a 30% gate: only 83 of 615 holds under 10 s belong to keys that are consistently light (`pre-commit-clippy` p50 13 s, p90 118 s; the `test-selected` checks are bimodal too). 90% of waiting minutes are in 514 admissions that ended with all 3 slots held, by 13-minute `cargo test` holders. Prototype: `sim.py` in the session scratchpad.
- 2026-12-09, the person chose "measure first". Phase 0 ships the journal fields only, with a deviation from item 1: the journal records milliseconds per reason accumulated across polls (`behind_ms`, `full_ms`, `load_ms`, `ramp_ms`) and the dominant `reason` on `admitted` rows (a `handed` row is a wait of nothing and carries none; absent means not measured), not the last poll's reason, which would almost never read `behind` and would over-report the ramp (advisor). Items 2 and 3 (the Rust `slots replay` tool and its gate) are not built: the replay failed to calibrate, and a direct measurement of the split replaces it.
- Phases 1 and 2 are on hold until about a week of data answers where the wait goes. Phase 1 as designed is dropped unless that data shows a better light signal than the per-key p90.

## Outcome (Phase 0)

Phase 0 shipped without the replay tool; see the decision log. Phases 1 and 2 stay `active` on hold. Next action: after about a week of journal data, read `reason` and `*_ms` on `admitted` rows and decide Phase 2 (CPU admission) from the real split.

Verification observed (Phase 0, 2026-12-09):
- `cargo test -p greenharness-slots --locked`: 149 passed, 0 failed (new: `waited_by_charges_each_stretch_to_the_reason_before_it`, `a_lease_carries_what_its_waiter_waited_for`, `dominant_names_the_longest_wait`, and the `record_wait_named` context test extended).
- `greengate run pre-commit-clippy` and `pre-commit-test-selected`, run locally after the commit deferred them: both exit 0.
- End to end, the built `greengate` with `GREENHARNESS_SLOT_DIR` isolated and `GREENGATE_HOST_SLOTS=1`: `slot run -- sleep 3` held the slot, `slot run -- true` waited behind it. Rows: first `"reason":"none"`, all `*_ms` 0, `waited_ms` 3; second `"reason":"full","behind_ms":0,"full_ms":2077,"load_ms":0,"ramp_ms":0`, `waited_ms` 2083 (the 6 ms is the time before its first poll, charged to none).
- Not checked here: the pinned relais crate's journal reader and `amont-wt-queue-estimate` ignore the extra keys (the fields are additive; each reader's own test is the check, at its next crate bump).

## Implementation review

- implementation-review (opus): approve-with-changes in round 1, approve in the Delta; blocking names and sleep fixed, changelog corrected, verification record added here.
- code-review backend (sonnet): approve-with-changes, then approve; handed-row claim fixed, test of nothing dropped, poll-gap limit documented.
- code-review lang:rust (sonnet): approve-with-changes, then approve; sleep removed, `dominant` tested per reason; seven-parameter `record_acquisition` kept: deliberate, clippy passes.
- code-review unix (sonnet): approve in round 1, carried.

<!-- panel: repos=greengate reviewers=architect,backend,language,po,tui,unix body-sha=96ef0bfd39f6 -->
