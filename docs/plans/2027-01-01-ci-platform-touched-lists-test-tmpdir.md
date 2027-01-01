---
status: done
branch: prog/follow-ups/homey-wheel-greengate-ci-platform-touched-lists-test-tmpdir
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/homey-wheel-greengate-ci-platform-touched-lists-test-tmpdir
plan-id: p-01MB8X0CXVEF3SRC36XRR0TH2Y
---
# ci-platform-touched lists test-tmpdir

## Review panel

📍 greengate · 1 phase · next: Phase 1: add the path, test and docs. Panel: backend, lang:rust, tui, unix (sonnet-5-6).
**Verdicts:** 4 approve; 0 carried; words 188 → 195 (×1.04).
👉 **Decide:** none — approve if one path in the platform list is the whole change.
**Changed by review:** the script's own header comment names the runner too.

## Picture

```
test-tmpdir.sh changed alone
   -> ci-platform-touched.sh
   -> true
   -> macOS + Windows legs run
```

A change to the runner script alone now runs the platform legs.

## Goal

`scripts/test-tmpdir.sh` is cargo's test `runner` on unix (`.cargo/config.toml`), so it changes how every test runs per platform. `scripts/ci-platform-touched.sh` matches `scripts/ci-*` but not this script, so a change to it alone runs only the Linux legs. Add it to the list.

## Non-goals

- Other scripts outside `scripts/ci-*`.
- Changing what the macOS and Windows legs run.

## Code review
- greengate: backend, lang:rust, unix, tui

## Behaviour

`ci-platform-touched.sh <base>` prints `scripts/test-tmpdir.sh: builds or ships per platform` and ends with `true` when the change since `base` is that script alone. `docs/ci.md` and the header comment of `scripts/ci-platform-touched.sh` name the test runner among the platform-specific files.

## Verification

- Scratch repository, a commit changing `scripts/test-tmpdir.sh` alone, then `sh scripts/ci-platform-touched.sh <base>`: expected the reason line and `true`; observed `scripts/test-tmpdir.sh: builds or ships per platform` then `true`. Before the change no `case` arm matches the path, so it prints `false`.
- `cargo test -p greengate --test it ci_attest_scripts`: passes, including `a_change_to_the_cargo_test_runner_alone_is_platform_specific`.

## Phases

- [x] Phase 1 — add the path, the test and the docs line: `scripts/ci-platform-touched.sh`, `crates/greengate/tests/it/ci_attest_scripts.rs`, `docs/ci.md`, `changes/ci-platform-touched-lists-test-tmpdir.md`

## Implementation review

- implementation-review: approve-with-changes; plan closed, Verification observed, docs line rewrapped; 71k, 51 s.
- backend, lang:rust, unix: approve, no findings. tui: approve-with-changes, docs line rewrapped (fixed).

## Full reviews (reference)

Round 1: backend approve; rust, tui, unix approve-with-changes (one low finding each: the script header lists what is platform-specific and the plan left it alone; accepted from tui#1, the others rejected as duplicates). Round 2: all four approve, no findings. codex: not installed.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=e35acab0682e -->
