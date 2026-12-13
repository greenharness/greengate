+++
type = "task"
mode = "afk"
status = "closed"
due = "2026-12-01"
blocked_by = ["t10-held-marker-is-trusted"]
repos = ["greengate", "relais"]
+++
# Build: the held marker names a live lease

## Question

Build what t10 decided, as one plan in amont with a relais slice:
- one reader in `greenharness-slots` (`held:<lease>`, a live record with that
  lease, the slot's flock taken), replacing greengate's any-non-empty test and
  relais's `== "held"`;
- writers that emit `held:<lease>`;
- a refused marker that queues with one stderr line and the journal outcome
  `marker_refused`;
- the three-step rollout (accept both forms, write the new one, refuse the
  bare one), each step released and installed before the next;
- fixtures moved to a scratch slot directory or slots off.

## Look at

- [t10's Resolution](t10-held-marker-is-trusted.md): the format, the
  readers and writers with their files, the rollout order and the fixture
  list.
- `crates/greenharness-slots/src/lib.rs`: `Lease` (`id`), `status_in_on`,
  `read_holders`.
- relais `crates/relais/src/verify/heavy.rs` (`ancestor_holds_slots`, the two
  `HOST_SLOT_ENV` inserts) and `verify/mod.rs` (`env_remove`).

## Answer looks like

Merged PRs in amont and relais, and a release of each tool, installed on this
machine. Then a check on the installed binaries:
- `GREENHARNESS_HOST_SLOT=1 amont slot run -- true` prints the refusal line
  and journals `marker_refused`;
- a command nested under a real `amont slot run` does not queue again;
- one day of `waits.jsonl` shows no `marker_refused` from a legitimate child
  (an outcome whose pid descends from a holder).

## Resolution

gist: held-marker refusals count 0 in the readable window; closed.

Counted 2026-12-11. `waits.jsonl` now starts 2026-12-03 08:06 CET (rotated), so
the day after the 12-01 06:31 install (12-01 to 12-03 08:06) cannot be read.
From 12-03 08:06 to 12-11 09:52 CET: 0 `marker_refused` rows and 0
`marker_bare` rows in 6415 rows (2900 admitted). Gap accepted: the first two
days are unreadable; nothing since shows a legitimate child refused.

Earlier notes:


In progress. All three phases are built, merged, released and installed.
What is left is the one-day count of legitimate-child refusals (`dead_pid`
and `slot_free` rows, this plan's probes excepted), read after 2026-12-01
06:31 CET and written here, after which t15 closes. Phase 3 (bare
`held` refused) ran once the phase-3 gate opened: 24 h after the later of the relais v0.96.0 and greengate 6.0.0 (which superseded 5.6.0) installs, and 20 accepted `held:<lease>` markers. The floor is the greengate 6.0.0 install plus 24 h: 6.0.0 was in place by 18:40 CET on 2026-11-28 (the drive's first `greengate --version` that day), so 2026-11-29 18:40 CET. Plan:
`docs/plans/2026-11-26-held-marker-names-live-lease.md` (relais pointer plan
of the same name).

- **Phase 1, readers accept both forms.** One reader in `greenharness-slots`
  (`held_marker`, `MarkerLog`) accepts `held:<lease>` naming a live record
  whose slot is held, and the bare `held`; anything else queues with one
  stderr line and a `marker_refused` row carrying its `reason`. greengate
  #536, released in greengate 5.4.0 (#537) and installed; relais #642,
  released in relais v0.94.0 (#647) and installed.
- **Phase 2, writers emit `held:<lease>`.** greengate #542 (holders write
  `held:<lease>`, a bare read journals one `marker_bare` row) and #544 (the
  writer version is `5.6`), ship in greengate 5.6.0, which t23 is releasing beside its promote off switch; on 2026-11-28 it was not out yet (latest release 5.5.0, installed greengate 5.4.0). relais
  #649 (relais exports its own or the kept slot's lease, and passes an
  accepted inherited marker through), released in relais v0.96.0
  (#651; Release run 46131285780, every job success, brew install job included), installed with brew at 2026-11-28 10:54 CET (`at_ms` about 1795859670000) with the idle coordinator stopped first; `relais --version` reads 0.96.0. relais v0.95.0 (#650, a greentopo
  rename) sat between the two relais releases and carries none of t15.
- **Phase 3 gate.** It opens no earlier than 24 h and 20 accepted
  `held:<lease>` markers after the later of the relais v0.96.0 and greengate 6.0.0 installs (6.0.0 was in place by 18:40 CET on 2026-11-28; its install time was not recorded), so
  not before 2026-11-29 18:40 CET; then zero `marker_bare` rows and zero `marker_refused` rows with
  reason `dead_pid` or `slot_free` (this plan's own probes excepted), and no
  holder older than that install in `greengate slots --json`. The
  plan anchored the gate on the relais install alone, but only greengate 6.0
  writes `held:<lease>` from greengate holders and journals `marker_bare`
  (relais stays on crate 5.5), so before 6.0.0 was installed the zero
  `marker_bare` condition counted nothing. 6.0.0 (which superseded 5.6.0) was
  installed after 2026-11-28 10:54 CET, so the floor has moved to that install
  plus 24 h (18:40, above).
- **Phase 3, bare `held` refused.** The gate was read 2026-11-30 00:24 CET.
  `waits.jsonl` since 2026-11-28 18:40 CET held 475 `admitted` rows, 0
  `marker_bare` and 0 `marker_refused`, and one fresh holder (relais). The
  "20 accepted markers" count cannot be read, because acceptance writes no
  row. A live probe stood in: `held:27402-0` was exported and its nested
  `slot run` added no second `admitted` row (accepted gap, plan Decision
  log). greengate #580: the reader refuses bare (`Refusal::Bare`), and the
  hint names `greengate 6.0 or relais 0.96` (5.6.0 never shipped). Released
  in greengate 6.2.0 (#581; Release run 46340381513, every job success,
  crates.io included). Installed with brew 2026-11-30 03:25 CET (`at_ms`
  1796005552145). Installed checks: `GREENHARNESS_HOST_SLOT=1` was refused
  `malformed` and queued (pid 43850), `=held` was refused `bare` with the
  new hint and queued (pid 43891), and the nested `slot run` added one
  `admitted` row. relais #670 links crate 6.2 (its marker tests now expect
  the refusal). It shipped in relais v0.98.0 (#672; Release run
  46358621164, every job success, brew install job included), installed
  with brew 2026-11-30 06:31 CET (`at_ms` 1796016681674) after the idle
  coordinator was stopped. `relais --version` reads 0.98.0. The relais
  plugin reinstall is the person's. Probe pids for the day count: 43850 and
  43891.
- **Accepted gap.** The plan's round-1 panel rows are missing from the
  plan-review ledger: `plan-review record` found no transcript, so round 1's
  findings were applied by hand. The final-body approve (round 2) is
  recorded.
- **Follow-ups filed:** follow-ups f15
  (`slot_run::a_session_moves_its_own_waiting_job_to_the_head`, on #536),
  f16 (`rehearsal::stop_cancels_the_worker_and_removes_its_snapshot`, in the
  phase-2 commit gate), and f14
  (`cluster_gates::concurrent_gates_each_get_their_own_job`) seen again on
  #542.
- **Phase 3 follow-ups:** f26 (bump the vendored greengate `^4.11` in
  duro-app, duro-design-system and greenrack) and f27 (the crate's hint says
  `see: relais slots`, a command relais lacks).
