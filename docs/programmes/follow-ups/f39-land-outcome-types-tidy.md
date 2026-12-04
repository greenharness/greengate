+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Tidy land's outcome types

## Question

The rust review of #611 carried three tidy-ups: an `Unpassed` struct in place of the `(String, UnpassedOutcome)` tuple alias, `printable` without building a `String` per character, and `write!` in `Note::render` in place of string concatenation. Are they worth one small PR?

## Look at

- `crates/greengate-runtime/src/land_outcomes.rs` (`type Unpassed`, `Note::render`).
- `crates/greengate-runtime/src/land.rs` (`printable`).

## Answer looks like

One PR with the three changes and no behaviour change: the existing land tests pass unchanged.
