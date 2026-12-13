---
status: active
branch: prog/follow-ups/f195-greengate-journal-paths-rotation
repos: [greengate]
ticket: decisions:follow-ups/f195-greengate-journal-paths-rotation
adrs: []
plan-id: p-01M9QEFTEV5VFK9ZDDVVJN1JBS
---
# The slot journal names a checkout one way and rotates

## Review panel

👉 **Decide:** none — approve if a size-rotated, canonical-path journal may cost the t07 script a follow-up fix.
📍 greengate · 2 phases · 1 release · next: Phase 1. Panel: backend, lang:rust, tui, unix, po, architect (sonnet).
**Changed by review:** `adds=contract`; collision-free rotated names (`<at_ms>-<pid>`, link then unlink); budget reads every rotated file in window.
**Verdicts:** round 1 4 approve-with-changes; round 2 2 approve, 4 approve-with-changes; 14 carried; words 899 → 1214 (×1.35, high/blocking and wrong-statement fixes); remove 0, merge 0.
📄 Full reviews: below, `## Implementation review

- implementation-review (opus): approve-with-changes, then approve on the delta. Fixed: a budget test over two real rotations, named tests and counts in Verification, legacy file read only.
- backend (sonnet): approve-with-changes. Fixed: live and legacy journals read before rotated ones. Deliberate: the rehearsal test pins source-not-snapshot wiring (the ticket's ask), canonicalisation is pinned by unit tests; silent failed rotation (plan decision); double canonicalisation (idempotent).
- lang:rust (sonnet): approve-with-changes. Deliberate: a non-UTF-8 path stays lossy (t13's rule; APFS paths are UTF-8); the test-only wrapper, `Option` rotation result and double canonicalisation are kept as best-effort design.
- unix (sonnet): approve. Fixed earlier: same three directories, `LC_ALL=C sort`, `echo` after each file. Carried: `slots --json` holder assertion, link-then-unlink-fails test.

## Full reviews (reference)`; codex: not run (drive session).

## Picture

```
row builder --repo--> canonical_repo(raw) --> ,"repo":"/real/path"
                       (realpath, else raw)

append_journal(dir, line)
  open journal (append) --len >= 8 MiB?--no--> write line
                              |yes
                              v
           flock waits.lock (no wait; busy: skip)
           re-check: same inode, still >= 8 MiB
           rename waits.jsonl -> waits.<at_ms>-<pid>.jsonl
           keep the newest 4 rotated, remove older
           reopen waits.jsonl, write line

readers: waits.*.jsonl then waits.jsonl (plain JSONL, same rows)
```

The picture shows the one place `repo` is resolved, and the rotation step a writer takes before it appends.

## Goal

greengate 6.4.0 (project-modes t13) writes `repo` on every slot-journal row
and keeps the journal at `$XDG_STATE_HOME/greenharness-slots/waits.jsonl`.
Three gaps stay open (ticket f195):

- `repo` is the raw path, so one checkout is two repositories in the
  journal: `/var/…` against `/private/var/…`, and the `amont` symlink
  against `greengate`.
