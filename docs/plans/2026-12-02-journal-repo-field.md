---
status: active
plan-id: p-01M8W3NV9FMM6F6NV0PMZ6ZE7R
branch: prog/project-modes/t13-gate-journal-repo
repos: [amont]
adrs: []
ticket: decisions:project-modes/t13-gate-journal-repo
---
# Journal repo field

## Review panel
none — approve if a `repo` on every row and a state-dir journal let t10 read per-repository push-gate time.
📍 amont · 2 phases · 1 release · next: Phase 1, the slot code. Panel: backend, lang:rust, unix, tui (sonnet).
**Changed by review:** journal path contract and XDG rules; directory creation and legacy budget read; docs merged into phase 1.
**Verdicts:** round 2: 2 approve-with-changes, 0 rework; 8 medium or low carried into implementation; words 561 → 707 (×1.26, high fixes only); remove 0, merge 1.
📄 Full reviews: [2026-12-02-journal-repo-field.reviews.md](2026-12-02-journal-repo-field.reviews.md)

## Picture

```
slot writer ---> journal_path(dir)
  + "repo"         |
                   +--> default dir: $XDG_STATE_HOME/
                   |      greenharness-slots/waits.jsonl
                   +--> override or other dir:
                          <dir>/waits.jsonl
t07 script: reads old /tmp file and new one, filters .repo
```

The picture shows each journal row gaining `repo` and the two places a row can land.

## Goal

The host-slot journal says which repository each line is for, and survives a
reboot, so the project-modes after-measure (t10) can read push-gate time per
repository. Every `waits.jsonl` line gains `"repo"`, the worktree's absolute
path. At the default slot directory the journal moves out of `/tmp` to the
XDG state directory.

## Non-goals

- Rotation of the journal (its existing `holds-until` stands).
- Moving the lock, queue or holder files: they are runtime state and stay in the slot directory.
- Touching the manifest or dispatch code (`set mode`, sibling t09).
- Copying the old `/tmp` journal into the new one: a copy races with live appenders. Readers read both files.

## Code review

- amont: backend, lang:rust, unix (tui left out: no screen or output change)

## Behaviour

- `repo` on every row: acquisition rows (`admitted`, `timeout`, `deferred`, …) and `released` rows carry the repository the lease ran for: for a push rehearsal, the worktree its snapshot was taken from (as `greengate slots --json` already shows), else the process's current directory. `promoted` and `promote_refused` rows carry the moved job's repository and the caller's current directory respectively; marker rows carry the current directory.
- The journal path is `journal_path(dir)`, a contract the t07 script and t10 read: when `GREENHARNESS_SLOT_DIR` is set, or `dir != dir()`, it is `<dir>/waits.jsonl` as now (tests and explicit overrides unchanged). At the default slot directory (`dir == dir()`, override unset) it is `$XDG_STATE_HOME/greenharness-slots/waits.jsonl` when `XDG_STATE_HOME` is an absolute path (empty or relative is ignored, per the XDG spec), else `$HOME/.local/state/greenharness-slots/waits.jsonl`. The parent directory is created (`create_dir_all`, mode 0700) on the write path of both journal writers; with neither variable usable it falls back to `<dir>/waits.jsonl`. The path logic is a pure `journal_path_in(dir, default_dir, env)`, unit-tested without `set_var`.
- The promotion budget reads the same path as the writers and the slot directory's own `waits.jsonl` too (tested), so the cutover does not reset it and a state-directory fallback is still counted.
- Each row is one `write_all` of the whole line on an `O_APPEND` handle; `repo` is JSON-escaped and a non-UTF-8 path converted lossily; a journal failure stays best-effort and never fails or delays a slot, as today.
- The pre-change journal at `/tmp/greenharness-slots-<uid>/waits.jsonl` is left in place and not rewritten; the documented jq recipes read both.

## Phases

- [x] Phase 1 — slot code and docs: `crates/greenharness-slots/src/lib.rs`, `crates/greenharness-slots/src/reorder.rs`, `crates/greenharness-slots/src/marker.rs`, `crates/greengate-runtime/src/host_slots.rs`, `docs/host-slots.md`, `changes/journal-repo-field.md`; unit tests beside them, one per row builder (admitted, released, promoted, promote_refused, marker) that fails without `repo`, plus a long-path whole-line test and a test with an absent state directory
- [ ] Phase 2 — release the next minor with `tag-release`: `Cargo.toml`, `greenharness.toml`, `CHANGELOG.md` (sibling t09 waits for it)

## Decision log

- 2026-12-02 — only the default slot directory's journal moves, because every test and the `GREENHARNESS_SLOT_DIR` override rely on the journal sitting beside the locks, and a fixed `/tmp` path is the only part that a reboot clears.
- 2026-12-02 — no copy of the old journal, because two writers could both copy while a third appends; the t07 script reads both files instead.
- 2026-12-02 — XDG state directory also on macOS (`~/.local/state`), as `greenharness-quiet` already does.

## Verification

- Phase 1: `cargo test -p greenharness-slots -p greengate-runtime` → new tests assert `"repo"` on admitted, released, promoted and marker rows, and the default-dir path resolves under `XDG_STATE_HOME`; then a real `greengate slot run -- true` with `XDG_STATE_HOME` set to a scratch dir and no `GREENHARNESS_SLOT_DIR` → the scratch journal holds an `admitted` and a `released` row with `repo` set → observed: `cargo test -p greenharness-slots` 126 passed; the real binary wrote both rows with `repo` = the worktree and the directory mode 700
- Phase 1 fallback: `HOME` and `XDG_STATE_HOME` unset, no `GREENHARNESS_SLOT_DIR` → rows land in `<dir>/waits.jsonl` → observed: a relative `XDG_STATE_HOME` was ignored and `HOME/.local/state/greenharness-slots/waits.jsonl` written; the no-home case is the unit test; a blocked state directory falls back (test)
- Phase 1 readers: the t07 script over the old `/tmp` file and the new file → one figure per repository → observed: the t07 filter kept the new rows for `/…/amont-wt-t13` and none of the legacy `/tmp` rows (no `repo` there)
- Phase 2: the release workflow publishes the tag → `gh release view` lists the version.

## Implementation review

- implementation-review: approve-with-changes; plan ticked and verified, three lint-class fixes, docs name the Linux slot directory; rehearsal-source test deliberate: no harness for `source_worktree`, same call as `holder_for`.
- backend, lang:rust, unix: approve-with-changes; fixed the state-directory fallback and private leaf; deliberate: `""` stays Holder's absent value, no stderr line from `greengate slots`, environment read per call.

## Outcome

Phase 2 (the release) is next: `tag-release`.

<!-- panel: repos=amont reviewers=backend,lang:rust,unix,tui body-sha=c07432be9a40 -->
