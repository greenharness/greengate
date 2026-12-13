---
status: done
branch: prog/follow-ups/f197-greengate-templates-pin-actions
repos: [greengate]
ticket: decisions:follow-ups/f197-greengate-templates-pin-actions
adrs: []
plan-id: p-01M9QFRFAC22Q4QNJHQX7JQC5J
---
# The CI templates pin every action by sha

## Review panel

👉 **Decide:** none — approve if pinning every template action to its current tag's sha, with a shape test, is the whole fix.
📍 greengate · 2 phases · 1 release · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet); codex: not run (drive session).
**Changed by review:** key-anchored `uses:` matcher with floors; `docs/ci.md` scanned; ls-remote per host in the PR.
**Verdicts:** round 1 5 approve-with-changes; round 2 3 approve, 2 approve-with-changes; 3 carried; words 537 → 719 (×1.34, review-driven); remove 0, merge 0.
📄 Full reviews: below, `## Full reviews (reference)`.

## Picture

none: eight ref strings and one test that reads them, nothing to draw.

## Goal

The CI templates under `templates/ci/{github,forgejo}/*.yaml` name every
action by a moving tag (`actions/checkout@v4`, `actions/cache/restore@v4`,
`greenharness/greensummit@v2`, …), except the two greensummit lines the rnd
release already pins. A repository that copies a template runs whatever the
tag points at the day CI runs. After this change every `uses:` line in the
templates names a commit sha with its exact tag as a comment, as greengate's
own sign steps and homelab's workflows already do, and a test refuses a
template line that does not.

## Non-goals

- No major-version bump: each action keeps the major the template uses
  today (checkout, cache and setup-node v4; setup-go and setup-python v5;
  greensummit v2). The pin is the newest release inside that major.
- greengate's own `.github/workflows/*.yaml` stay as they are: the ticket
  is the templates a repository copies.
- No Renovate or Dependabot config: the templates are copied, not
  depended on, so a bump is a greengate commit.
- `pnpm/action-setup`, named in the ticket, is not in any template on
  `origin/main` (the JS template installs with `npm ci`), so there is
  nothing to pin.
- `go install …/govulncheck@latest` in both `go.yaml` is a tool, not an
  action; it stays, filed as a follow-up.
- Repositories that already copied a template keep their tags; only new
  copies get the pins. Rollback is a revert.

## Code review

- greengate: platform, lang:rust (backend, unix, tui left out: no runtime code, flag, exit code or output changes; the diff is workflow refs and one test)

## Behaviour

Every `uses:` line in the eight templates reads
`uses: <action>@<40 hex> # vX.Y.Z`. The shas, read with `git ls-remote
--tags` on 2026-12-13 (lightweight tags, so each is the commit; the
`code.forgejo.org` mirrors give the same sha for the same tag):

| Action | Tag | Sha |
|---|---|---|
| actions/checkout | v4.4.0 | `11d5960a326750d5838078e36cf38b85af677262` |
| actions/cache (restore, save) | v4.3.0 | `0057852bfaa89a56745cba8c7296529d2fc39830` |
| actions/setup-node | v4.4.0 | `49933ea5288caeca8642d1e84afbd3f7d6820020` |
| actions/setup-go | v5.6.0 | `40f1582b2485089dde7abd97c1529aa768e1baff` |
| actions/setup-python | v5.6.0 | `a26af69be951a213d495a4c3e4e4022e16d87065` |
| greenharness/greensummit (and `/sign`) | v2.0.0 | `9a54c1db68fc641e123f91fbb98a715bba5474ab` |

The Forgejo templates keep their `https://code.forgejo.org/…` and
`https://github.com/…` prefixes; only the ref changes. The two greensummit
snippets in `docs/ci.md` get the same pin, so the docs teach what the
templates do, and the new test reads them too.

## Phases

- [x] Phase 1 — pin and test: `templates/ci/github/go.yaml`, `templates/ci/github/js.yaml`, `templates/ci/github/python.yaml`, `templates/ci/github/rust.yaml`, `templates/ci/forgejo/go.yaml`, `templates/ci/forgejo/js.yaml`, `templates/ci/forgejo/python.yaml`, `templates/ci/forgejo/rust.yaml`, `docs/ci.md`, `crates/greengate/tests/it/ci_templates.rs`, `changes/templates-pin-actions.md`
  - Rewrite each `uses:` ref by the table above.
  - New test `every_template_action_is_pinned_by_sha` in
    `ci_templates.rs`: reads every `templates/ci/*/*.yaml` (asserting at
    least 8 files) and `docs/ci.md`. An action line is one whose
    `trim_start()` starts with `uses:` or `- uses:` (a substring match
    would hit `statuses: write`); optional quotes are stripped, `./` and
    `docker://` refs skipped, and at least 30 lines must be scanned. The
    ref after `@` must be 40 lowercase hex, then ` # vX.Y.Z`, the exact
    tag. Parsed by hand, no new dependency. It collects every offender
    and fails once, one `path:line: <line>` each, then the expected form
    and `git ls-remote --tags <action url> 'refs/tags/vX.Y.Z'`.
  - Changelog fragment: the templates pin every action by sha.
