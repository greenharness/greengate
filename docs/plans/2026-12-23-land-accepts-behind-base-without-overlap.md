---
status: done
branch: prog/follow-ups/f98-land-accepts-behind-base-without-overlap
repos: [greengate]
adrs: [ADR-0029, ADR-0031]
ticket: greengate:follow-ups/f98-land-accepts-behind-base-without-overlap
plan-id: p-01MAGJK2FNMZJD633HM96030MJ
---
# f98: land accepts a behind head with no overlap

## Review panel

👉 **Decide:** none — approve if accepting clean no-overlap behind heads saves more rounds than CI-on-main breaks cost.
📍 greengate · 1 phase · next: Phase 1, then merge (release held for skills t35). Panel: backend, lang:rust, tui, unix, architect, po (sonnet), codex.
📄 Full reviews: `2026-12-23-land-accepts-behind-base-without-overlap.reviews.md`.
**Changed by review:** diff flags pinned, overlap read first; an accepted verdict binds its sha (retry and moved HEAD refuse); journal once pushed.
**Verdicts:** final: 3 approve, 3 approve-with-changes (lows); codex 2 high applied; 11 carried; words 1076 → 1761 (×1.64, high fixes); remove 0, merge 0.

## Picture

```
land
  resolve -> base check (fetch, merge-base --is-ancestor)
     |- up to date            -> go on (behind 0)
     |- skipped (no base, ...) -> go on (base_check skipped)
     `- behind -> trial merge (merge-tree --write-tree) + overlap
          |- clean AND overlap read AND empty
          |      -> go on: two stderr lines, JSON trial_merge = <tree>,
          |         journal "behind-base-accepted" once pushed   [new]
          `- conflict | overlap | anything unreadable
                 -> refuse "behind-base", as today
```

Overlap: the paths changed on the base since the fork point that are also
paths the branch changed since it (`git diff --name-only --no-renames --no-relative`,
plans included).

## Goal

Ticket f98, from f96's Resolution "Option kept: (a)": `greengate land` lets a head behind its base go on when `git merge-tree --write-tree` is clean and no path changed on the base since the fork point is a path of the branch. Any overlap, conflict or unreadable answer refuses with `reason: "behind-base"` as today. The land records the trial merge it judged. A replacing record (ADR-0031) states the narrowed refusal; ADR-0029 is not edited.

## Findings (2026-12-23, `7eb3f18c4`)

- `land_base::check` (`crates/greengate-runtime/src/land_base.rs`) answers `Outcome::Go` or `Outcome::Behind`; `base_verdict` is the pure judge over `Answers`. `gather_behind` already runs `merge-tree --write-tree --name-only -z`, the merge-base, patch ids and the rule paths, and computes `shared_paths` (both sides changed, `docs/plans/` left out) only when the patch ids differ.
- `land` (foreground and the detached worker), `behind_at_launch` (the `--detach` launcher) and `dry_run_branch` call `check`. A `Go` already carries its `BaseFacts` into the report JSON (`json_fields`).
- `journal` writes `<git-common-dir>/greengate/land-journal.jsonl` for real refusals only. No other repository reads it (searched greenbelay, relais, decisions).
- `changed_paths` uses `git diff --name-only`, which follows renames by default: a branch that renamed `a.rs` lists only the new name, so a base edit of `a.rs` would not read as an overlap.
- `greengate ship` has no base check (f96): no change there. merge-when-green step 1d is skills `t35`, not this ticket.

## Phases

