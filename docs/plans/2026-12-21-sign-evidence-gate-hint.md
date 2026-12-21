---
status: active
branch: prog/follow-ups/f80-greengate-ci-gate-unbound-hint
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f80-greengate-ci-gate-unbound-hint
---
# A sign evidence step without GATE names the variable

## Goal

A copied `sign evidence` step that omits `GATE:` stops with a message naming the missing `GATE` env var and the expected value `ci-main-<family>`, not `GATE: unbound variable`.

## Phase 1

- Add a first line to the `sign evidence` snippet body: `: "${GATE:?set GATE: ci-main-<family> (rust, go, python or js) in this step's env}"`.
- Copy it into the eight marked blocks under `templates/ci/{github,forgejo}/`.
- A `ci_snippets` test runs the block under `bash` with `GATE` unset and asserts the message.

## Verification

`cargo test -p greengate --test it ci_snippets` passes, the new test included.

## Code review

Declared code review for greengate: none — a one-line shell guard and a test.

## Non-goals

No check that reports the omission before the step runs.
