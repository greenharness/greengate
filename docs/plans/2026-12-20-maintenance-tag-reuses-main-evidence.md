---
status: active
branch: prog/follow-ups/f295-greengate-maintenance-tag-reruns-suites
repos: [greengate]
adrs: [ADR-0041, ADR-0087, ADR-0094]
ticket: decisions:follow-ups/f295-greengate-maintenance-tag-reruns-suites
---
# Maintenance tag reuses main's evidence

## Goal

In a Maintenance repository built from greengate's CI templates, a `v*` tag
on a tree main signed runs no test step, and a tag on an unsigned tree is
refused (ADR-0094's "release reuses main's evidence", ADR-0041).

## Non-goals

- The `rnd` pull-request path and the red-main labels; the mode snippets.
- Reading the mode in the Rust, Go and Python templates (a release needs it in neither mode).
- A `greensummit/main-tests` status for `maintenance` (the signed note is the evidence, ADR-0087).

## Code review

- greengate: none — templates, snippet text and tests; the tests run the snippets.

## Behaviour

JS templates: the `js` job skips every tag; `sign` runs on main in both modes;
`evidence` runs on every tag (`rnd` still waits for `greensummit/main-tests`
first, then 15 min for the note; `maintenance` waits 45 min for the note).
Rust, Go, Python: the suite job skips tags; new `sign` (main, after the suite)
and `evidence` (tag) jobs with blocks `main note` and `main verified`, gate
`ci-main-<lang>`. `greengate ci-snippets` knows the two new names.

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
