---
status: active
branch: prog/follow-ups/f27-refusal-hint-names-relais-slots
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f27-refusal-hint-names-relais-slots
plan-id: p-01M90WVXDAQYEA198Z043SZJKN
---
# f27: the refusal hint names greengate slots

## Review panel

👉 **Decide:** none — approve if a relais user can run `greengate slots` on a host whose slots greengate owns.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** a `SURVEY_COMMAND` const; a test over every `Refusal` variant; greengate's own lines pinned.
**Verdicts:** 4 approve (round 2), codex approve-with-changes; 1 carried; words 386 → 526 (×1.36, verification rows); remove 0, merge 0.
📄 Full reviews: [2026-12-04-refusal-hint-names-greengate-slots.reviews.md](2026-12-04-refusal-hint-names-greengate-slots.reviews.md)

## Picture

```
relais ──> refused_line("relais", marker)
             │
             ├─ prefix: relais: …=<value> names no live lease (dead_pid)
             └─ hint:   its holder has ended; see: greengate slots
                        (was: see: relais slots, a missing command)
```

The prefix keeps the caller's name; the hint always names greengate's
survey command.

## Goal

`greenharness_slots::refused_line(bin, marker)` prints `see: {bin} slots`.
relais passes `"relais"` and has no `slots` subcommand, so five of its
refusal hints (`bare`, `dead_pid`, `slot_free`, `io`, `bad_record`) send the
reader to a command that does not exist. After this change every hint names
`greengate slots`, the one command that surveys the host's slot directory,
whichever program prints the line.

## Non-goals

- No `relais slots` subcommand: the survey lives in `greengate-runtime`
  (`slot_cmd::slots_command`), not in the shared crate, and the slot
  directory is greengate's (ADR-0049: greengate owns the protocol).
- The hint assumes `greengate` is installed where relais runs; accepted, since ADR-0049 makes greengate the owner of the slot directory.
- The hinted arms share one `SURVEY_COMMAND` const (`greengate slots`) in `marker.rs`; nothing else in the crate changes.
- No signature change: `bin` stays the line's prefix, so a `"6.2"` dependent
  builds unchanged and gets the fix with a `cargo update`.
- No relais change in this PR: relais picks the fix up when a `greenharness-slots`
  patch release is published and relais updates its lockfile; its pinning test is a follow-up filed from this ticket.

## Code review

- greengate: backend, lang:rust, unix, tui

## Behaviour

- `refused_line("relais", bare)` reads
  `relais: GREENHARNESS_HOST_SLOT=… names no live lease (bare); queueing`
  then `  its holder predates greengate 6.0 or relais 0.96; see: greengate slots`.
- The same for `dead_pid`, `slot_free`, `io` and `bad_record`.
- `malformed` and `unknown_lease` keep `unset it; only a slot holder sets it`.
- greengate's own lines are unchanged.

## Phases

- [ ] Phase 1 — the hint names the survey command (the `refused_line` rustdoc says `bin` is only the prefix and the hint always names `greengate slots`, with a `relais:` example): `crates/greenharness-slots/src/marker.rs`, `changes/f27-refusal-hint-greengate-slots.md`, `docs/programmes/follow-ups/f27-refusal-hint-names-relais-slots.md`

## Verification

| Input | Expected | Actual |
|---|---|---|
| unit test: `refused_line("relais", …)` over every `Refusal` variant (Bare, DeadPid, SlotFree, Io, BadRecord, Malformed, UnknownLease); fails with the hint change reverted | `bare` gives exactly `relais: GREENHARNESS_HOST_SLOT=x names no live lease (bare); queueing\n  its holder predates greengate 6.0 or relais 0.96; see: greengate slots`; the other four end `see: greengate slots`; `malformed` and `unknown_lease` keep `unset it; only a slot holder sets it`; no output contains `relais slots` | pending |
| `cargo test -p greenharness-slots` | all pass | pending |
| `cargo test -p greengate-runtime` and the `slot_run` integration test (`crates/greengate/tests/it/slot_run.rs:390`) | greengate's own lines unchanged, no edit to their expected text | pending |
| `cargo clippy -p greenharness-slots --all-targets -- -D warnings` | exit 0 | pending |

## Decision log

- 2026-12-04: of the ticket's three options (a separate slots-command
  parameter, always `greengate slots`, or a `relais slots` command), the
  hint always names `greengate slots`. decided-by: agent (ADR-0080).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix,codex body-sha=7bfe0f9b96db -->
