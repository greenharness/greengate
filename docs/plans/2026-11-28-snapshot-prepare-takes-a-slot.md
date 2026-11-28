---
status: done
branch: fix/hsa-t30
repos: [amont]
adrs: [ADR-0014, ADR-0018, ADR-0022]
plan-id: p-01M8HPRM7FESB64DQ22NH4KFHD
---
# A rehearsal's snapshot prepare takes a host slot

## Review panel
👉 **Decide:** none — approve if the prepare waits as the rehearsal's gates do (whatever `onBusy` says) and holds one slot only around the install.
📍 amont · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (opus).
**Changed by review:** the prepare ignores `onBusy` and `now` (as the child pre-push does); a place override labels the row; a ceiling error names the busy host.
**Verdicts:** 2 approve + 2 approve-with-changes after round 2; 4 carried (Phase 1 names `SlotWait::Waits` and the `wait_plan` arm, `greengate.timeout 2` in the ceiling test, the ceiling error names `greengate.timeout`, the Code review wording); words 951 → 1195 (×1.26); remove 0, merge 0.
📄 Full reviews: [reviews](2026-11-28-snapshot-prepare-takes-a-slot.reviews.md)
codex: not installed.

## Picture

```
 rehearsal worker (land pre-stage or background rehearse)
 before: checkout -> prepare (npm ci, no slot, no row)
                  -> gates (a slot each)
 after : checkout -> [slot "snapshot-prepare"] prepare [released]
                  -> tree lint -> gates (a slot each)
```

The picture shows the one change: the rehearsal worker's prepare step runs
inside one heavy host slot, released before tree lint and the gates.

## Goal

Ship t28's decision (programme `docs/programmes/host-slot-admission`, ticket
t30). The rehearsal worker (`rehearsal::worker`) runs `snapshot.prepare`
inside `host_slots::enter_check("snapshot-prepare", Weight::Heavy)`, under the
default busy policy, so the dependency install (npm ci, pnpm, yarn) and a
`greengate.snapshotPrepare` command wait in the host slot line and are
journalled in `waits.jsonl`, like every other heavy job (ADR-0014). Today that
install is the one heavy spawn of a land with no slot: on 2026-11-28 a land
rehearsal building Redis from source drove load to 450 with no row in the
journal.

## Non-goals

- No change in `PushedTree::prepare` or `snapshot_prep`: the other caller,
  `PushedTree::create` (`pushed_tree.rs:177`, used by a check's
  `where_to_run`), already runs under its check's `enter_check`. A guard
  there would be wrong as well as redundant: `CheckGuard::drop` takes the
  thread's `CURRENT`, which would wipe the enclosing check's lease mid-check.
- No lease kept across prepare and the gates (t28 option 2): the slot is
  released after prepare and the first heavy gate queues again.
- `HEAVY` does not change: it lists built-in checks, pinned by
  `every_heavy_name_is_a_builtin`; the worker passes `Weight::Heavy` itself.
- No eager acquisition. The slot is still taken at the first spawn that goes
  through `before_spawn`, so a prepare with nothing to run (a Cargo-only
  repository with no carry, no JS unit and no `snapshotPrepare`) takes no slot
  and files no row.
- No release: this ships in the greengate release after 6.1.0 (another
  session is cutting 6.1.0 now).

## Code review
- amont: backend, lang:rust (unix, tui left out: no new command, flag or message; the existing queue lines print as for any heavy check)

## Behaviour

What is queued, from the spawn paths (origin/main ca0851dc):

- `snapshot_files` and `changed_since_upstream` run `git` through a plain
  `Command`: unqueued. Carry copies files in-process: unqueued. The
  copy-on-write clone (`clonefile` on macOS, `cp --reflink` on Linux by a
  plain `Command`): unqueued.
- The reuse vouch (`npm ls`, `npm install --dry-run`, `pnpm install
  --offline`, the node reads) goes through `capture_within`, so the first
  vouch takes the slot; the clone it accepts was made before it, unqueued.
