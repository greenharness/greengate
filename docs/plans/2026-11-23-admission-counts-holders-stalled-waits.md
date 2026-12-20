---
status: active
branch: fix/hsa-t11
repos: [greengate, relais, greenbelay]
adrs: [ADR-0022]
plan-id: p-01M83QVZ0P9JBMHBJP5R88YRME
---
# Admission counts holders; stalled waits defer

## Review panel
👉 **Decide:** none — approve if a stalled wait deferring to CI, with an hour-long completion so land still pushes, is the t03 decision built.
📍 amont, relais, greenbelay · 6 phases · 3 releases · next: Phase 1. Panel: architect, backend, rust, po, tui, unix (opus), codex.
**Changed by review:** a pre-stage deferral writes an hour-long `Completion::Deferred`; relais's overrun stays off the coordinator queue and below `exhausted()`; `now` is env-only, never committed.
📄 Full reviews: [2026-11-23-admission-counts-holders-stalled-waits.reviews.md](2026-11-23-admission-counts-holders-stalled-waits.reviews.md)
**Verdicts:** final: 3 approve, 3 approve-with-changes (low); codex rework, answered by its blocker's edit. 17 carried; words 1760 → 2327 (×1.32, blocker exempt); remove 0, merge 0.

## Picture

```
 today
 job --queue--> budget spent? --yes--> run unqueued (load 400+)
                   |
                   `--no--> load1 < cores? --> slot

 after this plan
 job --queue--> stalled 300 s, or ceiling? --yes--> defer / exit 75
                   |
                   `--no--> load1 < cores + 4 x holder jobs? --> slot
                   |
 job --now--------------------------> run unqueued (journalled)
```

A queued job used to run anyway once its budget ran out; now it waits while
the line moves and defers when it stalls.

## Goal

Ticket t11 of `host-slot-admission` builds t01 (holders' own load stops
blocking the next slot), t02 (a wait ends when the line stalls, not when a
budget runs out in a moving line) and t03 (a stalled check defers or exits
75; skipping the queue is an up-front, journalled choice). ADR-0022 records
it.

## Non-goals

- The physical-core cap, the floor (nothing held, admit) and the 60 s ramp stay
  as they are.
- The relais coordinator's model-work queue (`runner/launch.rs`, which also
  charges `admission_wait_seconds`) is a different line, with no journal. It
  gets a follow-up ticket.
- No detached wait for `slot run` (fog), and `slotWait` stays hard (Decision
  log).
- No reorder (t13), held-marker check (t15) or relais setup lease (t12).
- No memory-pressure input to admission (fog).

## Code review

