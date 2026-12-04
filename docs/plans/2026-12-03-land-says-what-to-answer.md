---
status: done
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
   before the `last_rehearsal()` probe; `test_select::asked_back` (it reads
   the file) has unit tests (absent → present, same identity, other tree
   line, an identical rewrite), and shares `tree_line` with the request. A request left from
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
   - Output, all on stderr: `greengate: land: nothing was pushed;
     test-selected needs an answer`, `greengate: land: the request is in
     .greengate/test-selection-request.md`, the `next` line (the same land,
     `again`: `greengate land`, or `greengate land --tag <t>`, the tag
     shell-quoted), the verdict line in its usual format, and then one last
     line built from `again`:
     `answer in .greengate/test-selection.md, then run: greengate land`.
     It is never wrapped or cut, even past 80 columns for a long tag.
     `land --wait <receipt>` ends on the same line, on stderr, after its
     verdict (which `--wait` prints on stdout). One `again_for(dst)` builds
     the land to re-run for both. With `--json`, stdout holds only the JSON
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

- [x] Phase 1 — `crates/greengate-runtime/src/land.rs` (`Status::AnswerNeeded`, the fresh-request check as a pure function with unit tests, `finish`'s last line, the table), `land_detach.rs` (`code_of_word`), `test_select.rs` (request on the two bad-answer paths), `pushrefs.rs` (dedup and a unit test), `greengate.conf` (comment, then `greengate trust`, `greengate agents-md`), `docs/` land exit-code table, `crates/greengate/tests/it/test_selected.rs` (t16 test now expects 5 and the last line; a failing-tests-after-answer case expects 1; a two-commit push lists `x.rs` once; the `full` rehearsal test), `changes/<slug>.md` from `greengate changelog new`. Then release 6.9.0 with `tag-release`.

### 🧑 Your steps

none

## Decision log

- 2026-12-03 — Exit 5, not 3: land's 3 already means unreachable or unverified, and 4 means not observed.
- 2026-12-03 — Detect the ask-back from the fresh request file, not by passing exit 3 up through rehearse and the hook, which drops it.
- 2026-12-04 — Exit 5 is public once released: retiring it later breaks any script that maps land's codes (architect review).
- 2026-12-04 — The consumer follow-up was filed to the decisions inbox on 2026-12-03, before any tag: worktree-task F6, relais-verified-push, greenbelay `land-retry`.

## Verification

All rows observed on 2026-12-04 on tree `3a3c7a35…` (commit `d647abbd`), a fake `cargo` and a bare `origin`; the tests named are in `crates/greengate/tests/it/test_selected.rs` unless said.

- Phase 1: land on an unstamped tip that asks back, `--json` → exit 5, last stderr line `answer in .greengate/test-selection.md, then run: greengate land`, stderr names `the request is in .greengate/test-selection-request.md`, stdout one line with `"status":"answer-needed"` and no answer line, remote has no `feat/x` → observed (`an_ask_back_at_land_exits_5_and_ends_on_the_answer_file`). A second land with no answer → exit 5 again → observed.
- Phase 1: the tip's answer with the fake `cargo nextest run` failing → exit 1, last line starts `refused `, no answer line, the old request still on disk → observed (same test). Then passing → exit 0, remote tip equals the commit → observed.
- Phase 1: the t16 test with a stale answer → exit 5, "is for tree" naming it → observed (`a_deferred_commit_asks_back_at_land_and_lands_on_the_answer`, now asserting 5 twice and the last line).
- Phase 1: `land --detach --json`, then `land --wait <receipt>` → exit 5, receipt `"status":"answer-needed"`, last stderr line the answer line and none on stdout, nothing pushed → observed (`a_detached_ask_back_waits_to_exit_5_and_says_what_to_answer`).
- Phase 1: a `warn` selector that asks back, then a blocking `false` gate → exit 1, request written, no answer line → observed (`a_warn_selector_asking_back_leaves_another_failure_a_refusal`); before `selector_blocks` the same run read as an ask-back.
- Phase 1: unit tests `land_detach::tests::a_receipt_word_maps_to_its_exit_code` (5; unknown word 1), `land::tests::the_answer_line_names_the_file_and_the_same_land` (64 columns; a 100-character tag kept whole, no newline; `again_for` quotes `v1;false`), `test_select::tests::an_ask_back_is_a_new_request_for_the_pushed_tree`, `pushrefs::tests::a_path_several_commits_touch_is_listed_once_in_first_order` → pass.
- Phase 1: an answer naming `a::nope` → exit 5, the request file holds `1 answered id in .greengate/test-selection.md match no test: a::nope.` and the tree line → observed (`an_unknown_answered_id_rewrites_the_request_with_it`). The vitest missing-file path writes the same way in code; no vitest fixture runs it.
- Phase 1: two commits both touching `crates/a/src/x.rs`, landed with no answer → `## Changed (1 files)` → observed (`a_file_two_pushed_commits_touch_is_listed_once`).
- Phase 1: `GREENGATE_SELECTION=full greengate rehearse --wait` on a hookless commit → exit 0, `calls == "full\n"`, no request, stamp `pre-push-test-selected`, no `cargo-test` → observed (`the_full_escape_rehearses_and_stamps_test_selected`).
- Phase 1: `greengate.conf` comment edit → `greengate trust` printed `✓ trusted (d3170a26…)`, `greengate agents-md` left AGENTS.md unchanged → observed.
- Phase 1: `cargo test -p greengate --test it -- test_selected land` → 62 passed (on `d647abbd`'s tree); `cargo test -p greengate-runtime --lib` → 966 passed (first commit), 45 of `land`/`test_select`/`pushrefs` after the fixes; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo fmt --all --check` exit 0; `greengate changelog check` exit 0; both commits passed the pre-commit gate (the whole `greengate::it` binary, answer `none`) → observed.

## Implementation review

- implementation-review: approve-with-changes (88k, 62 s) → delta approve-with-changes (40k, 55 s: `--wait` line to stderr, `repo` name, one `again_for`) → delta approve (36k, 32 s). All findings fixed.
- backend: approve-with-changes (45k, 29 s) → delta approve (19k, 9 s); detached test and `--wait` line added; deliberate: no tag-land fixture, the tag form is unit-tested.
- lang:rust: approve-with-changes (31k, 18 s) → delta approve (19k, 8 s); deliberate: i32 codes as the module, the clone in `first_of_each`. unix: approve (34k, 17 s).
- tui: approve-with-changes (34k, 15 s) → delta approve (19k, 9 s). architect: approve-with-changes (35k, 16 s) → delta approve (19k, 9 s); deliberate: shell helpers stay in `land.rs` until a third caller.
- deliberate: `finish` reads the re-run command from `next`, which `prestage` sets from `again_for`; the vitest missing-file request and a tag land have no end-to-end fixture.

## Outcome

`greengate land` exits 5, `answer-needed`, when a blocking `test-selected` asks back, and ends on `answer in .greengate/test-selection.md, then run: greengate land`; `--wait` ends the same way. Every exit 3 writes a request, a new branch lists each path once, the conf comment is right, and the `full` rehearsal has a test. Next: push, merge, release 6.9.0.
