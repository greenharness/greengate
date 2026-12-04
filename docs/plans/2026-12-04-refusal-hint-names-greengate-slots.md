---
status: done
branch: prog/follow-ups/f27-refusal-hint-names-relais-slots
repos: [greengate]
adrs: [ADR-0073]
ticket: greengate:follow-ups/f27-refusal-hint-names-relais-slots
plan-id: p-01M90WVXDAQYEA198Z043SZJKN
---
# f27: the caller names its own survey command

## Review panel

👉 **Decide:** none — approve if relais printing a hint with no command beats naming a command it lacks.
📍 greengate · 1 phase · next: Phase 1. Panel: architect, backend, lang:rust, po, tui, unix (sonnet), codex.
**Changed by review:** the approach itself (ADR-0073, from implementation review); blank survey is `None`; narrowed outcome and rollback stated.
**Verdicts:** 5 approve, po approve-with-changes (final body); 4 carried; words 386 → 646 (×1.67, a new approach); remove 0, merge 0.
📄 Full reviews: [2026-12-04-refusal-hint-names-greengate-slots.reviews.md](2026-12-04-refusal-hint-names-greengate-slots.reviews.md)

## Picture

```
greengate ─> refused_line("greengate", m)
               = refused_line_with("greengate", Some("greengate slots"), m)
               hint: its holder has ended; see: greengate slots

relais ────> refused_line_with("relais", None, m)  (after its bump)
               hint: its holder has ended  (no foreign command)
```

`refused_line` keeps its lines; the new function lets a caller name its
own survey command, or none.

## Goal

`greenharness_slots::refused_line(bin, marker)` prints `see: {bin} slots`.
relais passes `"relais"` and has no `slots` subcommand, so five of its
refusal hints (`bare`, `dead_pid`, `slot_free`, `io`, `bad_record`) send the
reader to a command that does not exist. A hard-coded `greengate slots`
would break ADR-0073 (`harness.standalone-tools`: a tool's messages name
only its own commands). So the crate takes the survey command separately:
an additive `refused_line_with(bin, survey: Option<&str>, marker)`.
Stated gap against the ticket: with no survey of its own, relais's hint
will name no command; a hint with no next command is the lesser harm than
one naming a command that does not exist.

## Non-goals

- No `relais slots` subcommand: relais has no survey of slot holders
  (`programme capacity` counts slots, it lists no holder).
- No signature change and no `#[deprecated]`: `refused_line` keeps its
  signature and its bytes, so a `"6.2"` dependent builds unchanged under
  `clippy -D warnings`; its rustdoc points at the new function.
- `refused_line` stays right only for a `bin` with a `slots` subcommand;
  its rustdoc says so and points at `refused_line_with`.
- No relais change in this PR, so no relais output changes yet (the
  ticket's outcome is narrowed): relais switches to
  `refused_line_with("relais", None, marker)` after the greengate release
  that carries it (an addition: the fragment reads as a new function), and
  raises its requirement to that version, with its pinning test. That is a
  follow-up filed to the greengate inbox and named in f27's Resolution.
- Rollback: relais returns to `refused_line`, which is unchanged.

## Code review

- greengate: backend, lang:rust, unix, tui, architect

## Behaviour

- `refused_line(bin, m)` is `refused_line_with(bin, Some(&format!("{bin} slots")), m)`: greengate's lines are byte-identical. Each hinted arm yields its reason alone; one step appends `; see: <cmd>` when `survey` is `Some`.
- `refused_line_with("relais", None, m)` for `bare`, `dead_pid`, `slot_free`, `io`, `bad_record`: the hint is the reason alone, with no `see:` (`its holder has ended`).
- `refused_line_with(bin, Some(cmd), m)` ends those hints with `; see: <cmd>`; a blank `cmd` is treated as `None`.
- With `None`, `bare` keeps its version sentence (`predates greengate 6.0 or relais 0.96`): it names releases, not a command, so ADR-0073 holds.
- `malformed` and `unknown_lease` keep `unset it; only a slot holder sets it` in every case.

## Phases

- [x] Phase 1 — `refused_line_with`, `refused_line` delegating to it, tests over every `Refusal` variant with no wildcard arm (in `marker.rs`, where the `#[non_exhaustive]` enum allows it), replacing the first approach's test and rustdoc: `crates/greenharness-slots/src/marker.rs`, `crates/greenharness-slots/src/lib.rs`, `changes/refusal-hint-names-own-command.md`, `docs/programmes/follow-ups/f27-refusal-hint-names-relais-slots.md`

## Verification

| Input | Expected | Actual |
|---|---|---|
| unit test: `refused_line_with("relais", None, …)` over every `Refusal` variant, an exhaustive match | exact hint per reason (exact two lines for `bare`); no `see:`; `malformed`/`unknown_lease` unchanged; prefix `relais:` | `a_caller_with_no_survey_names_no_command` passes: exact hint per reason, exact `bare` two lines |
| unit test: `refused_line_with("x", Some("x y"), …)`; `Some("")` and `Some("  ")` | the five end `; see: x y`; a blank survey gives the `None` line exactly | `a_caller_names_its_own_survey` and `a_blank_survey_is_no_survey` pass |
| existing `refused_line("greengate", …)` tests and `every_hint_fits_80_columns` (extended to the new function) | unchanged expected text, all pass | pass; no assertion line removed against main (`git diff origin/main` shows none) |
| `cargo test -p greenharness-slots`; `cargo test -p greengate-runtime` and `slot_run` | all pass, no edit to greengate's expected text | greenharness-slots 134 passed; greengate-runtime `slot` 30 passed; `slot_run` 17 passed |
| `cargo clippy -p greenharness-slots --all-targets -- -D warnings` | exit 0 | exit 0; `cargo doc -p greenharness-slots --no-deps` exit 0 |

## Implementation review

- implementation-review (opus): round 1 approve-with-changes on the first approach (`_ =>` arm, fixed); Delta approve-with-changes, 3 low (tick, Actual: done here; delegation test: deliberate, existing greengate tests pin the bytes); interdiff below.
- unix, tui (sonnet): round 1 found ADR-0073 broken, which reshaped the plan; Delta approve. backend: approve, then approve.
- lang:rust (sonnet): Delta approve-with-changes: wildcard fixed; `survey` printed as given, documented; 80 columns with `Some` deliberate (covered through `refused_line`).
- architect (sonnet): approve; mislabelled rustdoc example fixed in 30f58520.

## Decision log

- 2026-12-04: first decided as "always name `greengate slots`"; the
  implementation review (unix, tui) showed it breaks ADR-0073. Taken
  instead: the ticket's first option, the caller names its survey command,
  as an additive function. decided-by: agent (ADR-0080).

<!-- panel: repos=greengate adds=contract reviewers=architect,backend,lang:rust,po,tui,unix,codex body-sha=858714bd4c0b -->
