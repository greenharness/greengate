---
status: done
branch: prog/follow-ups/f288-greengate-cat-file-failure-reads-absent
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f288-greengate-cat-file-failure-reads-absent
plan-id: p-01MA98YNCK9DRWHHBKNP1KFDVR
---
# A failed read of a tagged commit's waivers is not an absent file

## Review panel

👉 **Decide:** none — approve if the refusal names git's error for an unreadable commit and never blames a missing file.
📍 greengate · 1 phase · 1 PR · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex (gpt-6-astra).
**Changed by review:** `ls-tree --full-tree` (cwd-independent); an explicit `unreadable` flag; only blob entries are read.
**Verdicts:** round 1 four approve-with-changes; round 2 two approve, two approve-with-changes; Codex approve-with-changes, its wording fixes applied; bind on the final body approve or approve-with-changes, no blocker. Carried into implementation: the hint command needs `--full-tree`; empty stderr falls back to `exit status N`; the `-z` parse splits at the first TAB; tests for symlink, directory and `GIT_DIR`. Words 438 → 796 (×1.82), the growth being wording fixes.

## Picture

```
read tagged waiver: git ls-tree <commit> -- file
  prints nothing     -> absent: no waivers, no problem
  prints an entry    -> git show: text read as before
                        or fails: could not be read (git's reason)
  exits 128          -> could not be read (git's reason)
```

## Goal
When a release reads `.greengate-audit-waivers` from a tagged commit and the read itself fails, the refusal names git's error and does not claim the file is missing or tell the person to commit it. A release is still refused (fail closed); only the reason it gives changes.

## Non-goals
- No change to which waivers are honoured, to expiry, or to the fallback to the working tree when no commit resolves.
- No change to the rename fallback from `.amont-audit-waivers`.
- Other review findings from #691 stay where they are.

## Code review
- greengate: backend, lang:rust, unix, tui

## Behaviour
- A commit whose tree has no `.greengate-audit-waivers` (and no old-name file) is absent: no waivers, no problem. Unchanged.
- A commit that cannot be read (an object git does not know, or any other git failure) yields no waivers and one problem: `<file> could not be read (<git's reason>) — it waives nothing; check with: git ls-tree <short-commit> -- <file>`. The first-line shortening is local to the waiver message in `audit.rs`: `git::stdout_raw_or_why` keeps its full stderr, which changelog collection and index lookup also use. The reason is the trimmed first line of git's stderr, with a leading `fatal: ` removed, so the note stays on one line. The refusal does not carry the "commit the file and re-tag" hint, because the file may well be committed.
- An entry at the path that is not a regular file (a directory, a submodule, a symlink) is "could not be read", not absent, and nothing is shown from it.
- The read of the new name is final when it is unreadable: the old-name fallback (`.amont-audit-waivers`) is tried only when the new name is absent.
- The "commit the file and re-tag" hint stays for the case it describes: the file is absent from the tagged commit.

## Phases
- [x] Phase 1 — read a tagged commit's waiver with `git ls-tree -z --full-tree <commit> -- <file>` (root-relative like `<commit>:<file>`; empty means absent; only a blob entry, mode 100644 or 100755, is read; any other entry or a failure is unreadable), run both `ls-tree` and `show` through `git::stdout_raw_or_why` so git's stderr is kept, return a non-`NotFound` `io::Error` for an unreadable read, and set an `unreadable` flag on `Waivers` (set in `load_with`, OR-ed across commits in `load_all`) that `waiver_source` reads to drop the hint: `crates/greengate-runtime/src/hooks/audit.rs`, `changes/f288-cat-file-failure.md` (the release note, a fragment: the repository has `changes/`)

