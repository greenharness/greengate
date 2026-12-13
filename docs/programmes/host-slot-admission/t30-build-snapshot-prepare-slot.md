+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Build: a rehearsal's snapshot prepare takes a host slot

## Question

Ship [t28](t28-rehearsal-bootstrap-queued.md)'s decision: the rehearsal
worker's dependency install holds one heavy host slot, journalled as
`snapshot-prepare`.

## Look at

- `crates/greengate-runtime/src/rehearsal.rs:1041` (`worker`,
  `snapshot.prepare`), `pushed_tree.rs:255-258`, `snapshot_prep.rs:560-581`.
- `crates/greengate-runtime/src/host_slots.rs`: `enter_check`, `before_spawn`
  (`:653`), `weight_of` and `HEAVY`, `every_heavy_name_is_a_builtin` (`:1201`).
- ADR-0014, ADR-0018 (land always waits).

## Answer looks like

- `worker` holds `host_slots::enter_check("snapshot-prepare", Weight::Heavy)`
  around `snapshot.prepare`, under the default `Wait` policy; carry and clone
  stay unqueued (said in `docs/host-slots.md`).
- Tests: a worker-scope `enter_check` with a free slot files an `admitted`
  row named `snapshot-prepare`; a busy host waits, not defers, by default.
- A CHANGELOG line, including that `GREENGATE_ON_BUSY=defer` now fails a
  snapshot whose prepare finds the host busy.
- Merged through a PR; shipped with the next greengate release. After the
  install, every rehearsal has a `snapshot-prepare` row in `waits.jsonl`.

## Resolution

Built (plan `docs/plans/2026-11-28-snapshot-prepare-takes-a-slot.md`).
`rehearsal::worker` holds `host_slots::enter_check("snapshot-prepare",
Weight::Heavy)` in a block around `snapshot.prepare` alone, so the slot is
back before tree lint and the first gate, which queue for their own. The
guard lives in the worker, not in `PushedTree::prepare`: that function's other
caller runs under a check's own guard, and `CheckGuard::drop` would clear it.

Two corrections to the Answer, from the review panel (4 seats):

- **`defer` does not fail the snapshot; it does not reach it.** The worker
  already forces `GREENGATE_ON_BUSY=wait` on its child pre-push
  (`rehearsal.rs:1092`): a rehearsal's gates never defer. The prepare now
  waits the same way, through a new `SlotWait::Waits` set by
  `host_slots::rehearsal_place`, whatever `onBusy` or `GREENGATE_ON_BUSY`
  (`defer` or `now`) say (land always waits, ADR-0018). Only
  `greengate.timeout` ends the wait; then the rehearsal fails with
  `could not prepare the snapshot: the host stayed busy: …; raise
  greengate.timeout or rehearse again when the host is quieter`, journalled
  `deferred`.
- **Not every rehearsal has a row.** The slot is taken at the first tool the
  prepare spawns (the reuse vouch, the install, or `snapshotPrepare`). A
  prepare with nothing to run (a Cargo-only repository such as amont itself)
  takes no slot and files no row. Carry, the `git` listing and the
  copy-on-write clone stay unqueued.

The row carries `"rehearsal":true` (and `"prestage":true` for land's
pre-stage) through a place override on the thread's `Current`: the worker is
the snapshot's parent, so the environment would have labelled it a plain
push and the 24 h counts (t22, t26) would have miscounted it.
`rehearse --status` shows `preparing (may queue for a host slot)`, and a wait
of a second or more prints `waited <t> for a host slot before preparing the
snapshot` on stderr.

Tests (`crates/greengate/tests/it/snapshot_deps.rs`, a one-slot scratch
directory): a free slot admits the prepare, its `released` line comes before
the heavy gate's `admitted` row; a held slot makes it wait (`waited_ms` ≥
2500, no `deferred` row) both by default and under `onBusy defer` in the
environment and git config; `greengate.timeout 2` with the slot held fails
with the busy-host message and a `deferred` row; a repository with nothing to
install files no row. A `wait_plan` row and a `rehearsal_place` unit test in
`host_slots.rs`.

Ships in the greengate release after 6.1.0 (6.1.0 was being cut beside this
work). After that install, every rehearsal whose prepare installs something
has a `snapshot-prepare` row in `waits.jsonl`. Not done: keeping one lease
across prepare and the gates (t28 option 2), which waits for the journal to
show what the re-queue costs.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/host-slot-admission/t30-build-snapshot-prepare-slot.md
