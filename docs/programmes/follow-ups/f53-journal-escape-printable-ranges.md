+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# The slots journal escapes the same invisible characters as `ui::printable`

## Question

"The other display guards escape the same invisible characters as `ui::printable`" (f41) aligned the display guards. The slots journal's own `escape()` (`crates/greenharness-slots/src/lib.rs:1971`) was not included: it writes U+2028 and Unicode tag characters raw into `waits.jsonl`, in the `shown` and `given` fields.

Make the journal escape the same ranges, so that a name read back from the journal cannot hide characters.

## Look at

- `crates/greenharness-slots/src/lib.rs` `escape()`, and the shared ranges f41 introduced (`crates/greenharness-slots/src/display.rs`).
- PR #652 (f41).

## Answer looks like

A merged PR in which U+2028 and a tag character written through the journal come back escaped in `waits.jsonl`, with a test for each.
