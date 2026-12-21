---
status: approved
branch: prog/follow-ups/f346-greengate-templates-marked-blocks
repos: [greengate]
ticket: decisions:follow-ups/f346-greengate-templates-marked-blocks
adrs: [ADR-0080]
---
# `sign evidence` is marked in every CI family, with no hard-coded gate

## Goal

A repository that copies the rust, go or python template can have its
`sign evidence` block checked by `greengate ci-snippets`, and the block names no
gate: the gate comes from the template's family through a `GATE` env var.

## Findings

- rust, go and python already carry `main note` and `main verified` (marked,
  known). They gained a `sign` job in f295 whose body is the js `sign evidence`
  body with the gate spelled `ci-main-<lang>`, unmarked.
- `project mode`, `pull-request mode`, `red-main labels`, `release evidence`,
  `verified gate` belong to the js template's `mode` job and its rnd release;
  the other families have no `mode` job and a different release (`evidence`
  job built from `main note`/`main verified`). Reason they stay unmarked,
  2026-12-21: there is no such code in those templates to copy.

## Steps

1. `sign-evidence.txt` uses `$GATE` for the gate; each template's step sets
   `GATE: ci-main-<family>` in its `env:` outside the block.
2. Mark `sign evidence` in rust, go, python (both forges).
3. Tests: the neutral set gains `sign evidence`; the snippet-equals-template
   test covers it for all four families.
4. changes/ note (minor-free patch); docs/ci.md names the family set.

## Verification

`cargo test -p greengate --test it ci_` (69 passed): the `sign evidence` block of rust, go and python equals `sign-evidence.txt` (`{forge_dir}` filled) on both forges, and each family marks exactly its names. `cargo test -p greengate-runtime ci_snippets` (9 passed). The full workspace run exceeded the 20-minute tool limit and was not completed; the pre-commit and pre-push gates run the rest.