- The install (`install()` through `bounded_success`) and the
  `snapshotPrepare` command (`bounded_success`) take the slot, or run under
  the one the vouch took.

The slot is width-bound (`parallelism(1, cores, cap)`, `MAKEFLAGS` and
`CARGO_BUILD_JOBS` where unset), held from the first such spawn until prepare
returns, and released before tree lint and the child pre-push: the worker is
not `in_snapshot()` and holds no `ParkScope`, so `parking()` is false and
`CheckGuard::drop` releases rather than parks (`host_slots.rs:318`). Inside the
child pre-push nothing changes: each heavy gate queues as before.

Busy policy: the rehearsal's, not the person's. The child pre-push is forced to `GREENGATE_ON_BUSY=wait` (`rehearsal.rs:1092`), so the prepare waits too: a new `SlotWait::Waits`, set by `rehearsal_place` and mapped to `BusyPolicy::Wait` in `before_spawn`, whatever `GREENGATE_ON_BUSY` or `onBusy` say (land always waits, ADR-0018). It waits with no stall end up to `greengate.timeout`; a wait that reaches that ceiling defers, and the worker reads `guard.deferred()` before the guard drops so the error says `could not prepare the snapshot: the host stayed busy for …`, said in the changelog.

The journal row: `name` `snapshot-prepare`, and the worker's place. The
worker is the parent of the snapshot, so `in_snapshot()` and `in_prestage()`
read false there and the row would say a plain push. A place override on the
thread's `Current`, set by a new `host_slots::rehearsal_place(prestage)` right
after `enter_check`, makes the row carry `"rehearsal":true`, plus
`"prestage":true` for land's pre-stage, so the measure tickets (t22, t26)
count it with rehearsals. `enter_check`'s reset clears it.

## Phases

- [x] Phase 1. `crates/greengate-runtime/src/host_slots.rs`: an optional `place` on `Current`, set by
  `rehearsal_place(prestage: bool)`, read by `record_acquisition` before the
  environment. `crates/greengate-runtime/src/rehearsal.rs` (`worker`): a block around `snapshot.prepare` holding
  the guard, with the place set; a comment on why the guard lives here and not
  in `prepare`. Before the block the state's step reads `preparing (may queue for a host slot)`. After a wait of 1 s or more the worker prints on stderr `waited <t> for a host slot before preparing the snapshot`. The generic `  (waited …)` line goes to stdout with no check row in the worker (`live.rs:1152`). `docs/host-slots.md`: a "Snapshot prepare" paragraph saying
  what is queued and what is not, and the table row "every rehearsal" names
  the prepare too. `CHANGELOG.md` `## Unreleased` entry. Tests in
  `crates/greengate/tests/it/snapshot_deps.rs` (Verification).

## Decision log

