+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: `Unpassed` is a struct (`gate`, `outcome`, `Unpassed::new`), `printable` writes into one `String`, and `Note::render` uses `write!`; no behaviour change. `printable` lives in `ui.rs` and `Note::render` in `gate_stamp.rs` (not the files the ticket named). The land, gate_stamp and ui tests pass, with only their `Unpassed` constructions edited.
