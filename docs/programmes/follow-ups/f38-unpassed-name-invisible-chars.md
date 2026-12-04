+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Escape the remaining invisible characters in unpassed gate names

## Question

`printable` in `land.rs` escapes control and bidirectional characters in a gate name before the `did not pass` line. The unix review of #611 lists more that can hide or reorder text: U+2028/2029, U+061C, U+00AD, U+2060–2064, U+206A–206F and the tag block (U+E0000–E007F). It also asks for names to be quoted in the summary line. Should `printable` cover them, and should it be shared with `hooks/audit.rs`'s own `printable`?

## Look at

- `crates/greengate-runtime/src/land.rs` (`printable`, the unpassed lines and summary).
- `crates/greengate-runtime/src/hooks/audit.rs` (`printable`).
- The plan's decision log, carried unix finding.

## Answer looks like

`printable` escapes the listed ranges, with a unit test per range, and the summary quotes names; or one shared function used by both callers.
