---
status: done
branch: prog/follow-ups/f44-unknown-flag-refusal-stays-visible
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f44-unknown-flag-refusal-stays-visible
plan-id: p-01M92QVPX3JKSX44R05H8A3VJ4
---
# f44: an unknown-flag refusal stays visible

## Review panel

👉 **Decide:** none — approve if three stderr lines with the verb's flags are enough.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, rust, tui, unix (sonnet).
**Changed by review:** the usage line shows the verb's flags line, not its description; the hint says it prints the full USAGE; a concrete check.
**Verdicts:** round 2: 2 approve, 2 approve-with-changes; 4 carried (generic-fallback test, token-boundary cut, stdout-empty assert, generic fallback for flagless verbs); words 150 → 225 (×1.5); remove 0, merge 0.

## Context

`run_sub` prints one line naming the bad flag, then the whole USAGE, on stderr. On an 80x24 terminal the USAGE scrolls the naming line off screen.

## Change

- Phase 1: the refusal in `crates/greengate/src/main.rs` prints three lines: the bad flag, the verb's own usage from USAGE (`verb_usage_line`: the first flags line of its block, else the generic `usage: greengate <verb> [options]`, cut at a whole word to 80 columns; a generic line for a verb USAGE does not list), and `` see `greengate <verb> --help` `` (which prints the full USAGE on stdout, exit 0: deliberate, per-verb help is a non-goal). Exit code 2 and the `land --json` document are unchanged. A `changes/` fragment.
- Test: `check_verb::unknown_flag_refusal_is_three_lines` runs `check`, `list` and `run`; asserts exit 2, exactly 3 stderr lines, the flag on line 1, a usage line of at most 80 columns holding the verb's flags, and the `--help` pointer. The `land --json` document is untouched code (printed after the refusal, as before).

## Phases

- Phase 1: `crates/greengate/src/main.rs`, `crates/greengate/tests/it/check_verb.rs`, `changes/`.

## Verification

- `greengate list --zz` → exit 2, empty stdout, stderr: the flag line, `usage: greengate list [--json] [--stage pre-commit|pre-push] [--pushed]`, ``see `greengate list --help` `` (observed; `run` likewise; `install` shows `[--force] replaces a hook that is not ours`, `slots` the generic line); `cargo test -p greengate` full suite passed in the pre-commit gate, clippy and fmt clean; `cargo test -p greengate` (the new test and the dispatcher tests), clippy, fmt.

## Decision log

- 2026-12-05: a verb with no flags line gets the generic line, never its description (round-2 panel carried item; the Change text said description first).

## Non-goals

Per-verb usage text of its own; the refusals of `test_select` and `changelog collect`, which print their own one line.

## Implementation review

- implementation-review round 1: approve-with-changes; stderr/stdout asserts, rename, whole-word cut, generic line fixed. Delta: approve-with-changes, only plan wording (fixed here) and a comment nit, `deliberate: comment-only`.
- lang:rust round 1: approve-with-changes, same fixes; delta approve.

## Code review
- greengate: lang:rust

## Full reviews (reference)

Round 1 backend, rust, tui, unix: approve-with-changes. Round 2: backend, tui approve-with-changes; rust, unix approve. Carried: test the generic line for an unlisted verb; cut at a token boundary; assert empty stdout; a flagless verb gets the generic line, not its description.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=7b8d8e2f7bf7 -->