## Verification
- Phase 1: `cargo test -p greengate-runtime hooks::audit` → observed: 287 passed, 0 failed (`hooks::` subset, after the last change). Named tests: `an_unreadable_commit_names_git_and_is_not_absent`, `the_unreadable_refusal_does_not_blame_a_missing_file`, `an_unreadable_read_is_final_and_names_one_problem` (one problem, no old-name read). Not run on the parent commit: by construction the parent maps a failed `cat-file` to absent, so these assertions would fail there, but no run shows it.
- Phase 1: a committed waiver read from the repository root and from a subdirectory → observed: both read the entry, no problems (`--full-tree` holds).
- Phase 1: a tag on an unresolvable commit → observed: refusal names git's reason (`could not be read (…)`), the check-with command, no `commit the file` hint. The hint's absence is what the refusal text tests assert.
- Phase 1: a commit where `ls-tree` lists the blob but its object is gone → observed: unreadable with one problem, no waivers.
- Phase 1: a symlink and a directory at the waiver path → observed: `not a regular file` for each, no waivers.
- Phase 1: the `ls-tree` exit codes under the default locale → observed: absent path exit 0 with empty output; bad commit exit 128. NOT run: the non-repo case and the `LC_ALL=C` run. The tests set no `LC_ALL`; no code branches on git's text.
- Phase 1: a commit lacking the file → observed: no problem, and the `commit the file and re-tag` hint is kept (`waiver_source` with `Absent`; tested).
- Phase 1: `greengate-runtime` full `cargo test` → observed once before the last fixes: 1205 passed, 1 failed (the repo's hook scan, fixed: `Command::new` in the tests replaced by `git::output_in`). After that only `hooks::` was re-run: 287 passed. The full crate run was not repeated.
- Phase 1: the repository's `amont` pre-commit gate → observed: fmt passed after `cargo fmt`; clippy was deferred to CI because the host was busy (`pre-commit-clippy`). CI has not been checked yet.

## Implementation review

- implementation-review (opus), round 1: approve-with-changes. Blocking bool flag argument fixed (`WaiverRead` enum); missing tests added (root and subdirectory, missing blob, symlink and directory); misplaced doc comment and a vacuous assertion fixed.
- code-review-backend (sonnet): approve-with-changes. Mixed-tag hint drop kept: `load_all` ORs the flag, so the hint is dropped for both tags (fails closed; under-advises).
- code-review-language (sonnet): approve-with-changes. Test cwd guarded, `Option` parameter replaced by a hint closure, `Restore` drop guard added. The old-name warning now skips an unreadable new name, as the plan says.
- code-review-unix (sonnet): approve-with-changes. Non-blob names and `show`-failure case fixed and tested; no further finding.
- code-review-tui (sonnet): approve-with-changes. Doc comments and parser jargon fixed; the long check-with line kept on one line, deliberate.
- Deltas, after the rebase onto main: implementation-review (opus) approve-with-changes, blocking: nine best-effort discards without a reason (fixed: one `CwdGuard`, reasons on each cleanup, symlink test `cfg(unix)`). Confirming Delta on that: approve-with-changes, one placement finding (fixed). Last Delta on the comment move: approve. The Rust profile's confirming Delta: approve-with-changes, the same placement finding (fixed). Backend, unix and tui deltas: approve. Tokens and seconds not recorded.
- Sequence note: the branch was rebased onto main after the first review (f286 changed the same function; main's null-tag filter was reapplied). The rebase, not a code change, is why the deltas ran.

## Decision log
- 2026-12-20 — read via `ls-tree --full-tree` rather than `cat-file -e`: git exits 128 for a missing path and for a bad commit alike, and only its stderr tells them apart, which is locale-dependent. `ls-tree` prints nothing for an absent path and exits 128 only on a real failure. No code branches on git's text; the reason shown is git's own, untranslated.
- 2026-12-20 — the hint is dropped for a read failure only, not for expired or other problems, to keep the change to the reported defect.

## Outcome

Shipped: a tagged commit's waiver read distinguishes absent from unreadable. An unreadable read refuses with git's reason and a `check with:` command, and no longer blames a missing file; a non-regular entry is named as such. Tests cover the absent, unreadable, symlink, directory, missing-blob and subdirectory cases.

Not shipped or not checked: the `LC_ALL=C` exit-code run and the non-repo case; a real tag refusal on a terminal; the full crate test after the last fixes; CI's clippy (deferred). Known gap, deliberate: with two tags, one unreadable, the hint is dropped for both (fails closed).

Later: the two-tag gap is pinned by a test, the `LC_ALL=C` and non-repo exit codes are recorded, and a real tag refusal at 80 columns is captured, in `docs/plans/2026-12-31-tag-and-waiver-audit-tests-comments-refusal.md` (Verification, f463 and f464).

## Full reviews (reference)

- backend (sonnet): round 1 approve-with-changes (six findings, all accepted); round 2 approve-with-changes (five, carried); bind on the final body approve-with-changes (one, carried).
- lang:rust (sonnet): round 1 approve-with-changes (five, all accepted); round 2 approve-with-changes (three, carried); bind on the final body approve (no new blocker).
- tui (sonnet): round 1 approve-with-changes (four, three accepted, locale carried); round 2 approve-with-changes (four, carried); bind approve-with-changes (low findings only).
- unix (sonnet): round 1 approve-with-changes (four, all accepted); round 2 approve-with-changes (two, carried); bind approve-with-changes (one medium, carried into implementation).
- codex (gpt-6-astra, high): approve-with-changes; its three findings applied as wording (Verification, Behaviour).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix,codex body-sha=c259d6fecd7c -->