- [x] Phase 2 — release: `CHANGELOG.md`, `Cargo.toml`, `Cargo.lock`, `greenharness.toml`; greengate's next patch release carries the fragment (`tag-release`), unless a sibling ticket's release already in flight carries it (`greenbelay board --repo greengate` first); either way the PR names the version whose `CHANGELOG.md` carries the fragment.

## Verification

(a) The new test passes on this tree, and run against `origin/main`'s
templates before the pins it fails, listing `actions/checkout@v4` among
others. (b) `cargo test
-p greengate --test it ci_templates` passes whole: the existing tests read
the marked snippets and the `greensummit@<sha> # v2.0.0` evidence line,
which do not change. (c) `actionlint` on the eight templates reports nothing new against
`origin/main`; the PR says whether it ran. (d) `git ls-remote` of each
action, on the host its template names (`code.forgejo.org` for checkout
and cache in the Forgejo templates, `github.com` otherwise), shows the
tag at the pinned sha; the outputs go in the PR body, since the test
checks the shape, not that a sha belongs to its tag. (e) `grep -rE
'uses:.*@v[0-9]+\s*$' templates/ci docs/ci.md` finds nothing.

Observed (2026-12-13, tree 4f07783aa689):
- (a) On `origin/main`'s templates the new test fails: 44 offenders, from `templates/ci/github/go.yaml:18: - uses: actions/checkout@v4` to `docs/ci.md:475`, no `statuses:` line among them. On this tree it passes.
- (b) `cargo test -p greengate --test it ci_templates`: 11 passed (the two new tests included).
- (c) actionlint 1.x ran on all eight: GitHub templates 0 findings before and after; Forgejo templates the same count before and after (20, 64, 20, 20), all the pre-existing `docker` runner label and the `https://` action form actionlint does not parse.
- (d) `git ls-remote --tags`: `code.forgejo.org/actions/checkout` v4.4.0 and `github.com/actions/checkout` v4.4.0 → `11d5960a…`; both hosts' `actions/cache` v4.3.0 → `0057852b…`; setup-node v4.4.0 → `49933ea5…`; setup-go v5.6.0 → `40f1582b…`; setup-python v5.6.0 → `a26af69b…`; greensummit v2.0.0 → `9a54c1db…`. Full lines in the PR body.
- (e) `grep -rnE 'uses:' templates/ci docs/ci.md | grep -v statuses: | grep -vE '@[0-9a-f]{40} # v[0-9]+\.[0-9]+\.[0-9]+$'` prints nothing (exit 1).
- `pre-commit-clippy` was deferred to CI both times (host busy, 13 waiting); CI runs it.

Released (2026-12-13): greengate 6.18.0 (greengate#721, tag `v6.18.0` on `c5f07bef`), with f168, f185 and f196's fragments; minor because f185 adds a feature. Release run 49108352346 green in every job; crates.io, npm (`latest`) and the GitHub release (14 assets) carry 6.18.0.

## Implementation review

- implementation-review (opus): approve-with-changes (56k, 49 s). AGENTS.md restored (an older generator had rewritten it); short names renamed; Phase 1 and results recorded here. Delta: approve-with-changes (54k, 33 s), its two remaining items are this commit.
- lang:rust (sonnet): approve-with-changes (34k, 15 s). Files sorted, `owner/repo` required, one `unquote`, no Vec, floors commented. Delta: approve (34k, 11 s); deliberate: the `parts` counter inside `all` stays (it short-circuits correctly, and the low was optional).
- platform (sonnet): approve (39k, 15 s). Deliberate: the floating `go-version: stable` and `node-version: lts/*` are toolchains, not actions, outside this ticket; filed with the govulncheck follow-up.

## Full reviews (reference)

- backend (sonnet): r1 approve-with-changes (22k, 24 s): 1 shape-only test, ls-remote in PR (accepted); 2 scan docs/ci.md (accepted); 3 record actionlint (accepted); 4 release names version (accepted); 5 bump cadence (rejected: no process asked; a bump is a greengate commit). r2 approve (26k, 10 s).
- lang:rust (sonnet): r1 approve-with-changes (23k, 26 s): matcher on the key, hand-parsed; docs scanned; glob ≥8 files; red before green; ls-remote both hosts; board before tagging (all accepted). r2 approve (26k, 8 s).
- platform (sonnet): r1 approve-with-changes (22k, 25 s): high, substring match hits `statuses:` (accepted); bare-tag grep (accepted); ls-remote per host (accepted); govulncheck non-goal, already-copied repos (accepted). r2 approve (26k, 11 s).
- tui (sonnet): r1 approve-with-changes (15k, 14 s): all offenders with the fix command; matcher; exact tag (accepted); unwrapped docs (rejected: already single fenced lines). r2 approve-with-changes (19k, 10 s), carried into implementation: ls-remote hint uses owner/repo for sub-path actions; (e) grep without `\s`.
- unix (sonnet): r1 approve-with-changes (15k, 16 s): quotes, ./ and docker:// (accepted); real Forgejo run (rejected: homelab's Forgejo workflows already run greensummit by sha); docs scanned (accepted). r2 approve-with-changes (18k, 13 s), carried: (e) grep portable, exit 1 is the pass.
- codex: not run (drive session).

<!-- panel: repos=greengate reviewers=backend,lang:rust,platform,tui,unix body-sha=98df9ae31d83 -->
