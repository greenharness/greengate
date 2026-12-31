# Reviews: ship's help names every exit

Panel on sonnet; bodies `4b336cc5cb34` (round 1) and `ef15b745fc2d` (round 2).

## Round 1

- unix — approve-with-changes (20k tokens, 19 s). #1 [high] the list still
  omits 130 and 143: accepted.
- backend — approve-with-changes (26k, 32 s). #1 [medium] the same omission:
  accepted. #2 [medium] the test compares with a hand-written sentence, so
  renumbering an exit leaves it green; use the `EXIT_*` constants: accepted.
- lang:rust — approve-with-changes (45k, 43 s). #1 the same omission: accepted.
  #2 [medium] the constants, in a `#[cfg(unix)]` test: accepted.
- tui — approve-with-changes (24k, 22 s). #1 the same omission: accepted. #2
  [medium] also check the codes of the `docs/ship.md` table: rejected, a second
  guard on the drift the constants already catch.

## Round 2

- backend (26k, 14 s), lang:rust (27k, 13 s), tui (29k, 24 s), unix (18k, 16 s):
  approve, every round-1 finding resolved, none new.

## Codex

- approve-with-changes. #1 [medium] `ship 999999 --wait 0` against the live
  repository needs network and could merge; run the isolated missing-PR test
  instead: carried into implementation.
