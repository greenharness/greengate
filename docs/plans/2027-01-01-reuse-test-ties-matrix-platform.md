---
status: done
branch: prog/follow-ups/f539-greengate-reuse-test-matrix-platform
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f539-greengate-reuse-test-matrix-platform
plan-id: p-01MB7YGYG763K4SHWYGDV5TJFJ
---
# The reuse test ties a matrix leg to its platform

## Review panel
👉 **Decide:** none — approve if a text check of `ci.yaml` is enough.
📍 greengate · 1 phase · 426 words · next: none, done. Panel: backend, lang:rust, tui, unix (sonnet-5-6), codex.
**Changed by review:** distinct failure messages; an edit guard that cannot satisfy `should_panic`; one CRLF-safe loader.
**Verdicts:** 4 approve; 0 carried; words 342 → 426 (×1.25).
📄 Full reviews: [reviews](2027-01-01-reuse-test-ties-matrix-platform.reviews.md)

## Picture

```
read, job hooks (macos-15-intel)
  --os--> platform x86_64-macos             (checked today)
  --os--> gate ci-hooks-macos               (new)
record, job hooks (matrix.os)
  ------> platform: ${{ runner.os ... }}    (new)
```

Both new arrows are what stops a leg's result being filed or read under another OS.

## Goal

In `crates/greengate/tests/it/ci_attest_scripts.rs`,
`every_reuse_step_matches_what_a_leg_records` skips the platform of a matrix
record, and accepts a matrix read whose gate belongs to another OS. Make it
fail in both cases, and show each failure with a test.

## Non-goals

- Any change to `.github/workflows/ci.yaml`, whose steps are right today, or to product code.
- The templates under `templates/ci/github/`: they have no matrix leg that
  records or reads.
- Checking the runner labels against `ci-attest-verify-plan.sh`: another drift,
  which loses a reuse and never misfiles one.

## Code review
- greengate: backend, lang:rust (platform, unix, tui left out: test code only, no workflow or output change)

## Behaviour

- A matrix record must carry exactly
  `${{ runner.os == 'macOS' && 'x86_64-macos' || 'x86_64-linux' }}` as its platform.
- A matrix read on `<leg> (<os>)` must name the gate `ci-<leg>-macos` when the
  OS starts with `macos`, else `ci-<leg>-ubuntu`.
- Each new assertion has its own message, which its test's `expected` matches:
  `job <name>: the record step's platform in ci.yaml must be <expression>` and
  `job <job>: the read step in ci.yaml must name gate <wanted gate>`.
- The checks of one read move, unchanged otherwise, into a helper that takes the
  workflow's text, so a test can hand it a broken copy. Reading `ci.yaml` and
  normalising CRLF to LF moves into one loader that all four tests use.

## Phases

- [x] Phase 1 — `crates/greengate/tests/it/ci_attest_scripts.rs`: extract the
  helper, add the two assertions, and add three `#[should_panic(expected = …)]`
  tests, each with `reuse` in its name (the Verification filter), on an edited
  copy of the workflow's text: a matrix record with no platform line (expects
  `no platform in`), one with a fixed platform, and a macOS read naming the
  ubuntu gate. Each first checks that its edit applied with
  `assert!(edited != workflow, "edit did not apply")`, never `assert_ne!`:
  that prints the whole workflow, which could match `expected`.

## Verification

- `cargo test -p greengate --test it reuse` exits 0 and lists the
  existing test and the three new ones as passed.
- With the two new assertions removed, the three new tests fail: they prove the
  gap the ticket names.
- `git diff --stat --merge-base origin/main -- crates .github templates` shows that one file only.

## Result

- `cargo test -p greengate --test it reuse`: exit 0, `29 passed; 0 failed`, with
  `every_reuse_step_matches_what_a_leg_records`,
  `a_matrix_reuse_record_without_a_platform_is_caught`,
  `a_matrix_reuse_record_with_a_fixed_platform_is_caught` and
  `a_matrix_reuse_read_of_another_os_gate_is_caught` among them.
- Both new assertions removed: exit 101, `26 passed; 3 failed`, exactly the three
  new tests, each with `test did not panic as expected`.
- `git diff --stat --merge-base origin/main -- crates .github templates`:
  `ci_attest_scripts.rs` only, 72 insertions, 16 deletions.
- `greengate run --raw pre-commit-clippy`: exit 0.

## Implementation review

- implementation-review: approve-with-changes: tick the phase and record the results, both done here. 69k, 34 s.
- backend: approve. 47k, 34 s. lang:rust: approve. 36k, 18 s.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=9b4cde67e0b1 -->
