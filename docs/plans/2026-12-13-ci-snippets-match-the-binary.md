---
status: active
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

- [ ] Phase 1 — snippets as files, held equal to the templates:
  `crates/greengate-runtime/templates/ci-snippets/project-mode.sh`,
  `crates/greengate-runtime/templates/ci-snippets/pull-request-mode.sh`,
  `crates/greengate-runtime/templates/ci-snippets/red-main-labels.sh`,
  `crates/greengate-runtime/templates/ci-snippets/release-evidence.sh`,
  `crates/greengate-runtime/templates/ci-snippets/verified-gate.sh`,
  `crates/greengate-runtime/templates/ci-snippets/sign-evidence.sh`,
  `templates/ci/github/js.yaml`, `templates/ci/forgejo/js.yaml`,
  `crates/greengate/tests/it/ci_templates.rs`
- [ ] Phase 2 — the module, the subcommand and the built-in, with every table
  that lists a check name (`downgrade.rs` and the fleet's `downgrades.rs` name
  `pre-commit-agents-md`) checked for the new one:
  `crates/greengate-runtime/src/ci_snippets.rs`,
  `crates/greengate-runtime/src/lib.rs`,
  `crates/greengate-runtime/src/hooks/ci_snippets_drift.rs`,
  `crates/greengate-runtime/src/hooks/mod.rs`,
  `crates/greengate-runtime/src/registry.rs`, `crates/greengate/src/main.rs`,
  `crates/greengate/tests/it/ci_snippets.rs`, `crates/greengate/tests/it/main.rs`
- [ ] Phase 3 — documentation (the exit-code table included) and release note:
  `docs/ci.md`, `docs/checks.md`, `changes/ci-snippets-match-the-binary.md`,
  `AGENTS.md`
- [ ] Phase 4 — ticket-vision takes the bodies (its own PR, with a pointer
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
- 2026-12-13 — Review: the consumer's sentence moves to an environment
  variable instead of out of the block, so no rewrite deletes a consumer's
  lines (backend 2). No `--strict` (unix 4): the warning and the count protect
  the same reader without a second public flag.

## Verification

- Phase 1: `cargo test -p greengate --test it ci_templates`. One test scans
  both templates for every `# >>> greengate` marker and asserts the set of
  names equals the six known names. One compares each snippet file, with
  `{forge_dir}` substituted per forge, with both templates. One changes a byte
  of a copy of `verified-gate.sh` and asserts the comparison reports it.
  Observed:
- Phase 2: `cargo test -p greengate --test it ci_snippets`, with fixtures for
  tabs, CRLF, blank lines, a file with no trailing newline, a partly staged
  file under `greengate.fix true`, an unknown name, and `--help` naming the
  four exit codes. Observed:
- Phase 2: the built binary in a scratch repository holding ticket-vision's
  current `ci.yaml` and `release.yaml`: `ci-snippets --check` exits 1 naming
  `pull-request mode` at its marker line; `ci-snippets` exits 0 with one
  `rewrote` line; `--check` again exits 0 with `6 block(s) in 2 file(s)`. A
  file with an opening marker only exits 3 and is unchanged. A repository with
  no workflows exits 0 with `no marked block`. Observed:
- Phase 2: `greengate run pre-commit-ci-snippets` in that scratch repository
  before the rewrite warns naming the block and exits 0. Observed:
- Phase 4: in the ticket-vision worktree, the built binary's
  `ci-snippets --check` exits 0 with `7 block(s) in 2 file(s)` (four in
  `ci.yaml`, three in `release.yaml`); `git diff` touches only the
  `pull-request mode` sentence and its `env:`, the `sign evidence` markers,
  the `docs/ci.md` comment and the header comments; `actionlint` on both files
  exits 0. Observed:

## Outcome

<!-- panel: repos=greengate,ticket-vision adds=contract reviewers=backend,lang:rust,platform,tui,unix,architect,po body-sha=6adbfef28b61 -->