- **Phase 1**, one PR:
  - `land_base.rs`: `Answers.shared_paths` becomes `overlap`, every path changed on both sides since the merge-base, plans included, read right after the merge-base and before the patch ids, so a slow carry read cannot starve it. `carry_of` filters `docs/plans/` out of it, so `carry` and `carry_files` read as today. `changed_paths` passes `--no-renames --no-relative --ignore-submodules=none`, so a rename lists both of its paths and neither `diff.relative` nor `diff.ignoreSubmodules` can hide one.
  - `base_verdict` gains `Verdict::Clean { behind, tree, carry }`: ancestry exit 1, `merge-tree` exit 0 with a tree, and `overlap` read as empty. Everything else behind stays `Verdict::Behind` (conflict, overlap, `merge-tree` absent, failed or timed out, no tree, merge-base or overlap unread), which now also carries the overlap, or which answer could not be read.
  - The non-unix `run_git_with` returns an answer only for a complete stdout read: a read error, a reader that does not report back, or output past `MAX_ANSWER_BYTES` is `Ran::Failed`, so an incomplete overlap refuses instead of reading as empty; a zero-byte complete read stays an empty diff.
  - `BaseFacts` gains `trial_merge: Option<String>` (the merged tree) `overlap: Option<Vec<String>>` (`None` = not read) and `unread: Option<String>` (which answer could not be read, for stderr); JSON `trial_merge` (string or null) and `overlap` (array, or null when not read) beside `base_check` in every land document that ran the check. `check` returns `Outcome::Go` for `Clean`, with `behind`, `carry` and `trial_merge` set.
  - `land.rs`, accepted: a `Go` holding a `trial_merge` prints two stderr lines, each under 80 columns with `origin/main`: `greengate: land: the branch is N commit(s) behind origin/main` and `greengate: land: trial merge clean (tree <short>), no path overlaps; landing` (the dry run ends `; would land`). The `--detach` launcher (`behind_at_launch`) prints them too, since the worker's stderr goes only to its log. A real land (foreground or detached worker) journals `reason: "behind-base-accepted"`, `trial_merge`, `base_sha` (the base commit judged, resolved once after the fetch and passed to every later git call of the check) and `pushed` only once the push is accepted (`PushOutcome::Done`); a land stopped by a gate or a failed push writes no accepted line. `journal` takes the reason as an argument.
  - `land.rs`, the hook retry: when the pre-push hook moved HEAD and the base check had accepted a behind head, `land` runs the base check again on the new HEAD before the retry; `Behind` refuses (`behind-base`), and so does a `Go` whose check was skipped (failed fetch, unanswered ancestry), since the new HEAD was never judged; any other `Go` replaces the report's facts.
  - `land.rs`, the judged head: an accepted verdict is bound to the sha it checked. Before `prestage`, an attempt whose HEAD is not that sha refuses (`behind-base`, the new HEAD as `pushed`, a `HEAD moved since the base check` line), so old acceptance facts never ride a newer HEAD; a re-check on the hook retry rebinds it. A test moves HEAD to an overlapping commit after the base check (a `git` shim on the remote-tip read) and expects that refusal, no push and no accepted journal line.
  - `land.rs`, refused: a refusal also says why on stderr: `greengate: land: changed on both sides (N): <paths>` (plans included, capped like the conflict list), or `greengate: land: could not judge the trial merge: <which answer>`.
  - ADR-0031, `cli.land-refuses-behind-base`, `replaces: [ADR-0029]`: ADR-0029's choice narrowed to a behind head that conflicts, overlaps, or whose trial merge or overlap cannot be read; a clean no-overlap behind head lands and records `trial_merge`. The new choice restates every clause of ADR-0029's that still holds (modes covered and `--tag` excluded, base order, refusal before the gates, JSON fields and `next`, the fetch-failure and no-base skip, the dry run's no-fetch rule, `pushed` and `dst` on `behind-base` and `foreign-tip`), since `replaces` retires the whole record. The reason cites f96's counts and its risk (a semantic conflict across different files shows in CI on `main`, fixed forward). `greentopo heads --write` regenerates `adr/HEADS.md`.
  - `docs/configuration.md`, the `greengate land` section: when a behind branch lands or is refused, and the `behind`, `trial_merge` and `overlap` JSON fields.
  - A changelog fragment `changes/f98-land-behind-no-overlap.md`.
  - Tests:
    - unit (`land_base::tests`): clean merge and empty overlap → `Clean` with the tree; overlap → `Behind`; overlap unread (`None`) → `Behind`; clean merge with no tree → `Behind`; conflict → `Behind` (existing); `carry_of` still leaves plans out of `carry_files`.
    - integration (`crates/greengate/tests/it/flows/land.rs`): `an_unrelated_change_on_the_base_lands` (base adds `elsewhere.txt`; exit 0, pushed, `behind: 1`, `trial_merge` a 40-hex tree, the two lines, one journal line `behind-base-accepted` with `pushed`; its `--dry-run` says `would-land`, `would land`, and writes no journal). The overlap with no conflict (`context_moved_next_to_the_branch_reads_carry_no`, now asserting `changed on both sides (1): map.md`) and the conflict test keep refusing `behind-base`. The carry-yes, rule-file, closed-pipe and slow-patch-id (`a_carry_that_outlasts_its_timeout_reads_unknown_and_still_refuses`) tests now also move line 1 of `map.md` on the base, so they overlap and keep testing the refusal; carry-yes still reads `yes` (line 1 is outside the hunk's context).
    - `a_rename_on_the_branch_overlaps_an_edit_of_the_old_path`: the branch renames `map.md` to `atlas.md` and changes nothing else, the base edits line 1 of `map.md`; `merge-tree` is clean (git follows the rename), and the land refuses `behind-base` since `map.md` is in both lists.
    - `a_plan_file_changed_on_both_sides_refuses`: branch and base edit different hunks of one `docs/plans/` file; clean merge, `behind-base`, the plan named on the overlap line and absent from `carry_files`.
    - `an_overlap_outside_a_relative_diff_still_refuses`: `diff.relative=true`, the land runs from a subdirectory, the overlap is outside it: `behind-base`.
    - `a_hook_retry_onto_an_overlap_refuses` (unix): an accepted behind head; the hook commits an edit of a path the base changed and asks to push again; exit 1, `behind-base`, the remote did not receive it.
    - `a_hook_retry_whose_recheck_cannot_fetch_refuses` (unix): an accepted behind head; the hook commits, points `remote.origin.url` at a missing path and asks to push again; exit 1, `behind-base`, the remote did not receive it, no `behind-base-accepted` line.
    - `a_detached_land_of_an_unrelated_base_change_lands` (unix): the launcher prints the two lines, the remote branch reaches HEAD, the journal holds one `behind-base-accepted` line.

## Non-goals

- No change to `ship`, the tag land, `--force`'s lease, the fetch and skip rules, or the dry run's no-fetch rule.
- No change to the `pull_rebase` hook's advice line.
- No semantic check across files: CI on `main` is the net, as f96 chose.
- merge-when-green step 1d (skills `t35`). The greengate release that carries this change waits until `t35` is merged: otherwise step 1d refuses a behind head that `land` accepted, after its gates and review, later than today's refusal. This PR merges; it cuts no release.

## Code review
- greengate: backend, lang:rust, unix, tui

## Behaviour

A branch behind its base used to be refused every time. Now `greengate land` pushes it when the trial merge is clean and the base changed no path the branch changed: exit 0, JSON `behind: N`, `trial_merge: "<tree>"`, two stderr lines, and a journal line `behind-base-accepted` once the push is accepted. Any overlap, a conflict, or an answer git did not give in time still refuses with `behind-base`, exit 1, the same fields and `next`, and a line naming the overlapping paths or the answer that was missing. `--dry-run` answers the same way from the refs it has.

## Verification

- `cargo test -p greengate-runtime land_base` and `cargo test -p greengate --test it -- flows::land`: every test above passes; with `Verdict::Clean` mapped back to a refusal, `an_unrelated_change_on_the_base_lands` fails.
- Pilot: in a scratch clone with a bare remote, advance `main` with an unrelated file, then `./target/debug/greengate land --json` on a branch behind it: exit 0, the remote branch is HEAD, `trial_merge` set, the journal holds one `behind-base-accepted` line. Then advance `main` on a branch file: exit 1, `behind-base`.
- `cargo fmt --check`, `cargo clippy -p greengate -p greengate-runtime --all-targets -- -D warnings`, `greentopo check` (or the repository's ADR lint): exit 0.

## Verification results

Observed 2026-12-23. First pass on `0be41061e` plus the working tree; final pass on the closing tree, rebased on `f5347d667` (f97 and f565 merged).

- `cargo test -p greengate-runtime land_base` → pass expected → passed (with the 7 new unit tests); `cargo test -p greengate-runtime land` → passed.
- `cargo test -p greengate --test it -- flows::land` → all pass expected → 18 passed after fixing two test fixtures (the hook test's content made a conflict, not an overlap; the gitlink test picked one sha twice). `cargo test -p greengate --test it -- land` → 73 passed.
- Final tree: `cargo test -p greengate-runtime land` → passed; `cargo test -p greengate --test it -- land` → 80 passed; clippy `-D warnings` and `cargo fmt --check` → exit 0.
- Mutation: `Verdict::Clean` disabled → `an_unrelated_change_on_the_base_lands` fails expected → failed (exit 1, refused); `merge.directoryRenames=conflict` changed to `=true` → `a_directory_the_base_renamed_refuses_whatever_the_merge_config` fails expected → failed, and the branch landed with its file moved. Both restored.
- Mutation: `--ignore-submodules=none` removed → `a_gitlink_bumped_on_both_sides_refuses_despite_ignore_submodules` fails expected → failed, and the head was pushed; the sha binding disabled → `a_head_that_moves_after_the_check_is_refused` fails expected → failed, and the head was pushed. Both restored.
- Pilot, built binary, scratch bare remote, base moved by an unrelated file → exit 0 expected → exit 0, the two lines, remote = HEAD, `trial_merge` set, one `behind-base-accepted` journal line with `base_sha` and `pushed`. Base then edits the branch's file → exit 1 `behind-base` expected → exit 1, `conflicts (1): f.txt`, `overlap: null` (not read on a conflict).
- `cargo fmt`, `cargo clippy -p greengate -p greengate-runtime --all-targets -- -D warnings`, `cargo check -p greengate-runtime --target x86_64-pc-windows-gnu`, `greentopo check` (151 records, no findings), `relais programme check docs/programmes/follow-ups` → exit 0 each.

## Carried findings, done in implementation

- The skipped re-check and the moved HEAD print their own lines (`the new commit was not checked`, `nothing was pushed`) and never `a merge would refuse it` (tui); both tests assert the absence of `; rebase first`, the refusal headline.
- The non-unix read decision is `read_complete`, built for tests on every platform, reading cap + 1, with a unit test (backend, lang:rust).
- The gitlink test (lang:rust); the hook-retry overlap test asserts the journal (lang:rust); ADR-0031 names the two unjudged-head refusals (architect); the comments citing ADR-0029 cite ADR-0031 (architect).
- Not done here: holding the merge until skills `t35` (architect, deliberate: the ticket's Done-when requires this merge; t35 is open and unstarted). The release hold and the two-week count go to the fold as a follow-up ticket blocked by `t35` (po, backend).

## Implementation review

- implementation-review (opus): round 1 approve-with-changes (unjudged refusal kept old facts, fixed; plan record items, fixed here); Delta and confirming Delta approve-with-changes, plan items only; 130k+53k+43k, 295+36+58 s.
- backend (sonnet): round 1 approve-with-changes (retry-accept test, one journal write, holds-until; fixed); Delta approve-with-changes (directory-rename pin test, added); confirming Delta approve. 78k+24k+20k.
- lang:rust (sonnet): round 1 approve-with-changes (unjudged facts, skip arm, wording, fixed; unix partial read deliberate: no descendant holds `git diff --name-only` stdout without a terminal); Delta approve. 60k+16k.
- unix (sonnet): round 1 approve-with-changes (unjudged facts, fixed); Delta approve. Deliberate: Ctrl-C after an accepted push writes no accepted line (the count is a lower bound); the `--detach` launch document carries no `trial_merge` (the worker's report and journal do).
- tui (sonnet): round 1 approve-with-changes (wording, headline cause, unjudged overlap, fixed; "no path overlaps" kept for 80 columns, deliberate); Delta approve-with-changes (headline 82 columns, now `; rebase first`); confirming Delta approve. Left open, filed as a follow-up: no test asserts the headline is printed (implementation-review, backend, low).

## Decision log

- Overlap counts plan files and renames (`--no-renames`), stricter than `carry`'s list: the rule is "no path of the branch", and a missed overlap pushes a head that was not merged by a person. decided-by: agent (ADR-0080).
- The accepted land is journalled under a distinct reason, `behind-base-accepted`, so a count of `behind-base` lines still counts refusals, and f96's unmeasured risk (how often a no-overlap merge breaks `main`) can be counted later. decided-by: agent (ADR-0080).
- Two weeks after the release, count `behind-base-accepted` lines and the red `main` runs caused by such a merge; at 2 or more, reopen f96 and return to refusing. decided-by: agent (ADR-0080).
- The panel's medium additions that took the body past ×1.25 (docs section, plan-file and detached tests, the step 1d note) are kept: each protects a stated claim, and a drive has no person to ask. decided-by: agent (ADR-0080).

<!-- panel: repos=greengate adds=contract reviewers=backend,lang:rust,tui,unix,architect,po body-sha=0358d0143dd5 -->
