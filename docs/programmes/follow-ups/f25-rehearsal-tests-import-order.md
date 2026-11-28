+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# Tidy the imports of `rehearsal.rs`'s tests

## Question

host-slot-admission t30's review (low): in `crates/greengate-runtime/src/rehearsal.rs` `mod tests`, put `use super::*` and `use WaitEnd` at the top, drop the redundant `use super::prepare_failure`, and move `a_failed_prepare_names_its_cause` below them.

## Look at

- `crates/greengate-runtime/src/rehearsal.rs`, `mod tests` (from #560).

## Answer looks like

- The imports at the top of the module, no redundant `use`, tests unchanged; clippy clean; merged through a PR (or folded into the next change to that file).
