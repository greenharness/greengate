---
status: active
plan-id: p-01M8S8X0R7RFTTB371WNBKXHQS
branch: prog/drive-only/t18-changelog-fragments
repos: [greengate, skills, relais]
adrs: []
ticket: relais:drive-only/t18-changelog-fragments
---
# Changelog fragments per PR

## Review panel
none — approve if a fragment per PR plus a `collect` at release removes the CHANGELOG.md conflict without a per-repository gate.
📍 amont, skills, relais · 3 phases · 2 releases · next: Phase 1, the amont verb. Panel: backend, lang:rust, tui, unix, architect, po (sonnet).
**Changed by review:** exit codes and crash-safe write order; placeholder refused, `--format=` git parse; relais check at warn, Outcome measure and rollback.
**Verdicts:** round 2: 6 approve-with-changes, 0 rework; 19 medium or low carried into implementation; words 849 → 1197 (×1.41, high fixes only); remove 0, merge 0. Codex: not installed.
📄 Full reviews: [2026-12-01-changelog-fragments-per-pr.reviews.md](2026-12-01-changelog-fragments-per-pr.reviews.md)

## Picture

```
PR a --> changes/a.md --+
PR b --> changes/b.md --+-- merge, any order
                        |   (no CHANGELOG.md edit)
                        v
release: amont changelog collect 6.3.0
  CHANGELOG.md: ## v6.3.0 holds a, b
  changes/: empty
check: refuses edits under ## Unreleased
```

The picture shows two PRs each adding a fragment, merging in any order, then
one collect at release.

## Goal

A PR records its release note as a new file under `changes/`, never as an edit to `CHANGELOG.md`, so sibling PRs and a release stop conflicting there (relais drive-only t16: 24 of 26 conflicts in one drive). `amont changelog collect <version>` turns the fragments into the `## v<version>` section at release time. amont owns the collector; skills teach it; relais is the first adopter.

## Non-goals

- No change to `amont land`, the release workflows' `## vX` check, or the other fleet repositories' `## Unreleased` habit (they adopt later, one PR each).
- No fragment-required gate: a PR with no user-visible change writes none.
- `docs/shared-state.md` and the map Decisions lines conflicts are t19.

## Code review
- amont: backend, lang:rust, unix (tui left out: three plain verbs, no screen)
- skills: none — markdown skill text only
- relais: none — a moved changelog, a fragment file and the ticket's closure; no code

## Behaviour

`changes/` sits at the repository root. A fragment is `changes/<slug>.md`: plain markdown, the paragraph(s) that would have gone under `## Unreleased`, no front matter. Files that are not `*.md`, and `changes/README.md`, are ignored.

`amont changelog new [<slug>]` creates `changes/<slug>.md` holding a one-line HTML-comment placeholder, prints the path on stdout (and "edit this file" on stderr), exits 0. The slug defaults to the branch name with each character outside `[A-Za-z0-9._-]` turned into `-` and leading `-` and `.` stripped; a detached HEAD, `main` or an empty result needs an explicit slug. A slug must match `^[A-Za-z0-9][A-Za-z0-9._-]*$` and not be `README`: else exit 2. An existing file: exit 1, never overwritten.

`amont changelog collect <version> [--dry-run]` (`1.2.3` or `v1.2.3`; it must match `^v?[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$`, else exit 2):
- exit 1 and nothing written when `CHANGELOG.md` lacks `## Unreleased`, already has `## v<version>`, `changes/` has no fragment, or a fragment is empty. Empty means blank once HTML comments are stripped, so an untouched placeholder is refused by name;
- orders fragments by the first-parent commit of `HEAD` that first added each file (`git log --first-parent -m --diff-filter=A --name-only -z --format= --reverse -- changes`, `LC_ALL=C`, through `git.rs`), earliest first, a tie or an uncommitted file by name, uncommitted last;
- puts `## v<version>` right after the `## Unreleased` heading, then any text that was under Unreleased (the transition), then each fragment trimmed, blank-line separated; `## Unreleased` stays, empty. One `unreleased_section` function, shared with `check`, ends the section at the next `## ` line outside a code fence or at EOF, and keeps the file's line endings;
- writes `CHANGELOG.md` through a temp file and rename, and only then deletes the fragments (and an empty `changes/`), so an interrupt leaves the old file or the new one; a failed delete exits 1 naming the leftovers, to remove by hand since a rerun refuses on the heading;
- prints one stdout line per fragment and a last line naming the next command (`git add CHANGELOG.md changes`). `--dry-run` prints the same and writes nothing. It stages and commits nothing.

