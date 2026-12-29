---
status: done
branch: prog/follow-ups/f429-greengate-slot-run-rerun-line-edges
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f429-greengate-slot-run-rerun-line-edges
plan-id: p-01MB1NYWAH1G2WAV5CN7DNDXPK
---
# Slot run: two edges of the wait contract

## Review panel

👉 **Decide:** none — growth past ×1.25 is fixes to test claims and one label escape (decided-by: agent, ADR-0080).
**Changed by review:** seam moves with the restore; label escaped; dash and fish cost stated.
📍 greengate · 1 phase · 1 release · 685 words · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6).
**Verdicts:** 3 approve-with-changes, 1 approve; 3 carried; words 495 → 685 (×1.38). Codex (gpt-6-astra): 1 carried.

## Picture

```
queued -> admitted -> SIGINT back to default -> last stop check -> spawn
  |                       (moved first)              |
  +-- SIGINT: recorded ------------------------------+-> 130 and rerun:

rerun: greengate slot run -- sh -c $'echo a\necho b'      (one line)
```

A recorded SIGINT is seen before anything is spawned, and a command holding a
newline is printed on the one `rerun:` line.

## Goal

`greengate slot run` keeps its wait contract (greengate ADR-0028
`cli.slot-run-wait-contract`) at two edges left by greengate#758. A SIGINT
that lands after admission but before the command starts no longer starts and
then stops the command. A command argument holding a newline no longer splits
the `rerun:` line, so it stays the last stderr line and one command.

## Non-goals

- The other two parts of the ticket (holder repo while held, rotation unlink
  failure) are already on main: greengate#792 and #793.
- SIGTERM and SIGHUP between the last check and the spawn: the handlers stay
  installed, so the spawned command is still stopped as today.
- The rerun or next-step lines of `land`, `ship` and the CI wait.
- ADR-0028's text and exit codes.
- `--now`, nested and unqueued runs: they have no admission, and a SIGINT
  recorded before their spawn still starts, then stops, the command.

## Code review

- greengate: backend, lang:rust, unix (tui left out: one quoting form on an existing line)

## Behaviour

1. On admission, `slot run` puts SIGINT back to its default first and reads
   the recorded stop second. A SIGINT from before that point ends the run with
   130, "dropped the slot for '<label>', nothing ran" and the `rerun:` line.
   One after it ends the process by the default action, as during the command;
   the command has not started, or gets the terminal's Ctrl-C too.
2. In the `rerun:` line (and the same string in `--json`), a word holding a
   newline or a carriage return is written `$'…'`, with `\\`, `\'`, `\n` and
   `\r` escaped and every other byte as it is. Other words are unchanged.
   `$'…'` is read by bash, zsh and POSIX.1-2024 shells. fish rejects it, and an
   older dash silently reads a different argument (a literal `$`), including
   when the `--json` string is run through `sh -c`. This is the accepted cost of
   one line. Refusing such an argument would break `sh -c` with a script, and a
   `"$(printf …)"` form drops trailing newlines.
3. The `<label>` in `slot run`'s own messages shows a newline or carriage
   return as `\n` or `\r`, so no line of an argument appears as its own stderr
   line.

## Phases

- [x] Phase 1 — both edges with their tests:
  `crates/greengate-runtime/src/slot_cmd.rs`,
  `crates/greengate/tests/it/slot_run.rs`, and the release note
  `changes/slot-run-rerun-line-edges.md`. The SIGINT window is reached by a
  seam compiled only under the `test-hooks` feature,
  `GREENGATE_TEST_SIGINT_AT_ADMISSION`, which raises SIGINT in the run itself
  as the first statement of `Watch::restore_interrupt`, so the seam moves with
  the restore: on the old order it fires after the last stop check, on the new
  one before it. `spawn` keeps its own restore call for the unqueued paths.

## Decision log

- 2026-12-29 — (2) is escaped, not refused or accepted (decided-by: agent,
  ADR-0080).

## Verification

- `slot run -- touch <marker>` with the seam set → observed exit 130, no
  marker, "dropped the slot", last stderr line `rerun:`
  (`sigint_at_admission_runs_nothing_and_prints_the_rerun_line`, passed).
  With the explicit restore removed (old order) the same test failed:
  "got SIGINT; stopped 'touch …' (killed by SIGINT, exit 130)".
- A unit test for a word holding only a carriage return → `$'a\rb'`, passed.
- A timed-out wait with the argument `a\nb'c\d\r\n` plus a 0xFF byte → one
  `rerun:` line, `bash` gave the bytes back, the `did not run` label showed
  `\n` and `\r`, and `--json` `rerun` matched the stderr line
  (`an_argument_with_a_newline_keeps_the_rerun_line_whole`, passed).
- By hand, without the 0xFF byte: `slot run --wait 0` printed
  `rerun: greengate slot run --wait 0 -- printf %s $'a\nb\'c\\d\r\nz'` and
  `zsh -c` on its words gave the bytes back (`cmp` identical).
- `slot_cmd` unit tests 28 passed, `slot_run` 40 passed, clippy and rustfmt
  clean at cf68b3347; the later commit changes a comment and the release note.

## Implementation review

- implementation-review: approve-with-changes; plan record filled here; delta agrees (92k+36k, 64 s).
- backend: delta approve; release note narrowed (58k+20k, 62 s).
- lang:rust: delta approve; seam SAFETY comment fixed (53k+20k, 35 s).
- unix: delta approve; release note narrowed (47k+20k, 49 s).

## Outcome

Both edges closed in one change. The other two parts of the ticket were already
on main (greengate#792, #793). `spawn`'s "cannot run" and "cannot wait for"
lines still print the program name raw; they are outside Behaviour 3.

## Full reviews (reference)

Round 1: backend approve-with-changes (46k, 84 s; seam position [high], zsh in CI, unqueued edge); lang:rust approve-with-changes (51k, 57 s; seam [high], test-hooks, zsh, CR word); tui approve-with-changes (30k, 51 s; seam, fish/dash cost, label splits); unix approve-with-changes (34k, 42 s; \r and 0xFF case, dash behaviour).

Round 2: backend approve-with-changes (37k, 28 s; no test for the label escaping); lang:rust approve-with-changes (35k, 49 s; same); tui approve-with-changes (30k, 28 s; escape the label once, where it is built); unix approve (24k, 23 s).

Codex: approve-with-changes, one low (the old-order test must not require "stopped": `touch` may finish first).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=d6f0f0f95d88 -->
