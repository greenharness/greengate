---
status: done
branch: prog/follow-ups/f207-ticket-vision-vendored-ci-snippets
repos: [greengate, ticket-vision]
adrs: []
ticket: decisions:follow-ups/f207-ticket-vision-vendored-ci-snippets
plan-id: p-01M9R8EF89HC76VV5ZV71K1V3P
---
# CI snippets match the installed greengate

## Review panel

👉 **Decide:** none — approve if a warn-by-default check plus `ci-snippets --check` is enough until a release lets ticket-vision block.
📍 greengate, ticket-vision · 4 phases · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix, architect, po (sonnet); codex: not run (drive session).
**Changed by review:** the consumer's sentence moved to `DEFERRED_TO_MAIN` instead of out of the block; atomic rewrite, exit 3, `--root`; unknown names warned and counted.
**Verdicts:** round 1 5 approve-with-changes; round 2 7 approve-with-changes; 19 carried; words 1153 → 1684 (×1.46, review-driven); remove 1, merge 0.
📄 Full reviews: [2026-12-13-ci-snippets-match-the-binary.reviews.md](2026-12-13-ci-snippets-match-the-binary.reviews.md)

## Picture

```
 templates/ci/{github,forgejo}/js.yaml
   # >>> greengate <name> (keep every copy identical)
   <body>
   # <<< greengate <name>
        |  a test holds the two equal
        v
 crates/greengate-runtime/templates/ci-snippets/<slug>.sh
        |  include_str!
        v
 greengate binary
   |- ci-snippets --check --> exit 1: <file>:<line>: <name> differs
   |- ci-snippets ----------> rewrites the body in place
   `- pre-commit-ci-snippets (warn; rewrites under greengate.fix)
        ^
        |  reads, compares the dedented body
 a consumer's .forgejo/workflows/*.yaml, .github/workflows/*.yaml
   # >>> greengate <name> (keep every copy identical)
   <copied body>
   # <<< greengate <name>
```

The picture shows where a snippet's text comes from (the templates, through
files embedded in the binary) and the three ways the binary compares it with
the copies in a consumer's workflows.

## Goal

A repository that copies greengate's marked CI snippets into its own
workflows learns from its installed greengate when a copy differs. Today
ticket-vision re-syncs five blocks by hand after a greengate release, and
nothing reports a difference. After this change `greengate ci-snippets --check`
fails on a differing block, `greengate ci-snippets` rewrites it, and a
pre-commit check warns, as `pre-commit-agents-md` does for `AGENTS.md`.
In ticket-vision nothing fails by itself until a greengate release carrying
the check is installed there: until then this plan gives it one sync, done
with the built binary.

## Non-goals

- No generation of whole workflows or jobs: only the body between two markers.
  A job's wrapper (`runs-on`, `needs`, the checkout pin) stays the consumer's.
- No check that the installed greengate is the latest release.
- No greengate release in this plan, and no `severity` line in ticket-vision's
  `greengate.conf`: the check name does not exist in a released greengate yet.
  A follow-up ticket, filed at the close, raises it to `block` there once the
  release is installed.
- The rust, go and python templates gain no marker: they carry none today.
- No `--quiet` and no `--strict`: the run prints at most one line per block,
  and an unknown name is warned and counted (Behaviour).

## Code review

- greengate: backend, lang:rust, unix, platform (tui left out: the output is a few plain line shapes, covered by unix)
- ticket-vision: platform (backend left out: two workflow files, no application code)

## Behaviour

**Markers.** A block opens with a line whose trimmed text is
`# >>> greengate <name> (keep every copy identical)` and closes with
`# <<< greengate <name>`. The body is the lines strictly between, compared
after removing the common indentation of its non-blank lines and the trailing
whitespace of each line, `\r` included. This syntax and the names below are
public: a consumer's files depend on them.

