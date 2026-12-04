+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Tidy the imports of `rehearsal.rs`'s tests

## Question

host-slot-admission t30's review (low): in `crates/greengate-runtime/src/rehearsal.rs` `mod tests`, put `use super::*` and `use WaitEnd` at the top, drop the redundant `use super::prepare_failure`, and move `a_failed_prepare_names_its_cause` below them.

## Look at

- `crates/greengate-runtime/src/rehearsal.rs`, `mod tests` (from #560).

## Answer looks like

- The imports at the top of the module, no redundant `use`, tests unchanged; clippy clean; merged through a PR (or folded into the next change to that file).

## Resolution

The import order is now the one the ticket names. `mod tests` in `crates/greengate-runtime/src/rehearsal.rs` leads with `use super::*;` and `use greenharness_slots::WaitEnd;`, the redundant `use super::prepare_failure;` is gone, and `a_failed_prepare_names_its_cause` sits below the imports with its body unchanged. Verified: the 8 rehearsal tests pass, clippy `-D warnings` and fmt are clean. Plan: `docs/plans/2026-12-04-f25-rehearsal-tests-import-order.md`.

gist: `mod tests` imports tidied in rehearsal.rs; the redundant `use super::prepare_failure` dropped, test body unchanged.
