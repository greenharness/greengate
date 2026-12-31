---
status: done
branch: prog/follow-ups/f465-greengate-two-tag-unreadable-and-absent-test
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f465-greengate-two-tag-unreadable-and-absent-test
plan-id: p-01MB67N00ZA7K1NTDAKYVDM6VE
---
# greengate's tag and waiver audit: tests, comments and refusal text

## Review panel

👉 **Decide:** none — approve if one PR for seven small audit follow-ups, with f454 dropped if it does not reproduce, is acceptable.
**Changed by review:** f454 reproduces first; f461's placeholder read was already skipped on main (f460); one-line back-reference for later audits.
📍 greengate · 3 phases · next: Phase 1: tests, comment and refusal text. Panel: backend, lang:rust, tui, unix (sonnet-5-6).
**Verdicts:** round 1 four approve-with-changes; round 2 three approve-with-changes (applied); backend bind on the final body approve; codex: not installed; words 547 → 883 (×1.61).
(pending)

## Picture

```
push v* tags -> foreign_checkout (each audit; Ledger: full text once per push)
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
- f454: the foreign-checkout refusal prints once per push, not once per audit tool; a later audit prints one line, `<tool>: refused, the checkout is not at the tagged commit (see <first tool>)`, and still fails.
- f461: a mixed push with a tag that names no commit says `<refs/tags/name> names no commit here and waives nothing; push the other tags without it, or delete or re-point it`, and no longer advises a re-tag.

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
- f454: first count the refusal lines on the parent commit with two audit tools through the `pre-push` dispatcher, under `block` and under `warn` for the first audit (at `block` the push stops at the first failure). If the count is 1 in every configuration, f454 is closed as not reproduced and Phase 2 is dropped. Otherwise `Ledger` holds the name of the audit that recorded the full refusal in a `OnceLock<String>` (set inside `get_or_init`, so concurrent audits block until it is set; the refusal itself is judged by each audit, so a checkout that moves mid-push is still caught), and every other audit prints the one line given under Goal and returns `Outcome::Failed`. The integration test uses the reproducing configuration, asserts the full refusal once and the one-line form once, and fails without the change.
- f461: The null placeholder needs no read from this ticket: main's f460 (`a080077ca`) made `load_at` answer for it with its own note, no git call and no `git ls-tree 000…` command, and this ticket relies on that. `release_commits` passes the unresolved ref names to `waiver_source`, which, when the push holds a placeholder beside a real commit, prints the clause given under Goal in place of "commit the file and re-tag". Unit tests assert the clause with the tag name (one and several). No change to which waivers are honoured.

## Phases

- [x] Phase 1 — tests, comment and refusal text for f465, f455, f458, f461: `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`, `changes/tag-audit-follow-ups.md`
- [x] Phase 2 — print the full foreign-checkout refusal once per push, claimed on the `Ledger` (f454): `crates/greengate-runtime/src/hooks/audit.rs`, `crates/greengate/tests/it/audit.rs`
- [x] Phase 3 — observe f463 and f464 and record them under Verification: `docs/plans/2026-12-31-tag-and-waiver-audit-tests-comments-refusal.md`, `docs/plans/2026-12-20-cat-file-failure-reads-absent.md`

## Verification

- f465, f458, f461: each named unit test run → the asserted lines → observed output.
- f455: the comment at the two-tag case in `tests/it/audit.rs` states that tags at different commits are refused → observed text.
- f461: a commit tag beside a `v*` tag on a blob (names no commit) with a vulnerable lockfile → refused, the new clause, no null oid, no `commit the file` hint → observed stderr.
- f454: two audit tools on the parent, then the branch → expected on the branch: one full refusal and one short line, both audits failed → observed counts.
- f463: `git ls-tree` on an absent path, a bad commit and outside a repository, default locale and `LC_ALL=C` → expected: absent path exits 0 with no output; bad commit and outside a repository exit 128 with a `fatal:` line → observed below.
- f464: a scratch repository with a local bare remote (never greengate's remote), a `v*` tag whose commit holds the waiver file as a symlink, at 80 columns → expected: refused, the reason `not a regular file` shown, no line cut, any printed command usable as shown → observed capture below.

### Observed (2026-12-31)

- f465, f458, f461: `cargo test -p greengate-runtime hooks::audit` → pass, including `two_tags_one_unreadable_one_absent_drop_the_hint_for_both` (both commit orders), `waiver_source_given_only_placeholders_names_the_working_tree`, `waiver_source_names_an_unresolved_tag_instead_of_advising_a_retag`; `cargo test -p greengate --test it audit::` → 63 passed, including `a_mixed_push_names_the_tag_that_names_no_commit`.
- f455: the comment above the two-tag case in `tests/it/audit.rs` now reads "Two tags at different commits are refused from any one checkout; two tags at one commit share that commit's waiver file, so both are waived."
- f454: reproduced on the parent through the `pre-push` dispatcher with two audit tools. With both at the default `block`, the refusal printed once (the push stops at the first failure). With audit-js at `warn`, it printed twice, the full text for audit-js and again for audit-rust. On the branch: one full refusal and one `audit-rust: refused, the checkout is not at the tagged commit (see audit-js)`, both audits failed (`a_foreign_checkout_refusal_is_printed_once_per_push`).
- f463 (git 2.x on this host, scratch repository):

  | case | default locale | `LC_ALL=C` |
  |---|---|---|
  | absent path | exit 0, empty output | exit 0, empty output |
  | bad commit (40 `a`) | exit 128, `fatal: not a tree object` | exit 128, `fatal: not a tree object` |
  | outside a repository | exit 128, `fatal: not a git repository (or any of the parent directories): .git` | the same |

  Every case maps to the outcome the code gives it (empty is absent, exit 128 is unreadable with git's first line); no code or test change.
- f464: a scratch repository with a local bare remote, a `v*` tag on a commit holding `.greengate-audit-waivers` as a symlink, the pre-push hook run from the branch's binary with `COLUMNS=80`. The refusal prints the lines `audit-js: .greengate-audit-waivers could not be read (is a symlink, not a regular file) — it waives nothing; check with: git ls-tree --full-tree <40-hex commit> -- .greengate-audit-waivers`, then `waivers read from tag commit <10-hex> (.greengate-audit-waivers); the working tree's copy is not read for a tag`, then the refusal naming the unwaived id. The tool prints each as one line (longest 219 characters, the pnpm output included) and leaves wrapping to the terminal; the `check with:` command is one unbroken line with a full commit id, so it copies and runs as printed. No fix needed. Nothing was pushed to any real remote.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=5bad93d56ac6 -->
