---
status: active
branch: prog/follow-ups/f465-greengate-two-tag-unreadable-and-absent-test
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f465-greengate-two-tag-unreadable-and-absent-test
plan-id: p-01MB67N00ZA7K1NTDAKYVDM6VE
---
# greengate's tag and waiver audit: tests, comments and refusal text

## Review panel

👉 **Decide:** none — approve if one PR for seven small audit follow-ups, with f454 dropped if it does not reproduce, is acceptable.
**Changed by review:** f454 reproduces first; f461 skips the placeholder read; one-line back-reference for later audits.
📍 greengate · 3 phases · next: Phase 1: tests, comment and refusal text. Panel: backend, lang:rust, tui, unix (sonnet-5-6).
**Verdicts:** round 1 four approve-with-changes; round 2 three approve-with-changes (applied); backend bind on the final body approve; codex: not installed; words 547 → 883 (×1.61).
(pending)

## Picture

```
push v* tags -> foreign_checkout (once per push, Ledger)
             -> Waivers::load_all -> waiver_source (placeholder clause)
```

The picture shows the path a release tag push takes through the audit, and where each part of this plan sits on it.

## Goal

Seven follow-ups on the release-tag waiver audit (`hooks/audit.rs`), answered in one pull request:

- f465: a test pins the hint behaviour for two tags, one with an unreadable waiver file and one with an absent one.
- f455: the two-tag test comment in `tests/it/audit.rs` states the current rule.
- f458: a unit test gives `waiver_source` only placeholders.
- f463: `git ls-tree` exit codes and first stderr lines recorded under `LC_ALL=C` and outside a repository.
- f464: a real `v*` tag refusal for an unreadable waiver file captured at 80 columns.
- f454: the foreign-checkout refusal prints once per push, not once per audit tool; a later audit prints one line, `<tool>: refused for the same foreign checkout (reason printed once, by another audit)`, and still fails.
- f461: a mixed push with a tag that names no commit says `<refs/tags/name> names no commit here and waives nothing; delete or re-point it`, and no longer advises a re-tag.

## Non-goals

- No change to which waivers are honoured, to expiry, or to the waiver intersection in `Waivers::load_all`.
- The full foreign-checkout refusal keeps its wording and exit code.

## Code review

- greengate: backend, lang:rust, unix, tui (architect left out: no new module)

## Stock option

No stock option applies: this changes greengate's own audit hook, which no off-the-shelf tool replaces.

## Behaviour

- f465: with tags at different commits `foreign_checkout` refuses first, so the two-tag waiver read is reachable only through `Waivers::load_all`. The test builds two real commits (symlink at the waiver path; no file), calls `load_all` in both commit orders (the absent-first order fails without `merged.unreadable |=`), and asserts: nothing is waived, one problem names git's reason for the unreadable commit (`not a regular file`), the absent commit adds none, `unreadable` is set, and `waiver_source` with the resulting read drops the "commit the file and re-tag" hint for both tags (fails closed, as the f288 plan records).
- f455: comment only.
- f458: `waiver_source(&[null], Absent)` and `(&[null, null], Unreadable)` both give the working-tree line.
- f463: observed, not coded; a code change and a test only if a case maps wrong.
- f464: observed on a real push; a fix only if a line is cut or the command is unusable.
- f454: first count the refusal lines on the parent commit with two audit tools through the `pre-push` dispatcher, under `block` and under `warn` for the first audit (at `block` the push stops at the first failure). If the count is 1 in every configuration, f454 is closed as not reproduced and Phase 2 is dropped. Otherwise `Ledger` holds the answer in a `OnceLock<Option<String>>`, the full refusal is printed inside `std::sync::Once::call_once` (audits run concurrently, so the others block until it is out), and every other audit prints the one line given under Goal and returns `Outcome::Failed`. The integration test uses the reproducing configuration, asserts the full refusal once and the one-line form once, and fails without the change.
- f461: `load_all` runs no git read for the null placeholder (it contributes `Waivers::default()`: it waives nothing and adds no "could not be read" note or `git ls-tree 000…` command). `release_commits` passes the unresolved ref names to `waiver_source`, which, when the push holds a placeholder beside a real commit, prints the clause given under Goal in place of "commit the file and re-tag". Unit tests assert the clause with the tag name, and that no problem names the null oid. No change to which waivers are honoured.

## Phases

- [ ] Phase 1 — tests, comment and refusal text for f465, f455, f458, f461: `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`, `changes/f465-tag-audit-tests.md`
- [ ] Phase 2 — memoise the foreign-checkout refusal on the `Ledger` (f454): `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`
- [ ] Phase 3 — observe f463 and f464 and record them under Verification: `docs/plans/2026-12-31-tag-and-waiver-audit-tests-comments-refusal.md`, `docs/plans/2026-12-20-cat-file-failure-reads-absent.md`

## Verification

- f465, f458, f461: each named unit test run → the asserted lines → observed output.
- f455: the comment at the two-tag case in `tests/it/audit.rs` states that tags at different commits are refused → observed text.
- f461: a commit tag beside a `v*` tag on a blob (names no commit) with a vulnerable lockfile → refused, the new clause, no null oid, no `commit the file` hint → observed stderr.
- f454: two audit tools on the parent, then the branch → expected on the branch: one full refusal and one short line, both audits failed → observed counts.
- f463: `git ls-tree` on an absent path, a bad commit and outside a repository, default locale and `LC_ALL=C` → expected: absent path exits 0 with no output; bad commit and outside a repository exit 128 with a `fatal:` line → observed below.
- f464: a scratch repository with a local bare remote (never greengate's remote), a `v*` tag whose commit holds the waiver file as a symlink, at 80 columns → expected: refused, the reason `not a regular file` shown, no line cut, any printed command usable as shown → observed capture below.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=81194dc8da56 -->
