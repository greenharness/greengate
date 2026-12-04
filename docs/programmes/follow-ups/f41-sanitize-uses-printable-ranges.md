+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: both guards call one table, `greenharness_slots::is_invisible_format`, which `ui::printable` uses too; `ui::sanitize` and the held-marker hint now escape every range `printable` does, each in its own format.

- Where the table lives: in `greenharness-slots` (a private `display` module, re-exported at the crate root). greengate-runtime already depends on that crate and the crate may depend on nothing, so the lower crate owns the table and nothing gains a dependency. `ui.rs` lost its private copy; `marker.rs`'s `needs_escape` is `is_control() || is_invisible_format`.
- `sanitize` keeps its format (`\xNN` for C0/DEL/C1, a space for TAB, `\u{xxxx}` padded to four digits); what it already escaped prints as before. ZWJ and ZWNJ are escaped too (the unix seat proposed keeping them): `printable` and the marker already did, and `sanitize` shows repository-chosen names in a trust prompt, where a joiner makes two names look the same. A joined emoji or a Persian word reads `\u{200d}`; that is the accepted cost.
- Pinned by `each_range_holds_its_ends_and_nothing_beside_them` (crate), `separators_and_tag_characters_are_escaped` and `a_run_of_tag_characters_is_cut_on_a_whole_escape` (marker; both fail on the old table), `sanitize_escapes_every_invisible_range`, `sanitize_shows_the_joiners` and `sanitize_and_printable_escape_the_same_set` (every character of the table, by code point).
- Plan: `docs/plans/2026-12-04-sanitize-uses-printable-ranges.md`.
- Follow-up: the slots journal (`waits.jsonl`) row `shown` is JSON-escaped only, so U+2028 and tag characters stay raw in the file; JSON allows it, but `cat` on the journal shows them. (`sanitize_lines` in `crates/greengate/src/main.rs` calls `ui::sanitize`, so it is covered.)
