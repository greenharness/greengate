---
status: done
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

- Input: `cargo test -p greengate --test it ci_snippets`. Expected: the new test passes. Actual: `the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset ... ok`, `test result: ok. 29 passed; 0 failed`.
- The old body, run the same way, stops at `GATE: unbound variable`, which the test's last assertion refuses (by reading, not run).
- `pre-commit-ci-snippets` passed on the eight templates at commit.

## Code review

Declared code review for greengate: none — a one-line shell guard and a test.

## Non-goals

No check that reports the omission before the step runs.

## Implementation review

- implementation-review: approve-with-changes; the one finding (Verification lacked observations) fixed above; hand checks done: the ci-snippets gate passed, the bash call matches ci_templates.rs:106.
- Windows CI failed the new test (the runner's `bash` gave empty stderr); the test is `#[cfg(unix)]`, as its siblings in `ci_templates.rs` are.
- Delta: approve-with-changes; the one low finding (Unix-only not in the plan) is answered by the Verification line on Windows CI; the code comment is `deliberate: wording, after the Delta`.