`amont changelog check [--base <ref>]` (default: the merge-base of `HEAD` with `origin/main`, else `main`): exit 1, naming the file and `amont changelog new`, when the `## Unreleased` section of the working `CHANGELOG.md` differs from the base's and is not empty (emptying is what `collect` does); an empty or placeholder-only fragment also exits 1. No `CHANGELOG.md`: exit 0. A base without it is compared as empty. A base ref that does not resolve, a git failure or an I/O error: exit 1 naming `--base`.

Every refusal on stderr says what, why and the next command. Exit codes: 0 done, 1 refused or failed, 2 usage (no or unknown subcommand or flag, bad slug or version); `--help` is exit 0 on stdout. Plain text, no colour, no prompts; EPIPE on stdout ends quietly. No new dependency, MSRV 1.74.

`changes/` is out of every test gate's inputs: amont's `cargo-test` scope is `.rs`, `Cargo.*`, toolchain files, and relais's lists `*.rs,*.toml,Cargo.lock,*.ts,*.json,claude-plugin/**/*.md,crates/**/*.md`; none matches `changes/*.md`. A test pins it for amont's built-in scope; Verification shows relais's.

skills: `tag-release` runs `amont changelog collect <version>` and commits the result before the tag (after checking `amont --version` is at least 6.3.1, else it stops and names the upgrade; a repository with no `changes/` keeps its manual `CHANGELOG.md` step); worktree-task F1 says a `CHANGELOG.md` conflict means a fragment was missed, and F8 and the plan template name `amont changelog new` for a user-visible change.

relais: `CHANGELOG.md`'s `## Unreleased` is empty at v0.99.0, so nothing moves; a fragment records this PR's own note; `greengate.conf` gets a `warn` pre-push `changelog` check running `amont changelog check`, because a host with amont below 6.3.1 would fail on the unknown verb (raise to `block` once amont 6.3.1 is installed on every host that pushes to relais; record the date in the Outcome); the ticket closes.

## Phases
- [x] Phase 1 — amont: `crates/greengate-runtime/src/changelog.rs`, `crates/greengate-runtime/src/lib.rs`, `crates/greengate/src/main.rs`, `crates/greengate/tests/it/changelog.rs`, `crates/greengate/tests/it/main.rs`, `docs/index.md`, `CHANGELOG.md` (the v6.3.0 note by hand: `tag-release` learns `collect` only in Phase 2), `Cargo.toml`, `greenharness.toml`; release v6.3.1 by `tag-release` (v6.3.0 was tagged but never published; see the Decision log)
- [ ] Phase 2 (starts once v6.3.1 is installed) — skills: `parts/gate/skills/tag-release/SKILL.md`, `parts/workflow/skills/worktree-task/SKILL.md`, `parts/workflow/skills/worktree-task/plan-template.md`
- [ ] Phase 3 — relais: `changes/changelog-fragments.md`, `greengate.conf`, `docs/programmes/drive-only/t18-changelog-fragments.md`, `docs/programmes/drive-only/map.md`

## Decision log
- 2026-12-02 — the v6.3.0 release run refused at its guard: Phase 1 bumped `Cargo.toml` but not `greenharness.toml` `[extension] version`. The guard compares three files against the tag: `Cargo.toml` `[workspace.package] version`, `greenharness.toml` `[extension] version`, and a `## v<version>` heading in `CHANGELOG.md`. The tag stays unpublished and is never moved; v6.3.1 carries the content.
- 2026-12-01 — verb named `changelog` with `new|collect|check`, as t18 says; ordering by first-parent introduction, because a PR branch's own commit dates do not give merge order. `collect` folds in existing `## Unreleased` text so a repository mid-transition loses nothing.
- 2026-12-01 — `check` is a command, not a built-in hook, in this ticket: relais wires it through `greengate.conf`; making it a registry check is a later ticket.
- 2026-12-01 — `changelog new` on a branch containing `/` replaces each `/` with `-` (leading `-` and `.` dropped), because the branch name is the only slug source and `/` cannot be in a file name; tested with `feat/my-thing`.

