+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A land rehearsal's dependency install takes a host slot

## Question

On 2026-11-28 14:51 a happier `amont land` rehearsal ran
`yarn install --frozen-lockfile` in its `greengate-push-*` scratch tree.
`redis-memory-server`'s postinstall built Redis and the redisearch Rust
module from source with `make -j 12` and nested cargo. That pushed load to
450, and the queue admitted nothing for about 20 minutes (admission refuses
at load 22 or more). The bootstrap runs outside the slot queue. Should the
rehearsal's bootstrap take a host slot as a heavy job, or be refused? And
where does that rule live (greengate's rehearse, or the repository's
declared setup)?

## Look at

- greengate's rehearse path: where it runs the bootstrap in the scratch tree
  (`crates/greengate-runtime`, search for `frozen-lockfile` or `prestage`).
- [t04](t04-heavy-work-outside-the-queue.md)'s census of heavy work outside
  the queue.
- The `waits.jsonl` rows from 14:30 to 15:15 CET on 2026-11-28, which show
  the stall.

## Answer looks like

- Where the bootstrap runs today, and whether it holds a slot (code
  reference).
- A decision: queue it (with its `jobs` weight), or not, with the reason.
  If queue, a build ticket or plan.

## Resolution

Queue it, as one heavy job named `snapshot-prepare`, owned by greengate's
rehearse path (not the repository's declared setup, so no repository can
opt out by declaration). Build: [t30](t30-build-snapshot-prepare-slot.md).

Where it runs today, with no slot (origin/main dc6a8850):

- `crates/greengate-runtime/src/rehearsal.rs:1041` (`worker`) calls
  `snapshot.prepare(&settings)` on the worker thread, outside any
  `enter_check`. `pushed_tree.rs:255-258` calls `snapshot_prep::run`, whose
  `install()` (`snapshot_prep.rs:560-581`) runs `yarn install
  --frozen-lockfile` (or npm ci, pnpm, yarn berry) through `bounded_success`.
- That spawn reaches `host_slots::before_spawn` (`host_slots.rs:653`), which
  queues only when `current.heavy && !current.settled`; on the worker thread
  it is not, so it returns `None` and journals nothing.
- The same install inside a check (`PushedTree::create` via `where_to_run`,
  e.g. `hooks/run_tests.rs:1212`) is queued, since it runs under the check's
  `enter_check` (`registry.rs:949`). The gap is the rehearsal worker path
  alone (land pre-stage and background rehearsal).
- `waits.jsonl` has no install row between 14:40 and 15:10 CET on
  2026-11-28; admissions stop from 14:39 to 14:58 while load peaked at 385.

Correction to the Question: admission does not refuse at load 22. The limit
is `cores + 4·Σjobs(holders)` (`greenharness-slots/src/lib.rs:1151` `load_limit`, `LOAD_PER_JOB = 4` at `:68`), 30
with 3 holders × 2 jobs on 6 cores. The stall was the unqueued install's
own load, not a threshold.

Its weight is one slot, width `parallelism(1, cores, cap)` (2 here):
`bound()` sets `MAKEFLAGS=-j2` and `CARGO_BUILD_JOBS` only where unset, so a
postinstall that hard-codes `make -j 12` still overrides it (advisory). The
busy policy is the default `Wait` to `greengate.timeout`, as land always
waits (ADR-0018); under `GREENGATE_ON_BUSY=defer` the snapshot fails with
"could not prepare", the existing contract, said in the changelog.

The slot is released after prepare and the first gate re-queues (option 1).
Keeping one lease across prepare and the gates, as t12 did for relais setup,
needs `parking()` (`host_slots.rs:318`) relaxed beyond `in_snapshot()`; it
waits for the journal to show the re-queue cost. ADR-0014 (one queue for
every heavy job) supports this; ADR-0009 and ADR-0022 do not change.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/host-slot-admission/t28-rehearsal-bootstrap-queued.md
