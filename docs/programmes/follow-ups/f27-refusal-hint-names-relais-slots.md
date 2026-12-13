+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate", "relais"]
+++
# The marker refusal hint names `relais slots`, which does not exist

## Question

`greenharness_slots::refused_line(bin, marker)` uses `bin` both as the
line's prefix and in its hint, `see: {bin} slots`. relais passes `"relais"`
and has no `slots` subcommand. So the `dead_pid`, `slot_free`, `io`,
`bad_record` and (from 6.2) `bare` hints send a relais user to a command
that is not there. Should the crate take the slots command separately,
always name `greengate slots`, or should relais grow a `slots` command?

## Look at

- `crates/greenharness-slots/src/marker.rs`, `refused_line`.
- relais `crates/relais/src/verify/heavy.rs` (`HostMarker`, the line it
  prints).
- Found in relais's t15 phase-3 slice (relais#670).

## Answer looks like

- A relais refusal line whose hint names a command that runs, pinned by a
  relais test. If the crate's signature changes, it is released with the
  next greengate minor, and relais follows.

## Resolution

gist: the crate takes the survey command separately: `refused_line_with(bin, survey, marker)`, additive; `refused_line` keeps greengate's lines; relais will pass `None`, so its hint names no command (ADR-0073), once it requires the release.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f27-refusal-hint-names-relais-slots.md

- Of the three options, the first: the caller names its survey command. Always naming `greengate slots` was built first and sent back by the implementation review, since ADR-0073 (`harness.standalone-tools`) says a tool's messages name only its own commands. A `relais slots` command was not taken: relais has no survey of slot holders.
- The outcome is narrowed, not delivered: no relais output changes in this PR. The ticket's "names a command that runs" becomes "names no command" for relais, the lesser harm. With `None`, `bare` keeps its version sentence (`predates greengate 6.0 or relais 0.96`), which names releases, not a command.
- `refused_line` is unchanged, signature and bytes; a blank survey is `None`. Pinned by `a_caller_with_no_survey_names_no_command`, `a_caller_names_its_own_survey`, `a_blank_survey_is_no_survey` and `refused_line_names_the_callers_slots` in `marker.rs`.
- Plan: `docs/plans/2026-12-04-refusal-hint-names-greengate-slots.md`.
- Follow-up, filed to the greengate inbox: once a greengate release carries `refused_line_with`, relais raises `greenharness-slots` to it, calls `refused_line_with("relais", None, marker)` in `verify/heavy.rs`, and pins the exact hint in a relais test, dependency and call site in one PR.
- Not checked at close: a relais refusal on stderr; it needs that release.