- amont: backend, lang:rust, unix, architect (tui left out: stderr wording only, no screen)
- relais: backend, lang:rust, architect (unix, tui left out: no shell or screen change)
- greenbelay: backend, lang:rust (unix, tui, architect left out: one advise rule's argument parsing)

## Behaviour

### Admission (crate `greenharness-slots`, `Waiter::poll_with`)

Automatic sizing, when a slot is already held: the head is admitted when a slot
is free, the ramp has passed, and `load1 < cores + LOAD_PER_JOB × Σjobs`, with
`LOAD_PER_JOB = 4`. t01 derived it: one holder at `jobs 2` measured 12.3
against an idle baseline of about 4, so about 4 per job. ADR-0022 repeats the
arithmetic.

- `Σjobs` sums `jobs` once per lease, by its `lease` id, over the live holder
  records of the held slots.
- A held slot with no readable record, or a record without `jobs`, counts
  `parallelism(1, cores, cap)`, 2 here. One crate function gives Σjobs to
  `poll_with` and `occupancy()` (lib.rs:1072), so the journal's `holder_jobs`
  is the threshold's.
- The waiting reason uses the same threshold. `WaitReason::Load` gains
  `holder_jobs`, and `describe()` reads `load 31.0 >= 14 (6 cores + 4×2 holder
  jobs)`.
- Fixed sizing and the floor are unchanged.

### The stall clock (crate, new `Stall`)

`Stall::new(window, now_ms)` and `Stall::observe(&mut self, waiter, &queue,
now_ms) -> bool` define one rule, shared by greengate and relais:

- The idle time is `now_ms.saturating_sub(max(the start of the wait, the last
  admitted-at stamp, this waiter's last position change))`. All three marks are
  wall-clock milliseconds from the injected `now_ms`. A stamp ahead of `now`, or
  a backwards step, gives an idle time of 0, never a panic. A test covers a
  future-dated stamp.
- `observe` returns true once the idle time reaches `window`.
- A poll that missed the admission lock (`queue.reason == None`) moves no mark.
- `admitted-at` is read by the crate (`admitted_at(dir)`), so both tools read it
  the same way.
- `STALL = 300 s` is the default window. `GREENHARNESS_SLOT_STALL_S`
  overrides it, a test seam beside `GREENHARNESS_SLOT_DIR`.

### How each caller ends a wait

| Caller | Stall window | Hard ceiling | When the wait ends | Budget that no longer ends a moving wait |
|---|---|---|---|---|
| hook check, `onBusy wait` (default; also rehearsal and pre-stage) | 300 s | `greengate.timeout` (3600 s when 0) | **defers to CI** (was: runs unqueued) | `greengate.timeout` is the ceiling, as before |
| hook `warn` check in land's pre-stage | 300 s | `greengate.warnSlotWait` (600 s), capped by the ceiling | **defers** (was: runs unqueued) | — |
| hook check, `onBusy defer` | — | `slotWait` (60 s) | defers, unchanged | none (deliberate) |
| hook `warn` check outside a rehearsal | — | 0 | defers at once, unchanged | — |
| `slot run` | min(300 s, `--max-wait`) | `--max-wait` (90 s) | exits 75, unchanged | none (deliberate: Bash limit) |
| relais verification command | 300 s | the run's total budget | `deferred` row, the run blocks `admission_wait_exhausted` | `admission_wait_seconds` |

- The sibling-holder extension (an `onBusy defer` check that waits to the ceiling
  while its own process holds a slot) is kept. It now also ends on a stall.
- A check deferred in a rehearsal or a pre-stage writes a
  `Completion::Deferred` record (`refs/notes/amont-gate-done`), which answers
  for an hour, as `Unavailable` does (`gate_stamp.rs:965`). It is never a
  stamp or an attestation. Without it, land's push would refuse with
  `evidence-missing` (ADR-0018: `dispatch.rs:1580`), since a deferral records
  nothing today (`dispatch.rs:1878`). With it, land pushes and CI runs the
  gate. A changed tree or gate token voids it. An older binary does not read
  the word, so the record answers nothing there.
- The deferral text names its cause. A stall says `deferred to CI: the host slot
  line made no progress for 300 s (position N)`, and `slotWait` keeps
  `(greengate.onBusy defer)` (`host_slots.rs:338`). The roll-up
  (`dispatch.rs:2115`) gives the same cause. `run now:` advises
  `GREENGATE_ON_BUSY=now`, and the `onBusy wait` hint is dropped for stalls,
  because under ADR-0022 `wait` defers too.

### Skipping the queue up front (t03)

- `greengate slot run --now -- <cmd>` runs at once, unqueued and bounded to
  its width. The journal gets one row with outcome `now`. `--now` is a boolean
  flag. `--now=x`, or `--now` with `--max-wait`, exits 2.
- `GREENGATE_ON_BUSY=now` does the same for every heavy hook check of that run,
  with outcome `now`. A one-line note names the setting. `now` is refused in
  `greengate.onBusy` and `set onBusy` (the manifest stays `wait|defer`), so no
  committed file skips the queue. Precedence: `--now`, then `GREENGATE_ON_BUSY`,
  then `greengate.onBusy`, then `wait`; the variable does not affect `slot run`.
- `--on-timeout` is removed. `--on-timeout run` exits 2 with
  two lines, each under 80 columns: `greengate: --on-timeout was removed
  (ADR-0022): a wait that ends runs nothing` and `  skip the queue up front:
  greengate slot run --now -- <cmd>`.
  `--on-timeout exit` is accepted for one release, since it was the default,
  with a one-line deprecation note on stderr. Its exit status is unchanged.
- Exit 75 says why: `no progress in the host slot line for 300s` (stall) or
  `no host slot within --max-wait 90s` (ceiling), then `` `<label>` did not
  run; retry later, or pass --now to skip the queue``.

### relais (`verify/heavy.rs`, `policy/budgets.rs`)

- `take()` keeps a `Stall` (300 s). When `admission_wait_seconds` is spent but
  the line moved within the window, the wait goes on.
- Time past the spent admission budget is charged to a new
  `admission_overrun`, never to `admission_waited`. This keeps
  `Budgets::exhausted()` (`engine.rs:718`, `engine.rs:838`, `attempt.rs`)
  from ending the run after the grant: `exhausted_waits` tests `>=` (budgets.rs:386), so `admission_waited` is held below the limit while the line moves, and the Phase 5 test asserts `exhausted()` is None after a grant with a non-zero overrun. It is still out of work and inside the
  total.
- A stall ends the wait as the spent budget does today: a `deferred` row, then
  `blocked (admission_wait_exhausted)`, with the event reason `the host slot
  line made no progress for 300 s at position N`.
- The overrun applies to the host-slot wait alone. The coordinator queue
  (`heavy.rs:779`, `runner/launch.rs:133`) also charges
  `WaitKind::Admission`, and it keeps its exhaustion unchanged.
  `Queue::charging` settles the guard when the wait switches between the
  two. A test covers coordinator → host slot (overrun) → coordinator, where
  the coordinator still exhausts.
- The disk wait is unchanged.
- `admission_overrun` lives in the in-memory `Spent` (budgets.rs:124), like
  `admission_waited`. Nothing persists it, so no ledger migration follows.

### The journal

A wait row that did not admit carries `"end": "stalled"` or `"end": "ceiling"`,
through a new `WaitContext::end` field. relais builds `WaitContext` with
`..default()`. amont's own literal (`host_slots.rs:600`) gains the field.

### greenbelay (`heavy-build-unqueued`)

`slot run --now` counts as unqueued, as `--on-timeout=run` did. A
`--on-timeout=run` clause is still recognised: under greengate 5.0 it runs
nothing, so it is no longer advised as unqueued, and the advice names
`--now`.

## Phases

- [x] Phase 1 — crate: admission threshold, `WaitReason::Load.holder_jobs`,
  `Stall`, unit tests (t01's two cases, and t02's red test: position 10, an
  admission every 60 s, not stalled after 400 s; its pair, stalled at 300 s):
  `crates/greenharness-slots/src/lib.rs`
- [x] Phase 2 — greengate: `wait_for_slot` takes a window and a ceiling, with
  a clock seam; end → defer for `wait` and the pre-stage; `now` in
  `resolve_busy` and its complaint (`host_slots.rs:163,166`), but not in the
  manifest; `slot run --now` (a boolean flag kind in `parse`), the stall
  window, the two exit-75 messages; `--on-timeout` removed from the parser,
  both usage strings and the module doc (`slot_cmd.rs:4,10,33`); tests:
  `crates/greengate-runtime/src/host_slots.rs`,
  `crates/greengate-runtime/src/slot_cmd.rs`,
  `crates/greengate-runtime/src/dispatch.rs`,
  `crates/greengate-runtime/src/gate_stamp.rs`, `crates/greengate/src/main.rs`,
  `crates/greengate/tests/it/slot_run.rs`
- [x] Phase 3 — the decision and docs: ADR-0022 replaces the heads of
  `hooks.host-concurrency` (ADR-0021) and `hooks.busy-policy` (ADR-0013), naming
  ADR-0009's lineage, and the head of `hooks.gates-before-connection`
  (ADR-0018) to add the hour-long deferral completion, taking effect with the
  greengate 5.0.0 install; `aval heads --write`:
  `adr/0022-waits-end-on-a-stalled-line.md`, `adr/HEADS.md`,
  `docs/host-slots.md`, `CHANGELOG.md`
- [x] Phase 4 — release greengate 5.0.0 (crates.io included) and install it
  on this machine, only after t14's 24-hour window has closed and t14 is
  recorded: `Cargo.toml`, `CHANGELOG.md`
- [x] Phase 5 — relais: bump `greenharness-slots = "5"`, `Stall` in
  `take()`, `admission_overrun`, tests (a moving line outlives the admission
  budget, and the run is not ended after the grant; a stalled line blocks at
  300 s), a relais record replacing `execution.resource-budgets` (ADR-0010 row `admission_wait_seconds`: a moving line outlives it, overrun charged to the total only) with `aval heads --check`, pointer plan, release and install:
  `crates/relais/Cargo.toml`, `crates/relais/src/verify/heavy.rs`,
  `crates/relais/src/policy/budgets.rs`, `CHANGELOG.md`,
  `docs/plans/2026-11-23-admission-counts-holders-stalled-waits.md`
- [x] Phase 6 — greenbelay: `--now` counts as unqueued, and the advice
  names it; release and install:
  `crates/greenbelay-guard/src/rules/heavy_build_unqueued.rs`,
  `crates/greenbelay-guard/tests/corpus/heavy-build-unqueued.cases`,
  `docs/rules.md`, `CHANGELOG.md`

Phases 1–3 are one amont PR, merged now; no amont release is cut from main until t14 closes. Phase 4 waits for t14 (due
2026-11-24). Phases 5 and 6 need the crate on crates.io and greengate 5.0
installed.

## Decision log

- 2026-11-23 — `--max-wait` stays a hard deadline, because `slot run` lives
  inside Claude Code's 120 s Bash limit. A moving line past it would be killed
  queued, with no exit 75 to read. Re-run on the journal since 2026-11-21
  18:00: 50 `slot run` timeouts, 6 of them while the line moved. None of them
  is saved, where t02 counted 14 under its looser rule. A detached wait is the
  fix, filed as fog.
- 2026-11-23 — `onBusy defer`'s `slotWait` stays hard: 103 deferrals, 14 of them
  while the line moved. A deferral is the repository's chosen outcome, and it
  adds no load to the host, so it is not a timeout in t02's sense.
- 2026-11-23 — t03's "ADR-0009 is amended" is recorded as ADR-0022. The live
  heads of the two keys are ADR-0021 and ADR-0013 (ADR-0009's
  `hooks.host-concurrency` was replaced by ADR-0013), so the new record replaces
  those, and its text names the lineage.
- 2026-11-23 — ~~4.14.0, a minor with BREAKING entries, as 4.11.0 was.~~
  Superseded at implementation review: the fleet rule
  `cli.compat.interface-is-public` makes removing `--on-timeout run`, and
  re-meaning `onBusy wait` and `slot run`'s exit 75, a major. 4.11.0 broke the
  rule; it is not a precedent. Phase 4 releases **5.0.0**: check the fleet's
  npm pins on `@greenharness/greengate` (`^4`) and relais's crate pin, which
  Phase 5 bumps to `"5"`. The rule's warning release is skipped because
  accepting `run` for a release keeps the defect t03 removes. The CHANGELOG
  says both. `WaitEnd` is new, so `#[non_exhaustive]` on it breaks nothing.
- 2026-11-23 — A fleet grep finds one `--on-timeout` caller outside amont:
  greenbelay's `heavy-build-unqueued` rule, which Phase 6 migrates.
- 2026-11-23 — The install waits for t14: a 5.0 writer inside t14's 24-hour
  window would change the admissions and outcomes that t14 measures.
- 2026-11-23 — Built differently from the Behaviour text, after the
  implementation review: the crate owns the one wait loop, `wait_in_line(waiter,
  WaitBounds, on_wait) -> Result<Lease, LineEnd>`, which every caller uses,
  relais in Phase 5 included. A stall window as long as the ceiling is not
  applied. Three failed polls in a row end a wait, not one. The waiter's own
  marks run on a monotonic clock and `admitted-at` on the wall clock (the
  plan panel's carried unix finding). `Stall::window_from` takes the
  variable's value, and each binary reads `GREENHARNESS_SLOT_STALL_S` at its
  edge. `slot run` exits 74, not 75, when the queue fails while queued.
- 2026-11-23 — The deferral roll-up offers the command that waits as `run
  now:`, then `GREENGATE_ON_BUSY=now` on a second line (the plan panel's
  carried tui finding), where the Behaviour said `run now:` advises `now`.
- 2026-11-23 — The map's handoff and the t16 ticket ride this PR. They are
  programme records outside Phases 1–3.

## Verification

- Phase 1: `cargo test -p greenharness-slots`, 73 passed. t01's admission
  test fails on `origin/main` (scratch worktree: `Waiting(Load { load_tenths:
  123, cores: 6 })`) and passes here. t02's cases run through the shared loop's
  seam: a moving line at position 10 is never stalled and ends only at a
  600 s ceiling, a still line stalls at its window naming position 3, a window
  equal to the ceiling leaves the ceiling to end it, and the third failed poll
  in a row ends the wait. Clock edges: a future stamp idles 0, and an hour's
  wall jump with 30 s monotonic does not stall.
- Phase 2, piloted with the built binary on a scratch `GREENHARNESS_SLOT_DIR`
  with `greengate.hostSlots 1`:
  - A holds `slot run -- sleep 420`. B runs `slot run --max-wait 600 -- true`.
    Observed: `B rc=75 after 300s`, stderr `no progress in the host slot line
    for 300s`, and the row `"outcome":"timeout","end":"stalled"`.
  - The moving line, `slot_run::a_moving_line_outlasts_the_stall_window`:
    three short holders ahead and a 4 s window. B is admitted after more than
    4 s, and its own wait outlasts the window. Passed.
  - `slot run --now -- true` runs at once, and its row reads `now`
    (`now_skips_the_queue_and_is_journalled`). Passed.
  - `slot run --on-timeout run -- true` exits 2 with two lines under 80
    columns. `--now=1` and `--now --max-wait 5` exit 2, and `--on-timeout
    exit` warns (`on_timeout_run_is_refused_and_now_is_a_switch`). Passed.
  - Hook path: `each_caller_waits_by_its_row_of_the_table` (every row),
    `the_sibling_extension_waits_while_the_line_moves` and
    `a_deferral_names_its_cause`, all passed. `busy_defers::a_stalled_line_
    defers_under_onbusy_wait`, with a 1 s window: the check defers, never
    runs, offers `=now`, drops the `onBusy wait` hint, and journals
    `"outcome":"deferred","end":"stalled"`. Passed. `busy_defers::now_runs_a_
    heavy_check_at_once_and_journals_it`: passed.
  - Land: `land::a_gate_deferred_on_a_stalled_line_still_lets_land_push`.
    With a block heavy gate and a stalled slot, land exits 0 and the branch
    reaches the bare remote, with no `evidence-missing`. The gate never ran
    and has no stamp, and the tree's done note carries `deferred:`. Passed.
    Not tested: a changed tree owing the gate again. That follows from the
    note being keyed by tree.
  - Post-rebase suites: `greengate-runtime` 88 passed; `greengate --test it`
    (busy_defers, land, slot_run) 54 passed; `cargo clippy --workspace
    --all-targets -D warnings` clean.
- Phase 3: `aval heads --check` exits 0. `aval resolve` names ADR-0022 for
  `hooks.busy-policy`, `hooks.host-concurrency` and
  `hooks.gates-before-connection`.
- Phase 4: `greengate --version` reads 5.0.0, and crates.io lists it.
- Phase 5: a relais command in a moving line past `admission_wait_seconds` is
  granted, and the run is not blocked. Observed (relais pointer plan, PR #573):
  `host_slots` tests pass; a line moving past the 80 s budget is granted with
  `waited + overrun == 80 s` and the run continues; a still line ends at its
  window with the row `"end":"stalled"`; 730 relais lib tests and CI on three
  platforms green. Released as relais v0.83.0 (Release run 45524069924, every
  job success, brew install job success) and installed here at 2026-11-25
  02:26 CET (`relais --version` 0.83.0); the idle coordinator was stopped then.
- Phase 6: `slot run --now` triggers `heavy-build-unqueued`, and the advice
  names `--now`. Observed with the installed greenbelay 6.15.0 (PR #331,
  Release run 45570392786, crates.io and brew jobs success):
  `greenbelay check 'greengate slot run --now -- cargo test -p foo'` prints
  `heavy-build-unqueued [advise]` with "`--now` runs it at once, unqueued. Drop
  it to queue: `greengate slot run -- cargo test -p foo` …"; `greenbelay check
  'cargo test'` names `--now` "past a stalled line" and exit 75 for a stalled
  line. greengate 4.13.0 has no `--now`, so a rollback of greengate alone
  would leave that advice naming a missing flag.
- After the 5.0 install, count the journal at 24 h and 7 d against the
  baseline since 2026-11-21 18:00: hook unqueued 34, hook defer 103, `slot run`
  timeouts 50, relais deferred 21. The targets are 0 unqueued rows after a wait
  (outside `now`) and 0 runs blocked `admission_wait_exhausted` after a grant.
  Roll back if the hook deferral rate passes 2× the baseline. This count is
  t17's, carried into t08's workday measure when it holds.

## Implementation review

- After the rebase onto #515 (pack conflict only, every branch commit `=`), all five re-ran as a delta on tree a0573634: four approve and IR approve-with-changes, with nothing new. About 229k tokens. CI's macOS job then found two admission tests sized from the host's cores (a 3-core runner admitted at load 20). The test fix 0b33b1b6 pins a 12-core machine; IR delta: approve (28k).
- implementation-review: approve-with-changes, three passes (round 1, delta, fresh round 1). It fixed the flags, the `&mut` parameter, names, the discard, the exhaustive matches, the seam, the reset test and the plan text. About 497k tokens, 31 min.
- lang:rust: approve. It fixed the stall window shown as 0 s, the typed sources, `WaitPlan` and the shared loop. Deliberate: load tenths (a pre-existing line). Carried: the second `clock()` read and the scratch cleanup. About 173k tokens, 24 min.
- unix: approve. It fixed the release, now 5.0.0 under `cli.compat.interface-is-public`, exit 74 and the deprecation text. About 146k tokens, 13 min.
- backend: approve. It fixed the skip message, the pre-stage-only completion, 3 polls and the sibling test. Carried: the exit-74 path has no test. About 137k tokens, 30 min.
- architect: approve. The crate owns `wait_in_line`, and the environment is read at the edge. Carried to Phase 5: relais calls the loop with its own bounds and reads the variable itself. About 120k tokens, 30 min.

<!-- panel: repos=amont,relais,greenbelay adds=contract reviewers=architect,backend,lang:rust,po,tui,unix,codex body-sha=7220cf1a32a9 -->