**Known names** (six): `project mode`, `pull-request mode`, `red-main labels`,
`release evidence`, `verified gate`, and a new `sign evidence` (the `run:` body
of the `sign` job's last step). `sign evidence` names the forge's directory:
its snippet holds the placeholder `{forge_dir}`, replaced by the first path
component of the workflow file (`.github` or `.forgejo`).

**Template change.** In both `js.yaml` templates the `pull-request mode` block
keeps its boundaries, and its `deferred to main: …` sentence, which lists the
consumer's own jobs, reads the step's environment:
`echo "deferred to main: ${DEFERRED_TO_MAIN:-every job but this one}"`. The
template's step sets `env: DEFERRED_TO_MAIN` to its own list, outside the
markers. So the body is identical everywhere and a rewrite removes no logic;
a consumer that had edited the sentence in place gets the default text until
it sets the variable, and the release note says so. The comment `(docs/ci.md)`
becomes `(https://greenharness.github.io/greengate/ci.html)`, which resolves
in a copy.

**`greengate ci-snippets [--check] [--root <dir>]`.** It reads `*.yaml` and
`*.yml` directly under `.github/workflows` and `.forgejo/workflows` of the
repository root (the current repository by default; `--root` names another,
and is not `--path` because `agents-md --path` names a file). Paths in its
messages are relative to that root, with `/`. Output carries no colour.

- Without `--check` it validates every file first, then rewrites each
  differing body at the opening marker's indentation, with blank lines written
  empty and the file's line endings kept. Each file is written to a temporary
  file in the same directory, with the original mode, and renamed over the
  original, so an interrupt leaves the old or the new bytes. It prints
  `<file>: rewrote <name>` on stdout per block and exits 0.
- With `--check` it writes nothing. Each differing block prints
  `<file>:<line>: <name> differs from greengate <version>: run greengate ci-snippets`
  on stderr (the line is the opening marker's) and the exit is 1.
- Both end with one stdout line when nothing differs:
  `ci-snippets: <n> block(s) in <m> file(s) match greengate <version>`, where
  `<n>` counts the marked blocks of known name over all files, followed by
  `, <k> unknown, not compared` when `<k>` is not zero.
- No workflow directory, or no marker in any file: exit 0, and stdout says
  `ci-snippets: no marked block`.
- An unknown name prints, on stderr in both modes,
  `warning: <file>:<line>: unknown snippet <name> (this greengate knows: project mode, pull-request mode, red-main labels, release evidence, sign evidence, verified gate; a typo is the usual cause)`.
  It is not a difference: a newer template may carry a name this binary
  predates.
- An opening marker with no closing marker of the same name, or a closing one
  with no opening, prints
  `<file>:<line>: unpaired marker <name>: add the matching marker or remove this line; nothing was written`
  and exits 3, with no file written. A file that is not UTF-8 is skipped with
  a stderr note.
- `--help` and `-h` exit 0 and list `--check`, `--root` and the exit codes:
  0 match or rewritten, 1 differs under `--check`, 2 usage, 3 unpaired marker.
  A usage error (unknown flag, `--root` without a value) exits 2 with the
  usage on stderr, as `agents-md` does.
- `--check` and the rewrite share one comparison, so a rewrite followed by
  `--check` exits 0.

**`pre-commit-ci-snippets`.** A built-in at pre-commit, scope always, not
during a merge, rebase, cherry-pick or revert, severity `warn`, fix `rewrite`.
It reads the working tree's workflow files. Silent pass when no file carries a
marker: the marker test comes first and spawns no git. On a difference it
warns with `<file>:<line>: <name> differs from greengate <version>: set greengate.fix true or run greengate ci-snippets`;
with `greengate.fix true` it rewrites, re-stages and reports `Fixed`, as
`pre-commit-agents-md` does, except for a file with unstaged changes, which it
warns about and leaves alone so that `git add` stages nothing else of the
user's. An unpaired marker warns once and passes. Warn by default because two
machines on two greengate versions would otherwise block each other; a
repository raises it with a `severity` line.

**ticket-vision.** `ci.yaml` and `release.yaml` carry the bodies the new
binary writes. The `mode` step sets `DEFERRED_TO_MAIN` to
`install, typecheck, lint, format check, test, build, smoke`, its sentence
today. The `sign` job's last step gains the `sign evidence` markers. The
`(docs/ci.md)` comment at `ci.yaml:139`, which lies outside any block, is
edited by hand to the URL. The header comments stop naming a greengate
version and say that `greengate ci-snippets`, from the release that ships it,
keeps the marked parts. The PR holds only workflow text, so `git revert`
undoes it.

## Phases

- [x] Phase 1 — snippets as files, held equal to the templates:
  `crates/greengate-runtime/templates/ci-snippets/project-mode.sh`,
  `crates/greengate-runtime/templates/ci-snippets/pull-request-mode.sh`,
  `crates/greengate-runtime/templates/ci-snippets/red-main-labels.sh`,
  `crates/greengate-runtime/templates/ci-snippets/release-evidence.sh`,
  `crates/greengate-runtime/templates/ci-snippets/verified-gate.sh`,
  `crates/greengate-runtime/templates/ci-snippets/sign-evidence.sh`,
  `templates/ci/github/js.yaml`, `templates/ci/forgejo/js.yaml`,
  `crates/greengate/tests/it/ci_templates.rs`
- [x] Phase 2 — the module, the subcommand and the built-in, with every table
  that lists a check name (`downgrade.rs` and the fleet's `downgrades.rs` name
  `pre-commit-agents-md`) checked for the new one:
  `crates/greengate-runtime/src/ci_snippets.rs`,
  `crates/greengate-runtime/src/lib.rs`,
  `crates/greengate-runtime/src/hooks/ci_snippets_drift.rs`,
  `crates/greengate-runtime/src/hooks/mod.rs`,
  `crates/greengate-runtime/src/registry.rs`, `crates/greengate/src/main.rs`,
  `crates/greengate/tests/it/ci_snippets.rs`, `crates/greengate/tests/it/main.rs`
- [x] Phase 3 — documentation (the exit-code table included) and release note:
  `docs/ci.md`, `docs/checks.md`, `changes/ci-snippets-match-the-binary.md`,
  `AGENTS.md`
- [x] Phase 4 — ticket-vision takes the bodies (its own PR, with a pointer
  plan): `.forgejo/workflows/ci.yaml`, `.forgejo/workflows/release.yaml`

## Decision log

- 2026-12-13 — The check lives in greengate, not in a ticket-vision CI step,
  because the ticket asks for equality with the installed greengate and the
  binary is the one place that knows its own templates (the `agents-md`
  pattern). A CI step would need a second pin and network access to GitHub.
- 2026-12-13 — The snippets are files inside the runtime crate, held equal to
  the templates by a test, because `include_str!` cannot reach outside a
  published crate (the hook shim is embedded the same way).
- 2026-12-13 — Severity `warn`, decided by the agent: see Behaviour.
- 2026-12-13 — The snippet files are `<slug>.txt`, not `.sh` as Phase 1 and
  the Picture name them: `pre-commit-shellcheck` refused shebang-less
  fragments, and `red-main-labels` is JavaScript. They were never checked by
  shellcheck while they lived only in YAML.
- 2026-12-13 — Three differences from Behaviour, each a round-2 panel finding
  carried into implementation: the unknown-name warning is one short line per
  block plus one closing line with the known names (tui 3); the
  unpaired-marker text ends `no file was changed` (tui 1); exit 3 also means a
  file that could not be read or written, or no git repository (backend 1,
  unix code review 1). `--root` naming a missing directory, or a value that
  starts with `-`, is a usage error, exit 2.
- 2026-12-13 — `.adr/packs/decisions.pack` and `adr/HEADS.md` change in this
  branch through its first commit, the fleet pack refresh worktree-task asks
  for at start; no phase names them.
- 2026-12-13 — Two tests held the count of pre-commit checks (27, now 28):
  `dispatchers.rs` and the fleet's `tui.rs`. Each was found by a failed
  verification run, not by a search, and both are in this branch.
- 2026-12-13 — Review: the consumer's sentence moves to an environment
  variable instead of out of the block, so no rewrite deletes a consumer's
  lines (backend 2). No `--strict` (unix 4): the warning and the count protect
  the same reader without a second public flag.
- 2026-12-14 — The pull request's `windows` job failed on two `ci_templates`
  tests (482 passed, 2 failed). A CRLF checkout embedded the snippet files
  with carriage returns, so their bytes differed from the template block the
  test reads line by line; and one fixture written with LF never matched the
  CRLF template text. `.gitattributes` now pins
  `crates/greengate-runtime/templates/ci-snippets/*` to LF, as it does the
  hook shims, and that test normalises the template text; no phase names
  `.gitattributes`. The comparison itself already ignored `\r`, so no Windows
  binary was wrong, only build-host dependent. Observed on the final tree:
  `cargo test -p greengate --test it -- ci_` 64 passed on macOS; the Windows
  leg is the pull request's own check.
- 2026-12-14 — The README, `docs/index.md`, `docs/similar-projects.md`,
  `docs/coding-flow.md`, the fleet's `checks.rs` and `docs_counts.rs` change
  only for the count of built-in checks and the new check's row.

## Verification

- Phase 1: `cargo test -p greengate --test it ci_templates`. One test scans
  both templates for every `# >>> greengate` marker and asserts the set of
  names equals the six known names. One compares each snippet file, with
  `{forge_dir}` substituted per forge, with both templates. One changes a byte
  of a copy of `verified-gate.sh` and asserts the comparison reports it.
  Observed: `cargo test -p greengate --test it -- ci_ dispatchers docs_counts` exit 0, 90 passed (the three template tests among them); `cargo test -p greengate-runtime --lib ci_snippets` 9 passed.
- Phase 2: `cargo test -p greengate --test it ci_snippets`, with fixtures for
  tabs, CRLF, blank lines, a file with no trailing newline, a partly staged
  file under `greengate.fix true`, an unknown name, and `--help` naming the
  four exit codes. Observed: the same run, 64 tests under `ci_` after the review fixes, exit 0. The full suite ran twice in relais verification: run-6628862248fa6-848d passed 980 of 981 integration tests (the one failure was the hard-coded count in `dispatchers.rs`, fixed), and run-6628a4808b237-4421 failed on an unused import and the fleet's hard-coded count, both fixed; the push gate runs it again.
- Phase 2: the built binary in a scratch repository holding ticket-vision's
  current `ci.yaml` and `release.yaml`: `ci-snippets --check` exits 1 naming
  `pull-request mode` at its marker line; `ci-snippets` exits 0 with one
  `rewrote` line; `--check` again exits 0 with `6 block(s) in 2 file(s)`. A
  file with an opening marker only exits 3 and is unchanged. A repository with
  no workflows exits 0 with `no marked block`. Observed: as expected on each. `--check`: exit 1, `.forgejo/workflows/ci.yaml:66: pull-request mode differs from greengate 6.19.0: run greengate ci-snippets`. Rewrite: exit 0, `rewrote pull-request mode`, the note about the literal `deferred to main:` sentence, then `ci-snippets: 6 block(s) in 2 file(s) match greengate 6.19.0`; one line differs in the file. `--check` again: exit 0. Opening marker only: exit 3, `ci.yaml:53: unpaired marker project mode: … no file was changed`, file byte-identical. Empty repository: exit 0, `ci-snippets: no marked block`.
- Phase 2: `greengate run pre-commit-ci-snippets` in that scratch repository
  before the rewrite warns naming the block and exits 0. Observed: exit 0, `! .forgejo/workflows/ci.yaml:66: pull-request mode differs from greengate 6.19.0: set greengate.fix true or run greengate ci-snippets`.
- Phase 4: in the ticket-vision worktree, the built binary's
  `ci-snippets --check` exits 0 with `7 block(s) in 2 file(s)` (four in
  `ci.yaml`, three in `release.yaml`); `git diff` touches only the
  `pull-request mode` sentence and its `env:`, the `sign evidence` markers,
  the `docs/ci.md` comment and the header comments; `actionlint` on both files
  exits 0. Observed: `--check` exit 0, `ci-snippets: 7 block(s) in 2 file(s) match greengate 6.19.0`; the diff is `ci.yaml` only, those lines and no other; `release.yaml` needed no change. `actionlint` exits 1 before and after with the same 17 findings (runner labels, Forgejo action URLs, shellcheck notes), none from the change. ticket-vision#64 merged (`aaccc24`): its `mode`, `sign` and build checks and `greensummit/push-gate` read success.

## Implementation review

- implementation-review (opus): approve-with-changes (133k, 268 s). Fixed: write discards behind one `emit` with its reason, `write_outcome` and `marker_error`, the vacuous CRLF assertion, the hook's match line after a warning. Delta and confirmation (67k, 49k): resolved. After the red `windows` check, round 1 on the rebased tree (125k, 160 s) then Delta (52k, 82 s): approve. Fixed: the `.gitattributes` reason, the names `dir` and `compared_file`. Deliberate: `|ctx|` in the registry, as the table's other closures.
- backend (sonnet): approve-with-changes (52k, 27 s), then approve. Fixed: an untracked workflow is left alone, a symlink keeps its link, a stale temp file is retried. Deliberate: no unit test for that retry (pid-named file).
- lang:rust (sonnet): approve-with-changes (48k, 35 s), then approve. Fixed: `Status::Differs { drops_deferred_sentence }`, typed `WorkflowError` and `Exit`, `DirEntry::path()`. Deliberate: the name `UnpairedOrIo` stays, its doc names the no-repository case.
- unix (sonnet): approve-with-changes (47k, 32 s), then approve. Fixed: exit 3 outside a repository, `--root` usage errors with the `./-x` hint, the `.tmp` note in `docs/ci.md`. Deliberate: `no file was changed`.
- platform (sonnet): approve (41k, 18 s) on round 1; its files did not change after. ticket-vision's two seats are recorded in its pointer plan. All four profiles approved again on the rebased tree (16k to 22k, 7 to 9 s each).

## Outcome

Shipped: `greengate ci-snippets [--check] [--root <dir>]`, the built-in
`pre-commit-ci-snippets` (warn, rewrites under `greengate.fix true`), six
embedded snippets held equal to both `js.yaml` templates by tests, the
`DEFERRED_TO_MAIN` form of the `pull-request mode` sentence, the `sign
evidence` block, and ticket-vision synced to them with its dangling
`docs/ci.md` reference fixed.

Not shipped: a release, so no installed greengate has the check yet; and the
`block` severity in ticket-vision that makes a difference fail a commit there.
Both are the follow-up ticket this plan's ticket files.

What surprised: the repository's own gates shaped the change twice
(shellcheck on the fragment files, two hard-coded check counts), and on a
loaded machine each full verification took over an hour.


<!-- panel: repos=greengate,ticket-vision adds=contract reviewers=backend,lang:rust,platform,tui,unix,architect,po body-sha=6adbfef28b61 -->
