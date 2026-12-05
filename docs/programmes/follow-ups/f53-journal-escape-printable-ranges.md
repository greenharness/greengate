+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: the slots journal's `escape()` writes every control and `is_invisible_format` character as `\uXXXX` (a surrogate pair beyond the BMP), and `unescape()` joins pairs back; U+2028 and a tag character each have a test.

Plan: docs/plans/2026-12-05-journal-escape-printable-ranges.md. Carried: `\u+041` still parses via `from_str_radix`; an older binary drops the astral characters of new lines.
