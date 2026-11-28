+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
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
