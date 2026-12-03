---
status: active
branch: prog/project-modes/t22-ask-back-land-messages
repos: [greengate]
adrs: [ADR-0094, ADR-0018]
ticket: decisions:project-modes/t22-ask-back-land-messages
plan-id: p-01M8Z07A62Z6ZACB1VE8XXESQ7
---
# Land says what to answer

## Review panel

👉 **Decide:** none — approve if a fresh request for the pushed tree, behind a blocking selector, is the ask-back land exits 5 on.
📍 greengate · 1 phase · 1 release · next: Phase 1. Panel: backend, lang:rust, tui, unix, architect, po (sonnet), codex.
**Changed by review:** last line built from `again`, stderr only; bad answers write a request; consumer follow-up before the tag; a `warn` selector stays exit 1.
**Verdicts:** round 2: backend approve-with-changes (final body), lang:rust approve, 4 approve-with-changes; 11 carried; words 1018 → 1311 (×1.29, two high fixes exempt); remove 0, merge 0.
📄 Full reviews: [2026-12-03-land-says-what-to-answer.reviews.md](2026-12-03-land-says-what-to-answer.reviews.md)

## Picture

none: one new exit code on an existing path, a comment, a dedup and tests; there is no structure to draw.

## Goal

t16 proved the Maintenance ask-back through `greengate land` and left four
rough edges in what a pusher reads. This plan makes land exit with its own
code on an ask-back, with a last line that names the answer file and the
command to re-run. It also corrects the busy-host comment in
`greengate.conf`, adds a test for `GREENGATE_SELECTION=full greengate rehearse`,
and removes repeated paths from a push request's `## Changed` list. A
release (6.9.0) carries it.

## Non-goals

- The selector, the answer format, the union rule and the request's text:
  unchanged (t04, t12, t16).
- `greengate rehearse`'s own exit code stays 1 on an ask-back. The request
  it prints already says what to do; only land gains a code.
- Threading the gate's exit 3 through rehearse and the pre-push hook. Land
  reads the fresh request file instead (Behaviour 1).
- Splitting `greengate::it` so selection can map `tests/it` (t18).
- The skills and parsers outside greengate that map land's exit codes
  (`worktree-task` F6, `relais-verified-push`, greenbelay's `land-retry`,
  which reads an unknown receipt word as `retry-check skipped`, never a
  pass): one follow-up ticket, filed to the decisions inbox before the 6.9.0
  tag is pushed and named in this ticket's Resolution.

## Code review

- greengate: backend, lang:rust, unix, tui, architect (land's exit codes are a contract other repositories read)

## Behaviour

1. **Land exits 5, `answer-needed`, on an ask-back.** Land's pre-stage runs
   `greengate rehearse --wait`, which exits 1 for any failed gate. Before it
   starts the child, land records the identity of
   `.greengate/test-selection-request.md` in the worktree root (inode and
   mtime, or absent). After an exit 1 it reads the file again. The
   pre-stage is an ask-back when the file changed and holds the line
   `tree <tip^{tree}>`, and the push owes a `pre-push-test-selected` that
   blocks (declared `block`, no `greengate.severity` override to `warn`): a
   `warn` selector's request is advice, so another gate's failure stays 1.
   Every request is written through a temporary file
   and a rename while the old file still exists, so each write has a new
   inode, and two identical requests in a row still count. The identity is
   inode and mtime on unix (`MetadataExt`), mtime and length elsewhere, read
   before the `last_rehearsal()` probe, in a pure function with unit tests
   (absent → present, same identity, other tree line). A request left from
   an earlier run is unchanged, so a run whose tests fail after an answer
   still exits 1.
   - Known limits, accepted: a rehearsal already running before land
     started may write the request before land reads its identity, and a
     request `write_atomic` failed to write is not seen; both exit 1, as
     today. Two lands at once in one worktree are out of scope.
   - Exit 5 means the push owes an answer. A gate that failed in the same
     rehearsal is named above the request; the next land reports it.
   - Status word `answer-needed` in the verdict line, in `--json`, and in a
     detached land's receipt (`land --wait <receipt>` exits 5 too).
   - Output, all on stderr: `greengate: land: test-selected asks which
     tests cover this change (.greengate/test-selection-request.md);
     nothing was pushed`, the `next` line (the same land, `again`:
     `greengate land`, or `greengate land --tag <t>`), the verdict line in
     its usual format, and then one last line built from `again`:
     `answer in .greengate/test-selection.md, then run: greengate land`.
     A long tag wraps it, never cut. With `--json`, stdout holds only the JSON
     object, and the line is never in the JSON or the receipt.
     `docs/configuration.md`'s "the last line on stderr is always a
     verdict" gains this one exception.
   - Only the `rehearse` exit 1 branch is checked: a signal still wins
     (128+n), and every other exit keeps its meaning.
   - Exit codes 0 to 4 keep their meaning; the module's table (after 4,
     before 128+n) and `docs/configuration.md` gain the row for 5. The
     changelog fragment says land can exit 5, meaning an answer is owed and
     a retry without one fails the same way.