- The journal never rotates (about 170 KB a day, 840 KB in five days).
- The rehearsal wiring (`repo` = the snapshot's source worktree) has no
  test; t13's review accepted the gap.

## Non-goals

- `""` stays the in-memory "unknown" of `Holder::repo`, and a row with no
  known repository still omits `repo` (t13's review kept it; a reader
  already treats a missing `repo` as unknown).
- `repo` stays the directory the process ran in (or the rehearsal source),
  not the `git rev-parse --show-toplevel` root: t13 decided that and a hook
  runs at the root anyway.
- No rewrite of old rows: rows written before this release keep the raw
  path they were written with.
- No compression of rotated files: the t07 script and the documented `jq`
  recipes read plain JSONL.

## Code review

- greengate: backend, lang:rust, unix (tui left out: no screen change; the one output change, canonical holder `repo` in `slots --json`, is named in Behaviour)

## Behaviour

- **Canonical `repo`.** One function, `canonical_repo(raw: &str) -> String`
  in `greenharness-slots`: `fs::canonicalize` of the path on unix only (raw elsewhere: no `\\?\` paths), lossily
  converted; the raw string when it cannot be resolved (deleted worktree,
  no permission); `""` stays `""`. `repo_field` calls it, so every journal
  row (acquisition, `released`, `promoted`, `promote_refused`, marker) is
  canonical through one choke point. `Holder::here` and greengate's
  `holder_for` call it too, so `greengate slots --json` shows the same path
  as the journal. This is a visible change: the holder `repo` in `slots --json`
  is canonical from this release, and `changes/journal-canonical-repo-rotation.md` says so.
- **Rotation rule (size).** On each append the writer reads the opened
  journal's length. At 8 MiB or more (about 7 weeks at the measured rate)
  it takes a non-blocking lock with the crate's `platform::try_lock` (MSRV 1.74: no `File::try_lock`) on `waits.lock` beside the journal (busy:
  another writer is rotating; skip and append), checks the path still names
  the same file and is still over the limit (a different inode: reopen `waits.jsonl` and append there), renames it to
  `waits.<at_ms>-<pid>.jsonl` in the same directory (never over an existing
  name: `link` then `unlink`, one retry), removes rotated files beyond
  the newest 4 (ordered by the numeric `at_ms` in the name, not mtime) (about 7 months kept), reopens `waits.jsonl` and appends.
  A writer still holding the old descriptor appends to the rotated file:
  its line is kept, in a file readers read. Every step is best-effort, as
  the journal is: a rotation failure costs nothing but the rotation.
  `append_strict` (the `promoted` row the budget counts) rotates the same
  way and still reports an append failure. Where `platform::try_lock` is
  unavailable, or `link` fails, no rotation runs.
- **Promotion budget.** `moves_in_window` reads the current journal, every rotated file of the journal's directory that is not older than the window (sorted by the numeric `at_ms`), and the legacy slot-directory file (read only, never rotated). The live and legacy files are read before the rotated ones, so a rotation mid-read double-counts rather than drops a row. A test rotates twice inside 24 h.
- **Readers.** `docs/host-slots.md` recipes read the rotated files, oldest
  first, then the live one, with a pipeline that has no shell glob, so
  zsh's `nomatch` never fires when nothing is rotated yet:
  `find "$d" -maxdepth 1 -name 'waits*.jsonl' | sort | while IFS= read -r f; do cat -- "$f"; done`
  (`waits.<digits>` sorts before `waits.jsonl`).
  It states the 8 MiB / keep-4 rule and where `waits.lock` is, so a
  journal that stays large can be diagnosed. It says `repo` is canonical from this
  release, so a reader resolves its own path with `realpath` (the t07 /
  t10 `RP=/…/amont` becomes `/…/greengate`), and rows before it may hold
  either form; a path that cannot be resolved is kept as written, so a
  reader compares after `realpath` on both sides.
- The `holds-until: t08 …` comment on `append_journal` goes: rotation is
  its own ticket now, this one. Its invariant (keep the last 24 h of
  `promoted` rows) moves into the rotation's doc comment.

## Phases

- [x] Phase 1 — code, tests and docs: `crates/greenharness-slots/src/lib.rs`,
  `crates/greenharness-slots/src/reorder.rs`,
  `crates/greengate-runtime/src/host_slots.rs`, `docs/host-slots.md`,
  `changes/journal-canonical-repo-rotation.md`, a test in
  `crates/greengate/tests/it/` (rehearsal). Tests: `canonical_repo` resolves
  a symlinked directory to its target and keeps an unresolvable path; a
  journal row written from a symlinked cwd carries the target (asserted against `fs::canonicalize(target)`, as `/var` is `/private/var` on macOS); rotation at
  a small test limit (an `append_journal_with(dir, line, Rotation { limit,
  keep })` seam; the public path passes 8 MiB and 4, no environment knob)
  renames to `waits.<ms>-<pid>.jsonl`, keeps the newest 4,
  starts a fresh file, and leaves rows parseable; a busy lock skips
  rotation and still appends; the budget counts `promoted` rows in every
  rotated file of the window (two rotations in 24 h); a push rehearsal from a worktree reached through a
  symlink writes rows whose `repo` is the source worktree's canonical path,
  not the snapshot's.
- [ ] Phase 2 — release the next minor with `tag-release`: `Cargo.toml`,
  `Cargo.lock`, `greenharness.toml`, `CHANGELOG.md`.

## Decision log

- 2026-12-13 — canonicalise at the row builder (`repo_field`), not in each
  caller, so a new row kind cannot skip it.
- 2026-12-13 — size, not age: the write path already holds the file, so its
  length is one `fstat`; an age rule needs a clock reading and a header.
- 2026-12-13 — `waits.<at_ms>-<pid>.jsonl` rather than `.1`…`.N` shifting: one
  rename per rotation, no chain of renames racing other writers.
- 2026-12-13 — the t07 script is project-modes' file and stays untouched
  here, so it reads only `waits.jsonl` and misses rotated rows until it is
  updated; it also compares the old `amont` path, so its per-repository
  counts drop the new rows from this release. Filing its follow-up ticket
  is a Phase 2 exit check, and the Resolution and the changelog say the t07
  counts need it, naming the glob and the canonical path.

## Verification

- Phase 1: `cargo test -p greenharness-slots -p greengate-runtime` and
  `cargo test -p greengate --test it rehearsal` → the new tests pass. → observed: relais run run-6628151b6aa00-43ba accepted (attempt 1, sonnet) with the default profile green; after the review fixes `cargo test -p greenharness-slots` 158 passed, among them `canonical_repo_resolves_a_symlinked_directory_and_keeps_the_rest`, `a_journal_row_from_a_symlinked_directory_carries_the_canonical_target`, `a_journal_over_the_limit_rotates_and_keeps_every_row`, `pruning_keeps_the_newest_four_that_are_old_and_every_one_inside_the_window`, `the_window_reads_the_rotations_inside_it_and_the_one_before` and `the_budget_counts_promoted_rows_across_two_rotations` (3 promoted rows over 2 rotated files and the live one; 1 without the rotated read).
- Phase 1 by hand: `greengate slot run -- true` from a symlink to the
  checkout (`ln -s "$PWD" "$TMP/link"; cd "$TMP/link"`) with `XDG_STATE_HOME` set to a
  scratch dir → the row's `repo` equals `$(realpath .)`. → observed: `admitted` and `released` rows carry the real path. Not discriminating: `getcwd` already resolves symlinks; the rehearsal source path (an environment value) is what changed, and the new rehearsal test covers it.
- Phase 1 rotation: a journal pre-seeded past 8 MiB, then `greengate slot
  run -- true` → one `waits.<ms>-<pid>.jsonl` plus a fresh `waits.jsonl`;
  the row count over all files is the old count plus the run's rows. The
  busy-lock test holds `waits.lock` through a second open file description.
  → not run against the real binary at 8 MiB; the same path at a 100-byte
  limit is `a_journal_over_the_limit_rotates_and_keeps_every_row` (12 rows
  written, 12 read back over every file).
- Not done (carried): the rehearsal test asserts the journal rows' canonical
  source path, not the holder `repo` in `slots --json` while the slot is held.
- Phase 2: `gh release view v<next>` lists the version and the release
  workflow's conclusion is `success`.


## Full reviews (reference)

- backend (sonnet): r1 approve-with-changes (19k, 20 s): contract area (applied), budget repo compare (rejected: test code), budget window (applied), rotation stderr (rejected: noise in every gate), verification (applied), reader command (applied). r2 approve-with-changes (25k, 16 s). Final delta approve (28k, 11 s); carried: prune only beyond 4 AND older than the window plus a margin; link crash may leave a duplicate name (accept or clean by inode); the legacy file is read only, never rotated; Phase 2 names the t07 follow-up exit check.
- lang:rust (sonnet): r1 approve-with-changes (30k, 32 s): `platform::try_lock` (MSRV 1.74), `Rotation{limit,keep}` seam, inode re-check, budget window, unix-only canonicalize, canonical test paths, reader order, 24 h invariant comment; all applied. r2 approve (35k, 12 s). Final delta approve-with-changes (38k, 11 s): `find` does not follow a symlinked `$d` (carried: the doc passes `-H`). Carried: one shared `rotated_files(dir)` parser ignoring stray names; link fallback; an inode-mismatch test.
- tui (sonnet): r1 approve-with-changes (15k, 14 s): `slots --json` change named, reader command, unresolvable path, rotation rule in docs, portable hand check; all applied. r2 approve-with-changes (21k, 15 s): zsh `nomatch` in the loop (fixed: find|sort|while), flock wording (fixed).
- unix (sonnet): r1 approve-with-changes (16k, 19 s): t07 blind to rotated rows (applied), loop, name collisions, numeric order, seam; all applied. r2 approve-with-changes (21k, 10 s): loop exit status (moot after fix), link/try_lock wording (fixed).
- po (sonnet, round 2 only): approve-with-changes (16k, 12 s): t07 compares the old `amont` path (high, applied); carried: an observable acceptance check (`jq -r .repo` equals `slots --json`), a one-week post-release size check with rollback trigger (live journal over 16 MiB or a budget miscount), cite the 170 KB/day source.
- architect (sonnet, round 2 only): approve-with-changes (20k, 14 s); carried: burst of more than 4 rotations in 24 h (prune by age too, test 5 rotations), canonicalise in `holder_for` after the source override and assert it in the rehearsal test, note the canonical holder in host-slots.md, `canonical_repo` is `pub` and named in the changelog.

<!-- panel: repos=greengate adds=contract -->
