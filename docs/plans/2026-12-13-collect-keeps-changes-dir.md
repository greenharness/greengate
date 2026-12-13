---
status: done
branch: prog/follow-ups/f196-greengate-release-changes-dir
repos: [greengate]
ticket: decisions:follow-ups/f196-greengate-release-changes-dir
adrs: []
plan-id: p-01M9QEERBNMCKNZXA2S4XEH6FQ
---
# changelog collect keeps changes/

## Review panel

👉 **Decide:** none — approve if a release may leave an empty `changes/.gitkeep` rather than CI tolerating a missing input.
📍 greengate · 1 PR · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** a test that fails on main; `keep_dir` with `create_new` and its error-path test; a failed write exits 1.
**Verdicts:** round 1 4 approve-with-changes; round 2 2 approve, 2 approve-with-changes; 4 carried; words 535 → 681 (×1.27, high finding exempt); remove 0, merge 0.
📄 Full reviews: below, `## Full reviews (reference)`; codex: not run (drive session).

## Picture

none: one call in `remove_fragments` changes, nothing to draw.

## Problem

`greengate changelog collect <version>` deletes the collected fragments and
then `remove_dir`s `changes/` when it is empty. `.github/greensummit-inputs`
names `changes` as an input of every gate, and CI's attestations check
(`amont attest check-inputs`) fails when a declared path does not exist. The
6.4.0 release PR (greengate#594) needed a hand-added `changes/.gitkeep`
(713199df) to pass. That file survives today only because `collect` reads
`*.md` alone and the directory is then not empty; a repository that
adopts fragments without a `.gitkeep` still loses the directory at its
first release.

Decision: `collect` leaves the directory, not the inputs list. The inputs
grammar has no "optional path", and every repository declaring `changes`
would need the same tolerance; a directory that always exists costs one
empty file. When `collect` leaves `changes/` with no entry, it writes an
empty `changes/.gitkeep`, which `git add -A -- CHANGELOG.md changes` (the
`next:` line it already prints) stages.

The same release's note also says "Upgrade with no action" although a
reader of the old `/tmp` journal must now read the new path too, and it does
not say what an empty or relative `XDG_STATE_HOME` does (ignored, as the XDG
spec says; `journal_path_in` in `greenharness-slots`).

## Phases

### Phase 1: one PR

- `crates/greengate-runtime/src/changelog.rs`: `remove_fragments` drops
  the `remove_dir`. After the deletes, when `changes/` has no entry left (a
  fragment whose delete failed is an entry, and so is a `README.md`), a new
  helper `keep_dir(dir) -> io::Result<bool>` writes an empty `.gitkeep`
  with `OpenOptions::create_new` on the existing directory (no
  `create_dir_all`; `AlreadyExists` counts as kept). A real collect then
  prints `kept changes/ (wrote changes/.gitkeep)` on stdout; a dry run
  writes nothing and prints `dry run: would write changes/.gitkeep` when it
  would. A failed write exits 1 after the fold, since the release PR would
  fail CI's input check, with a cause line (`CHANGELOG.md is updated, but changes/.gitkeep could not be checked or written: <error>`) and `next: touch changes/.gitkeep && git add -A -- CHANGELOG.md changes (the notes are already folded: do not rerun collect)`; a dry run's read failure prints `dry run: cannot read changes/: <error>`.
  Doc comment and the `collect` line of `help()` say the directory stays.
- `crates/greengate/tests/it/changelog.rs`: the sibling-merge test asserts
  an empty `changes/.gitkeep` and the `kept` line instead of
  `!changes.exists()` (fails on main); new tests: a `changes/` holding
  `README.md` gets no `.gitkeep`; one holding `.gitkeep` and a fragment
  keeps it (regression guard, passes on main too); `--dry-run` leaves
  `changes/` unchanged and prints the `would write` line. A unit test on
  `keep_dir` covers the error path (the directory path is a regular file);
  a read-only `changes/` is no fixture, since the deletes need it writable.
- `CHANGELOG.md` `## v6.4.0`: replace "Upgrade with no action." with the
  action, naming both paths in full (a reader of
  `/tmp/greenharness-slots-<uid>/waits.jsonl` also reads
  `~/.local/state/greenharness-slots/waits.jsonl`) and the
  `XDG_STATE_HOME` rule (empty or relative is ignored, then
  `~/.local/state`), keeping the section's one-line paragraph style.
  After the merge, the GitHub release v6.4.0 body gets the same paragraph:
  fetch it with `gh release view v6.4.0 --json body -q .body`, patch that
  one sentence, `gh release edit v6.4.0 --notes-file`, read it back and
  diff it against the saved body.
- A fragment `changes/collect-keeps-changes-dir.md`.

## Verification

(a) `cargo test -p greengate --test it changelog` and the `keep_dir` unit
test pass; the sibling-merge test fails on main's code. (b) A dry-run
collect on this repository (`greengate changelog collect 9.9.9 --dry-run`
with the branch binary) lists the fragments and writes nothing. (c) A real
collect in a scratch clone of this branch with `.gitkeep` removed, then
`git add -A -- CHANGELOG.md changes`: `git ls-files changes` prints
`changes/.gitkeep`. (d) The repository gates at commit, and
`greengate changelog check` passes with the edited v6.4.0 section.

Observed (2026-12-13, this tree):
- (a) `cargo test -p greengate --test it changelog`: 16 passed; `cargo test -p greengate-runtime --lib changelog`: 15 passed (`keep_dir_writes_once_and_reports_a_failed_write` included). With main's `changelog.rs` put back, 2 fail: the sibling-merge test (`changes/.gitkeep` NotFound, line 62) and `dry_run_writes_nothing` (no `would write` line).
- (b) The branch binary's `changelog collect 9.9.9 --dry-run` printed two `dry run: collected` lines and `dry run: nothing written`, exit 0, no `would write` line (this repository already holds `.gitkeep`); `git status` showed no change.
- (c) A scratch worktree of this branch with `.gitkeep` removed: `collect 9.9.9` printed `kept changes/ (wrote changes/.gitkeep)`, exit 0; after `git add -A -- CHANGELOG.md changes`, `git ls-files changes` printed `changes/.gitkeep` and the file is 0 bytes.
- (d) `greengate changelog check` exit 0; the commit gates passed (26 checks), `pre-commit-clippy` deferred to CI both times (host busy), `cargo fmt --check` clean.

The v6.4.0 GitHub release body is edited after the merge (Phase 1); its before/after diff is reported in the ticket's Resolution, not here.

## Non-goals

- No change to `.github/greensummit-inputs` or to `amont attest
  check-inputs`.
- No change to `changelog new` or `check`.
- No re-release of 6.4.0; only its note text.

## Code review

- greengate: backend, lang:rust, unix, tui

## Implementation review

- implementation-review (opus): approve-with-changes (61k, 38 s): dry-run swallowed entry errors (fixed, `nothing_else_in`), dry-run message (fixed), plan rows (this commit). Delta: approve-with-changes (27k, 44 s), plan-only, this commit.
- backend (sonnet): approve-with-changes (43k, 18 s). Delta approve (16k, 19 s). Deliberate: exit-1 branch has no CLI test (no fixture lets the deletes pass and the write fail); a crash mid-collect is out of scope.
- lang:rust (sonnet): approve-with-changes (34k, 19 s). Delta approve (16k, 16 s). Deliberate: no `tempfile` dev-dependency, the pid path stays.
- unix (sonnet): approve-with-changes (35k, 16 s), both messages fixed. Delta approve (15k, 15 s).
- tui (sonnet): approve-with-changes (32k, 22 s): `next:` with git add, help under 80 columns. Delta approve-with-changes (16k, 16 s); deliberate: the error lines run past 80 with the error text, like the leftovers lines beside them.

## Full reviews (reference)

Round 1 (sonnet): backend approve-with-changes (18k, 16 s): release-body check, "no entry left" with a failed delete, no `create_dir_all`, failed-write branch untested, `changelog check` named; lang:rust approve-with-changes (19k, 18 s): high, the keep test passes on main; helper with unit-tested error path; dry-run test; `create_new`; release-body diff; tui approve-with-changes (15k, 15 s): failure line with next command, a stdout line on write, dry-run line, full journal paths (80-column wrap rejected: the file keeps one line per paragraph); unix approve-with-changes (15k, 14 s): exit 1 on a failed write (taken over tui's exit-unchanged: the release PR would fail CI's input check), `create_new`, dry-run test, fetch-patch-edit the release body.

Round 2 (resumed): backend approve (24k, 14 s): low, say a rerun finds no fragment; lang:rust approve-with-changes (23k, 14 s): medium, exit-1 mapping untested; low, define `keep_dir`'s bool; tui approve-with-changes (18k, 11 s): low, "do not rerun collect" in the message; low, no `kept` line when the file existed; unix approve (18k, 13 s): `next:` stays the last line.

Carried into implementation: the failure message says the notes are folded and not to rerun collect; `keep_dir` returns true only when it created the file and the `kept` line prints only then (a test asserts no line with an existing `.gitkeep`); the exit-1 mapping is covered by the `keep_dir` error unit test only (a CLI-level fixture would need the deletes to succeed and the write to fail).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=0861063017e1 -->
