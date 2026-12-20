---
status: active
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
- [ ] Phase 1 — read a tagged commit's waiver with `git ls-tree -z --full-tree <commit> -- <file>` (root-relative like `<commit>:<file>`; empty means absent; only a blob entry, mode 100644 or 100755, is read; any other entry or a failure is unreadable), run both `ls-tree` and `show` through `git::stdout_raw_or_why` so git's stderr is kept, return a non-`NotFound` `io::Error` for an unreadable read, and set an `unreadable` flag on `Waivers` (set in `load_with`, OR-ed across commits in `load_all`) that `waiver_source` reads to drop the hint; the tests set `LC_ALL=C`: `crates/greengate-runtime/src/hooks/audit.rs`, `changes/f288-cat-file-failure.md` (the release note, a fragment: the repository has `changes/`)

## Verification
- Phase 1: `cargo test -p greengate-runtime hooks::audit` runs `an_unreadable_commit_names_git_and_is_not_absent` and `the_unreadable_refusal_does_not_blame_a_missing_file`, which fail on the parent commit; `a_missing_waiver_file_in_a_commit_is_absent` is a regression guard that passes on both. A further test reads from a subdirectory and expects the committed waivers to be honoured. The unreadable test asserts exactly one problem, with no hint text and no fallback to the old name. Observed: pending.
- Phase 1: input a tag on a commit that resolves but whose waiver blob cannot be read (the blob absent from the object store) → expected refusal names git's error, no re-tag hint → actual: pending; input a commit lacking the file → expected hint kept → actual: pending. A tag on a nonexistent commit is not this case: `release_commits` then falls back to the working tree, which is tested separately.
- Phase 1: a commit where `ls-tree` lists a regular blob but `show` fails → expected no waivers, the problem names the failing `show`, no re-tag hint → actual: pending.
- Phase 1: exit codes of `git ls-tree` under `LC_ALL=C` for an absent path (expect 0, empty), a bad commit (expect 128), a non-repo (expect 128) → actual: pending.
- Phase 1: `greengate` workspace `cargo test` and the repository's `amont` pre-commit gate pass. Observed: pending.

## Decision log
- 2026-12-20 — read via `ls-tree --full-tree` rather than `cat-file -e`: git exits 128 for a missing path and for a bad commit alike, and only its stderr tells them apart, which is locale-dependent. `ls-tree` prints nothing for an absent path and exits 128 only on a real failure. No code branches on git's text; the tests set `LC_ALL=C`.
- 2026-12-20 — the hint is dropped for a read failure only, not for expired or other problems, to keep the change to the reported defect.

## Outcome

## Full reviews (reference)

- backend (sonnet): round 1 approve-with-changes (six findings, all accepted); round 2 approve-with-changes (five, carried); bind on the final body approve-with-changes (one, carried).
- lang:rust (sonnet): round 1 approve-with-changes (five, all accepted); round 2 approve-with-changes (three, carried); bind on the final body approve (no new blocker).
- tui (sonnet): round 1 approve-with-changes (four, three accepted, locale carried); round 2 approve-with-changes (four, carried); bind approve-with-changes (low findings only).
- unix (sonnet): round 1 approve-with-changes (four, all accepted); round 2 approve-with-changes (two, carried); bind approve-with-changes (one medium, carried into implementation).
- codex (gpt-6-astra, high): approve-with-changes; its three findings applied as wording (Verification, Behaviour).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix,codex body-sha=c259d6fecd7c -->