2. **Every exit 3 writes a request.** Today an answer that names an unknown
   Rust test id, or a vitest file that does not exist, exits 3 with its own
   lines but writes no request, so land could not tell it from a failure.
   Both now publish the request, with the bad ids written into its cause
   line in the file itself:
   `<n> answered id(s) in .greengate/test-selection.md match no test: <ids>.`
   (vitest: `answered test files that do not exist here: <files>.`).
   `run_rust` gains the tree, the context and the changed files it needs;
   `run_vitest_selection` already has the first two.
3. **The conf comment.** `greengate.conf` says a busy host defers the
   heavy gates to CI. It becomes: at commit, a busy host defers them, and
   says so; `greengate land` and `greengate rehearse` wait for a slot
   instead (ADR-0013), except at land's timeout ceiling; an inline
   `git push` defers. The whole file is hashed for trust, so the edit is
   followed by `greengate trust` in the worktree, and `greengate agents-md`.
4. **The `full` rehearsal.** A new test runs
   `GREENGATE_SELECTION=full greengate rehearse --wait` on a hookless commit
   with an upstream. It asserts exit 0, the full suite run exactly once
   (`calls == "full\n"`), no request file, and the tree stamped
   `pre-push-test-selected`, never `cargo-test`. It guards behaviour that
   already works; it is not a fix.
5. **The changed list.** For a new branch, `pushrefs::changed_files_for`
   diffs every pushed commit (`diff-tree --stdin`) and lists a path once per
   commit that touches it. `diff_tree_stdin` keeps each path once, in first
   order, and its comment stops claiming that the caller dedups
   (`manifest.rs` does not).

## Phases

- [ ] Phase 1 — `crates/greengate-runtime/src/land.rs` (`Status::AnswerNeeded`, the fresh-request check as a pure function with unit tests, `finish`'s last line, the table), `land_detach.rs` (`code_of_word`), `test_select.rs` (request on the two bad-answer paths), `pushrefs.rs` (dedup and a unit test), `greengate.conf` (comment, then `greengate trust`, `greengate agents-md`), `docs/` land exit-code table, `crates/greengate/tests/it/test_selected.rs` (t16 test now expects 5 and the last line; a failing-tests-after-answer case expects 1; a two-commit push lists `x.rs` once; the `full` rehearsal test), `changes/<slug>.md` from `greengate changelog new`. Then release 6.9.0 with `tag-release`.

### 🧑 Your steps

none

## Decision log

- 2026-12-03 — Exit 5, not 3: land's 3 already means unreachable or unverified, and 4 means not observed.
- 2026-12-03 — Detect the ask-back from the fresh request file, not by passing exit 3 up through rehearse and the hook, which drops it.

## Verification

- Phase 1: land on an unstamped tip that asks back → exit 5, last stderr line `answer in .greengate/test-selection.md, then run: greengate land`, `--json` status `answer-needed`, nothing on the remote.
- Phase 1: a stale answer → exit 5 again. The tip's answer, with the fake `cargo nextest run` failing → exit 1, the last line is the `refused` verdict, not the answer line.
- Phase 1: a detached land that asks back → receipt word `answer-needed`, `land --wait <receipt>` exits 5; `land --json` after an ask-back parses as one JSON document with status `answer-needed`.
- Phase 1: the tip's answer with passing tests → exit 0, remote tip equals the commit.
- Phase 1: a `warn` selector that asks back → exit 1, not 5.
- Phase 1: a unit test: `code_of_word("answer-needed")` is 5, an unknown word still 1.
- Phase 1: an answer naming an unknown id → exit 5 (the request is written, its cause names the bad ids).
- Phase 1: two commits that both touch `crates/a/src/x.rs`, landed with no answer → the request says `## Changed (1 files)`.
- Phase 1: `GREENGATE_SELECTION=full greengate rehearse --wait` → exit 0, `calls == "full\n"`, no request, stamp `pre-push-test-selected`.
- Phase 1: clippy `-D warnings`, `cargo fmt --check`, `greengate changelog check` → clean; the test-selected and land suites pass.

<!-- panel: repos=greengate adds=contract reviewers=backend,lang:rust,tui,unix,architect,po,codex body-sha=206961dc24dc -->