## Verification
- Phase 1 (observed 2026-12-01: `greengate-runtime` changelog unit tests 14 passed; `greengate --test it changelog` 14 passed; clippy `-D warnings` clean): unit and integration tests on a temp git repo: two merges of branches each adding a fragment, in both orders, then `collect` → both entries under `## vX` in merge order, `changes/` gone, `check` exits 0 after and 1 after a hand edit of Unreleased.
- Phase 1, release v6.3.1: pending until the tag's run. Expected: the release run's guard finds 6.3.1 in `Cargo.toml`, in `greenharness.toml` `[extension] version` and as `## v6.3.1` in `CHANGELOG.md`, and publishes. Actual: recorded in a docs commit after the run's `conclusion` is read (due before Phase 2 starts). The drift guard itself is follow-up f33, due 2026-12-16.
- Phase 2: a `tag-release` dry run in a temp repo with one fragment: `CHANGELOG.md` has `## vX` with it, `changes/` is gone, the release commit precedes the tag.
- Phase 3: in relais, two sibling branches each add `changes/*.md`, merge both in either order without a rebase; `amont changelog collect` yields a section the release workflow's awk accepts; `amont list --pushed` on a notes-only change does not list `cargo-test`.

## Implementation review
- Round 1 (implementation-review, backend, lang:rust, unix): approve-with-changes. Fixed: a failed `git log` exits 1, unreadable or non-UTF-8 entries error, a heading line outside a fence is refused, `collect` finishes a leftover run, `--help` and `--` work after the verb, boolean flag became an enum, names spelled out, closed-pipe test exercises EPIPE.
- Delta 2 (tree 33574d41): implementation-review approve-with-changes, lang:rust approve, unix approve, backend approve-with-changes; every earlier finding resolved, all 40 candidates fine. Carried, deliberate: the integration tests do not pin the section-scoped rerun (a fixture with `## v1.1.0` present and the note only under an older release), nor `check --` and the dry-run rerun wording; the unit test `a_section_is_found_by_its_own_heading` covers `section_of`. A further test change would force a third review pass, which F4b does not allow. Observed: unit 14, integration 14, clippy clean.
- Delta 3 (tree 959316e1): the push rehearsal failed `names::old_data_names_are_read_only_by_the_migration`, which counts `amont-tmp` as a legacy data name. The temp extension became `md.tmp-<pid>` (one token, `write_atomic`). implementation-review, backend, lang:rust, unix: approve. The names tests passed (6), the changelog tests passed (14) on the same token before this commit. Recorded: the full rehearsal is the land's own gate.
- Departures from the Behaviour text, as built: the next-command line goes to stderr; no `LC_ALL=C` (git.rs does not set it, and `-z --format=` output is locale-free); the docs page is `docs/coding-flow.md`, not `docs/index.md`; a reused slug ranks by its last sighting; a rerun after a cut-off `collect` (the `## v<version>` section already holds every note) removes the leftover fragments instead of refusing, judged against that section only.

## Outcome
A driver merges sibling relais PRs with no `CHANGELOG.md` conflict, and each release is built by `amont changelog collect`. Baseline (t16): 24 of 37 main-into-branch events conflicted in `CHANGELOG.md`. Measure over the next relais drive and release: conflicts on `CHANGELOG.md` or `changes/` (target 0) and the release workflow passing on a `collect` release. Roll back (revert the `greengate.conf` check and the `tag-release` step) if a conflict recurs from a fragment PR or a `collect` release fails the `## vX` check.

<!-- panel: repos=amont,skills,relais adds=cli,contract reviewers=backend,lang:rust,tui,unix,architect,po body-sha=164aa616b72c -->
