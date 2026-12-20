---
status: active
branch: prog/follow-ups/f295-greengate-maintenance-tag-reruns-suites
repos: [greengate]
adrs: [ADR-0041, ADR-0087, ADR-0094]
ticket: decisions:follow-ups/f295-greengate-maintenance-tag-reruns-suites
plan-id: p-01MAA8T1BEBW8YKPM49HTX443C
---
# Maintenance tag reuses main's evidence

## Review panel

👉 **Decide:** decided-by agent (ADR-0080): the signed note alone is the evidence for a Maintenance tag (ADR-0087), and a consumer without `ATTEST_SIGNING_KEY` can no longer tag from these templates until it adds the key.
📍 greengate · 1 phase · next: push. Panel: backend, lang:rust, platform, tui, unix (sonnet).
**Changed by review:** verification, rollout and message contract added; poll 0 refused; every diagnostic prefixed `evidence:`.
**Verdicts:** 5 approve-with-changes; a JS-snippet merge carried; `adds=contract` added (copied templates and `ci-snippets` names are a contract; tags are refused without a key).

## Goal

In a Maintenance repository built from greengate's CI templates, a `v*` tag
on a tree main signed runs no test step, and a tag on an unsigned tree is
refused (ADR-0094's "release reuses main's evidence", ADR-0041).

## Non-goals

- The `rnd` pull-request path and the red-main labels; the mode snippets.
- Reading the mode in the Rust, Go and Python templates: in `rnd` their tags wait for the signed note only, not for `greensummit/main-tests` as the JS template does (a known difference; a follow-up aligns them).
- A migration path for consumers without `ATTEST_SIGNING_KEY`: their tags are now refused (docs/ci.md and the change note say so).
- Merging the JS inline evidence copy with `main note` (carried; the JS copy also waits on main's status).
- A `greensummit/main-tests` status for `maintenance` (the signed note is the evidence, ADR-0087).

## Code review

- greengate: backend, lang:rust, platform, unix, tui (the tests run the snippets; no user-facing output changes beyond stderr lines)

## Behaviour

JS templates: the `js` job skips every tag; `sign` runs on main in both modes;
`evidence` runs on every tag (`rnd` still waits for `greensummit/main-tests`
first, then 15 min for the note; `maintenance` waits 45 min for the note).
Rust, Go, Python: the suite job skips tags; new `sign` (main, after the suite)
and `evidence` (tag) jobs with blocks `main note` and `main verified`, gate
`ci-main-<lang>`. `greengate ci-snippets` knows the two new names.

## Messages and exit codes

Every refusal and wait line on stderr starts with `evidence:` and carries
what, why and next, each within 80 columns. `gg_main_note`: 0 found, 1 none
after the wait, 2 usage (empty gate or tree, non-numeric wait, a poll below
1), 3 origin's notes unreadable. `gg_main_verified`: 0 verified, 1 not
verified, 2 usage (empty gate). Tests pin each.

## Rollout and rollback

A repository adopts these templates only after `ATTEST_SIGNING_KEY` and the
`ci@main` allowed_signers line exist, and after one green main run: without
them `sign` fails and a tag is refused after the wait. Rollback: revert the
templates; notes already written stay inert. A consumer that copied them
reverts its own copy (docs/ci.md says so).
After release, measured from the `evidence:` lines in tag job logs: false
refusals on a signed tree (roll back on any) and wait timeouts.

## Verification

`cargo test -p greengate --test it ci_` (a tag on a signed tree has no test
step and `gg_main_note` returns 0; on an unsigned tree it returns 1 after the
wait) and `greengate ci-snippets --check`. Further tests pin exit 2 (empty gate or tree,
non-numeric wait, poll 0 or 00), `gg_main_verified` exits 0, 1 and 2, and the
`evidence:` prefix; they pass wait 1 and poll 1, and the 15 and 45 minute
values live only in the templates. A test parses each of the eight templates' `evidence` `timeout-minutes`
and its longest wait (the `rnd` JS leg adds the 30 min status wait before the
15 min note wait) and fails unless the timeout in seconds exceeds it (50 > 45
min today); `evidence` holds a runner
while it waits and the template says the pool needs a second slot. Carried:
progress cadence.

## Phases

- [x] Phase 1 — templates, snippets, tests, docs:
  `templates/ci/forgejo/js.yaml`, `templates/ci/github/js.yaml`,
  `templates/ci/forgejo/rust.yaml`, `templates/ci/github/rust.yaml`,
  `templates/ci/forgejo/go.yaml`, `templates/ci/github/go.yaml`,
  `templates/ci/forgejo/python.yaml`, `templates/ci/github/python.yaml`,
  `crates/greengate-runtime/src/ci_snippets.rs`,
  `crates/greengate-runtime/templates/ci-snippets/main-note.txt`,
  `crates/greengate-runtime/templates/ci-snippets/main-verified.txt`,
  `crates/greengate/tests/it/ci_templates.rs`, `docs/ci.md`,
  `changes/f295-maintenance-tag-reuses-evidence.md`
<!-- panel: repos=greengate adds=contract -->
