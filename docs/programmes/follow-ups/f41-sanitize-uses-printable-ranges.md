+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# The other display guards escape the same invisible characters as `ui::printable`

## Question

f38 (greengate#618) made `land.rs` and `hooks/audit.rs` share one
`ui::printable`, which escapes control characters plus U+00AD, U+061C,
U+200B–200F, U+2028–202E, U+2060–2064, U+2066–206F, U+FEFF and the tag block
U+E0000–E007F. Two older guards keep their own, shorter lists:

- `ui::sanitize`, a display guard that still misses most of those ranges;
- `crates/greenharness-slots/src/marker.rs` (around line 152), its own partial
  range list.

Should each one call `ui::printable` (or one shared range table), and where
does `greenharness-slots`, a separate crate, get that table from without a
dependency on the runtime crate?

## Look at

- `docs/programmes/follow-ups/f38-unpassed-name-invisible-chars.md`, its
  Resolution.
- `ui::printable` and `ui::sanitize` in `crates/greengate-runtime`, and their
  callers.
- `crates/greenharness-slots/src/marker.rs` and its tests.

## Answer looks like

- A merged PR where both guards escape every range `ui::printable` does, with
  a test per guard over at least U+2028, U+202E, U+FEFF and a tag character;
  or, for a guard that must keep a different set, the reason in the
  Resolution.
