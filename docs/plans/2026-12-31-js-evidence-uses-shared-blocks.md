---
status: done
branch: prog/follow-ups/f481-greengate-js-evidence-uses-shared-blocks
repos: [greengate]
adrs: [ADR-0041, ADR-0087, ADR-0094]
ticket: decisions:follow-ups/f481-greengate-js-evidence-uses-shared-blocks
---
# JS evidence uses the shared blocks

## Picture

```
 before: rust go python --> main note + main verified
         js              --> release evidence + signed-note shell + verified gate
 after:  rust go python js --> main note + main verified   (one copy, 8 templates)
```

## Goal

The JS `evidence` job (forgejo and github `js.yaml`) is built from the shared
`main note` and `main verified` blocks, the inline copy is gone, and all four
languages wait for the same evidence in every mode.

## Decision (decided-by: agent, ADR-0080)

`rnd` in JS stops waiting for the `greensummit/main-tests` status. The `sign`
job signs `ci-main-js` only after the `js` job passed on main, so the signed
note, verified by greensummit against `allowed_signers`, already proves what
the status did, and the status alone was never evidence (ADR-0087). Rust, Go
and Python already wait on the note alone; keeping the wait would keep a second
code path, a second shell copy and a 30-minute wait that decides nothing. JS
`evidence` then needs no `mode` and no `statuses: read`.

## Steps

1. Both `js.yaml` templates: replace the `evidence` job by the Python one with
   gate `ci-main-js`, 45 minute wait, same runner and container.
2. Remove the snippets `release evidence` and `verified gate` (files and table
   entries, 13 names become 11); docs/ci.md and a `changes/` fragment say so.
3. Tests: delete the tests of the removed shell; every language's `evidence`
   job is checked by the per-language wiring test; `main note` and `main
   verified` are asserted byte-identical in all eight templates and the JS copy
   is run against the same note stub; `longest_wait` drops the status leg.

## Verification

Observed: `cargo test -p greengate --test it ci_` ok, `cargo test -p
greengate-runtime` ok, clippy clean (pre-commit), the whole `it` suite ok (1149
tests) before the last test edits.

## Code review

backend, lang:rust
