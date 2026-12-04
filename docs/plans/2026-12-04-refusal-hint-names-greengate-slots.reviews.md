# Full reviews: f27, the refusal hint names greengate slots

## Round 1 (sonnet)

- backend: approve-with-changes (19k, 18 s). 1 accepted: greengate-runtime and `slot_run` row. 2 accepted: exact `bare` string, malformed kept. 3 accepted: rustdoc. 4 accepted: greengate-installed assumption. 5 rejected: the Code review line lists all four proposed profiles.
- lang:rust: approve-with-changes (18k, 17 s). 1 accepted: `SURVEY_COMMAND` const, docs. 2 accepted: loop over every variant, fails on revert. 3 accepted: malformed and unknown_lease kept. 4 rejected: a fragment carries no bump level.
- tui: approve-with-changes (14k, 14 s). 1 accepted: the installed assumption. 2 accepted: `relais:` rustdoc example. 3 accepted: exact strings. 4 rejected: the existing assertions pass `greengate` and stay green.
- unix: approve-with-changes (14k, 15 s). 1 accepted: rustdoc. 2 accepted: release path wording. 3 accepted: malformed and unknown_lease row.

## Round 2 (sonnet, resumed)

- backend: approve (24k, 8 s). All resolved; low note: nobody named who cuts the release (the normal release flow).
- lang:rust: approve (20k, 6 s). All resolved; asked to confirm the seven variants, confirmed against `enum Refusal`.
- tui: approve (16k, 5 s). All resolved.
- unix: approve (17k, 5 s). All resolved.

## Codex (high effort)

- approve-with-changes. 1 [medium], carried into implementation: the relais pinning test needs a concrete follow-up, filed before the ticket closes and named in its Resolution.

## Implementation review of the first approach (tree 52503b51ffff)

- implementation-review: approve-with-changes (37k, 33 s): `_ =>` arm in the test (blocking), phase unticked, rows pending, fragment name.
- code-review backend: approve (38k, 10 s). lang:rust: approve-with-changes (33k, 12 s), the same wildcard arm.
- code-review unix and tui: approve-with-changes (33k and 31k): a relais line naming `greengate slots` breaks ADR-0073 `harness.standalone-tools`. That sent the plan back.

## Delta: the caller names its own survey command (sonnet)

- architect (new, round 1): approve-with-changes (18k, 19 s): `refused_line` right only for greengate, say so; bare version sentence; replace the first test. All applied. Final: approve; carried: keep the relais dependency and call site in one PR, a blank-survey decision.
- po (new, round 1): approve-with-changes (13k, 11 s). 1 [high] no relais output changes: applied as a stated narrowed outcome with a filed follow-up; 2 gap in Goal applied; 3 relais stderr row rejected here, carried into the follow-up; 4 rollback applied. Final: approve-with-changes, low: relais confirms the bare sentence (carried into the follow-up).
- backend: delta approve-with-changes (31k, 16 s): minor release, blank survey applied; `architect` code-review profile kept (plan-panel proposes it). Final: approve (34k, 7 s).
- lang:rust: delta approve-with-changes (34k, 18 s): 1 [high] `Some(&format!(..))` does not compile, rejected on evidence (it compiles, clippy clean); 2–5 applied. Final: approve, finding 1 withdrawn.
- tui: delta approve-with-changes (20k, 13 s): blank survey, exact strings, minor. Final: approve (23k, 5 s).
- unix: delta approve-with-changes (22k, 13 s): minor release, blank survey. Final: approve (25k, 5 s).
- codex: ran on the first approach only; its one finding (name the follow-up) carried into the Resolution.
