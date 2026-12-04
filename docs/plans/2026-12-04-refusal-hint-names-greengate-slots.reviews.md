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
