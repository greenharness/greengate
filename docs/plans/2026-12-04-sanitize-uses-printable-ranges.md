---
status: active
branch: prog/follow-ups/f41-sanitize-uses-printable-ranges
repos: [greengate]
adrs: [ADR-0014]
ticket: greengate:follow-ups/f41-sanitize-uses-printable-ranges
plan-id: p-01M91JG0P05PFJXPTSVC5QSPZQ
---
# Display guards share one invisible-range table

## Review panel

👉 **Decide:** none — approve if one table in `greenharness-slots`, with `sanitize` escaping ZWJ/ZWNJ too, is right.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix, architect, po (sonnet), codex.
**Changed by review:** `adds=contract`; non-goal corrected (newly escaped characters print `\u{..}`); ZWJ/ZWNJ escaped by decision; parity test compares code points.
**Verdicts:** final: 5 approve, 1 approve-with-changes; codex approve-with-changes (1 high rejected, 1 carried); 5 carried; words 502 → 775 (×1.54, corrections of wrong claims); remove 0, merge 0.
📄 Full reviews: [2026-12-04-sanitize-uses-printable-ranges.reviews.md](2026-12-04-sanitize-uses-printable-ranges.reviews.md)

## Picture

```
greenharness-slots (no dependencies)
  pub fn is_invisible_format(c)  <- the one range table, from ui.rs
     ^                    ^
     | marker.rs          | greengate-runtime (already depends on it)
     | needs_escape       |   ui::printable  (unchanged output)
     |                    |   ui::sanitize   (every range, as \u{..})
```

The table moves down into the crate both sides already share; each guard
keeps its own output format.

## Goal

`ui::printable` (f38) escapes control characters plus U+00AD, U+061C,
U+200B–200F, U+2028–202E, U+2060–2064, U+2066–206F, U+FEFF and the tag block
U+E0000–E007F. Two older display guards escape only part of that:
`ui::sanitize` (U+200E/200F, U+202A–202E, U+2066–2069 only) and
`greenharness-slots`'s `marker.rs` `needs_escape` (no U+00AD, U+2060–2064,
U+206A–206F, tag block). After this change all three escape every range,
from one table.

## Non-goals

- `sanitize` keeps its own output format: `\xNN` for C0/DEL/C1, a space for
  TAB, `\u{xxxx}` for the format characters. What it already escaped prints
  as before; what it newly escapes (U+00AD, U+061C, U+200B–200D, U+2028/2029,
  U+2060–2064, U+206A–206F, U+FEFF, the tag block) now prints as `\u{..}`,
  and the release note says so.
- `printable`'s output is unchanged.
- No new dependency: `greenharness-slots` stays dependency-free
  (`scripts/check-no-deps.sh`, ADR-0014).
- `sanitize_lines` in `crates/greengate/src/main.rs` and other local guards
  are not in this ticket.

## Code review

- greengate: backend, lang:rust, unix, tui (no profile left out)

## Behaviour

- `greenharness_slots::is_invisible_format(c: char) -> bool`: a new public
  function at the crate root (additive API, ships with the next minor
  workspace release), holding the table `ui.rs` holds today, word for word.
  Its doc says it is the table greengate's and the slots crate's display guards share.
- `marker.rs` `needs_escape(c)` = `c.is_control() || is_invisible_format(c)`.
  `refused_line_with` now escapes U+00AD, U+2060–2064, U+206A–206F and the
  tag block too, still cut at 64 characters.
- `ui.rs` drops its private `is_invisible_format` and calls the crate's;
  `printable` is otherwise untouched.
- `ui::sanitize`: the arm `'\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'` becomes `c if greenharness_slots::is_invisible_format(c)`, printed `\u{xxxx}` as today (`\u{e0041}` for a tag character). C0, DEL and C1 arms come first, so their format is unchanged.
- The `sanitize` doc comment ("What is escaped, and why each") and the
  `needs_escape` doc point at the one table; `sanitize`'s "all other UTF-8 and
  emoji" line names the ZWJ exception (Decision log).
- A release-note fragment under `changes/` naming the newly escaped ranges (ZWJ and ZWNJ included) and the new public `greenharness_slots::is_invisible_format`.

## Phases

- [ ] Phase 1 — one table, both guards: `crates/greenharness-slots/src/display.rs` (new, private module; `lib.rs` has `pub use display::is_invisible_format;`, so the public path is `greenharness_slots::is_invisible_format`), `crates/greenharness-slots/src/marker.rs`, `crates/greengate-runtime/src/ui.rs`, `changes/f41-display-guards-share-ranges.md`, `docs/programmes/follow-ups/f41-sanitize-uses-printable-ranges.md` (Resolution).

## Verification

- `ui::sanitize`: a test over U+2028, U+202E, U+FEFF, U+00AD, U+2060, U+206F,
  U+E0041 → each escaped as `\u{…}`, surrounding text intact; existing
  `sanitize_*` tests still pass (no format change).
- `marker.rs`: a test reading a held marker with U+2028, U+202E, U+FEFF and
  U+E0041 → `refused_line_with` contains none of them raw and contains their
  `escape_default` forms.
- `greenharness-slots`: a test that `is_invisible_format` covers both ends of
  each range and leaves the first code point outside each alone (U+00AC,
  U+00AE, U+061B, U+061D, U+200A, U+2010, U+2027, U+202F, U+205F, U+2065,
  U+2070, U+FEFE, U+FF00, U+DFFFF, U+E0080), and `é`, `✓`, `a`.
- `sanitize` on a ZWJ emoji sequence and on Persian text with U+200C → the
  joiners print as `\u{200d}` / `\u{200c}` (Decision log), tested.
- `sanitize` and `printable` escape the same set: for every character the
  table holds, neither output contains it raw, and the hex digits inside
  `\u{..}` parse to the same code point (`sanitize` pads to 4 digits,
  `printable` uses `escape_default`, so `\u{00ad}` vs `\u{ad}` is expected).
- `marker.rs`: 100 tag characters → the shown value is at most 64 characters
  and ends on a whole `\u{e00xx}` escape, never a split one.
- `printable_escapes_every_invisible_range` passes unchanged.
- `cargo test -p greenharness-slots -p greengate-runtime`, `cargo clippy`
  and `scripts/check-no-deps.sh` pass.
- Pilot: `GREENHARNESS_HOST_SLOT=$'a\u2028b\U000E0041'` on a real `greengate`
  command that prints the refused-marker hint → expected: one hint line on
  stderr showing `\u{2028}` and `\u{e0041}`, no raw character, stdout clean
  (`2>/dev/null | od -c`), exit code as before; actual pasted in Verification.

## Decision log

- 2026-12-04 — The table lives in `greenharness-slots`, not the runtime:
  the runtime already depends on the slots crate, which must stay
  dependency-free, so the lower crate owns it and both use it. A shared
  function over a copied list, so the next range added reaches every guard.
- 2026-12-04 — `sanitize` escapes ZWJ and ZWNJ too (unix proposed keeping
  them): `printable` and the marker already do, and `sanitize` shows
  repository-chosen names and commands in a trust prompt, where a zero-width
  joiner makes two different names look the same. A ZWJ emoji or a Persian
  word there reads `\u{200d}`; that is the cost, and it is legible.

<!-- panel: repos=greengate adds=contract reviewers=backend,lang:rust,tui,unix,architect,po body-sha=456617fb675d -->