- 2026-11-28: the place override is added (the advisor's lean): without it the
  rows read as plain pushes and the 24 h measures would miscount them.
- 2026-11-28: the ticket's "every rehearsal has a `snapshot-prepare` row" is
  narrowed to every rehearsal whose prepare spawns a tool (an install, a vouch
  or `snapshotPrepare`); lazy acquisition stays.
- 2026-11-28 (panel, 3 seats): the prepare waits whatever `onBusy` says, as
  the child pre-push does, so the ticket's "`defer` now fails a snapshot"
  changelog line becomes "`defer` does not reach it".

## Verification

Integration tests in `crates/greengate/tests/it/snapshot_deps.rs` (stub
managers, a scratch slot directory, `GREENGATE_HOST_SLOTS=1`,
`GREENHARNESS_HOST_SLOT` empty), run through `greengate slot run`:

| Check | Input | Expected |
|---|---|---|
| a free slot admits the prepare | npm repo, one heavy pre-push gate, 1 slot, `rehearse --wait` | exit 0; a `snapshot-prepare` `admitted` row with `rehearsal:true`; its `released` line (picked by the worker's `pid`, since a released row has no name) before the gate's own `admitted` row (released before the gates; a guard held across the gates would hang on the 1 slot) |
| a busy host waits by default | slot-0 held by a `perl` holder released 3 s after a ticket joins the queue | exit 0; one `snapshot-prepare` row, `admitted`, `waited_ms` ≥ 2500; no `deferred` row; stderr has `before preparing the snapshot` |
| `defer` does not reach the prepare | the same held slot, `GREENGATE_ON_BUSY=defer` and `git config greengate.onBusy defer`, `greengate.slotWait 1` | exit 0; one `snapshot-prepare` `admitted` row, `waited_ms` ≥ 2500; no `deferred` row |
| a ceiling defers with the cause named | the slot held for the whole run, `greengate.timeout` small | nonzero exit; output says `could not prepare the snapshot` and names the busy host, so it reads apart from a broken install; a `deferred` row named `snapshot-prepare` |
| the cost of the release before the gates | the free-slot run above | the `snapshot-prepare` hold (its `released` `held_ms`) and the gate's `waited_ms` after it, written in Outcome |
| nothing to prepare, no row | a repository with no JS unit and no `snapshotPrepare` | exit 0; no `snapshot-prepare` row |

Plus the existing `host_slots` unit tests and the whole `snapshot_deps` and
`busy_defers` files, and `cargo clippy` clean.

## Outcome

Verification, observed 2026-11-28 on the worktree, every heavy run through
`greengate slot run`:

| Check | Actual |
|---|---|
| a free slot admits the prepare | pass: one `admitted` `snapshot-prepare` row, `rehearsal:true`; its `released` line precedes the heavy gate's `admitted` row |
| the cost of the release before the gates | `held_ms=78` for the stub install, then the gate `waited_ms=2`: no contention measured, not proof the release is free on a busy host |
| a busy host waits by default, and under `defer` (env and git config) | pass, both: `admitted`, `waited_ms` ≥ 2500, no `deferred` row, stderr has `before preparing the snapshot`, no `deferred to CI` |
| a ceiling defers with the cause named | pass: `greengate.timeout 2`, nonzero exit, `could not prepare the snapshot: the host stayed busy`, names `greengate.timeout`, no `npm ci` spawned, one `deferred` row |
| nothing to prepare, no row | pass: no `snapshot-prepare` row, no manager spawned |
| unit tests | `host_slots` 13 passed (new `wait_plan` rows for `SlotWait::Waits` under wait, defer and now; `a_rehearsal_place_waits_and_labels_its_row`) |
| suites | `snapshot_deps` + `busy_defers`: 83 passed; `cargo clippy -p greengate-runtime -p greengate --tests -D warnings` clean |

Carried from the panel, done: Phase 1 named `SlotWait::Waits`, its
`wait_plan` arm is `queue(None, ceiling)` with a unit row; the ceiling test
uses `greengate.timeout 2`; the ceiling error names `greengate.timeout` and
the way out. The Code review line's wording (two new messages, both
specified) stays as reviewed.

## Implementation review

- implementation-review, opus: approve on the binding pass (tree 50723cac); round 1 approve-with-changes (blocking flag argument, separator, test gate) fixed; delta 1 approve-with-changes (slot I/O failure worded as a busy host) fixed; no rework anywhere.
- code-review-backend, opus: approve-with-changes, then approve on the binding pass; medium fixed (`WaitEnd::Ceiling` only means busy), low tests added (`a_failed_prepare_names_its_cause`).
- code-review-language (rust), opus: approve-with-changes on the binding pass; low deliberate: test imports in `mod tests` (`use super::*` at top), filed in the inbox for a follow-up.
- Tokens and seconds: in the review ledger, not here.

<!-- panel: repos=amont reviewers=backend,lang:rust,tui,unix body-sha=3538f409a306 -->
