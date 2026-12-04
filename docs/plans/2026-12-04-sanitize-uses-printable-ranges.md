---
status: done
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

- [x] Phase 1 — one table, both guards: `crates/greenharness-slots/src/display.rs` (new, private module; `lib.rs` has `pub use display::is_invisible_format;`, so the public path is `greenharness_slots::is_invisible_format`), `crates/greenharness-slots/src/marker.rs`, `crates/greengate-runtime/src/ui.rs`, `changes/f41-display-guards-share-ranges.md`, `docs/programmes/follow-ups/f41-sanitize-uses-printable-ranges.md` (Resolution).

## Verification

- `ui::sanitize`: a test over U+2028, U+202E, U+FEFF, U+00AD, U+2060, U+206F,
  U+E0041 → each escaped as `\u{…}`, surrounding text intact; existing
  `sanitize_*` tests still pass (no format change) → passed
  (`sanitize_escapes_every_invisible_range`; the older `sanitize_*` tests unchanged and green).
- `marker.rs`: a test reading a held marker with U+2028, U+202E, U+FEFF and
  U+E0041 → `refused_line_with` contains none of them raw and contains their
  `escape_default` forms → passed (`separators_and_tag_characters_are_escaped`); it fails on the old table (run with the old `needs_escape`: 2 failed).
- `greenharness-slots`: a test that `is_invisible_format` covers both ends of
  each range and leaves the first code point outside each alone (U+00AC,
  U+00AE, U+061B, U+061D, U+200A, U+2010, U+2027, U+202F, U+205F, U+2065,
  U+2070, U+FEFE, U+FF00, U+DFFFF, U+E0080), and `é`, `✓`, `a` → passed
  (`each_range_holds_its_ends_and_nothing_beside_them`).
- `sanitize` on a ZWJ emoji sequence and on Persian text with U+200C → the
  joiners print as `\u{200d}` / `\u{200c}` (Decision log), tested → passed (`sanitize_shows_the_joiners`).
- `sanitize` and `printable` escape the same set: for every character the
  table holds, neither output contains it raw, and the hex digits inside
  `\u{..}` parse to the same code point (`sanitize` pads to 4 digits,
  `printable` uses `escape_default`, so `\u{00ad}` vs `\u{ad}` is expected)
  → passed (`sanitize_and_printable_escape_the_same_set`, every `char`, 158 in the table).
- `marker.rs`: 100 tag characters → the shown value is at most 64 characters
  and ends on a whole `\u{e00xx}` escape, never a split one → passed: exactly
  seven `\u{e0041}` (63 characters) (`a_run_of_tag_characters_is_cut_on_a_whole_escape`).
- `printable_escapes_every_invisible_range` passes unchanged → passed.
- `cargo test -p greenharness-slots -p greengate-runtime`, `cargo clippy`
  and `scripts/check-no-deps.sh` pass → `cargo test -q -p greenharness-slots
  -p greengate-runtime --lib` ok (188 s), `cargo clippy -p greenharness-slots -p greengate-runtime --all-targets -- -D warnings` ok, `check-no-deps.sh`: no external dependencies. The commit gate deferred its clippy and selected tests to CI (host busy); the workspace suite runs in CI.
- Pilot: `GREENHARNESS_HOST_SLOT=$'a\u2028b\U000E0041'` on a real `greengate`
  command that prints the refused-marker hint → expected: one hint line on
  stderr showing `\u{2028}` and `\u{e0041}`, no raw character, stdout clean
  (`2>/dev/null | od -c`), exit code as before; actual pasted in Verification.
  → actual: `GREENHARNESS_HOST_SLOT=$'a\u2028b\U000E0041' ./target/debug/greengate slot run -- /usr/bin/true`, exit 0, stdout 0 bytes, stderr two lines (the hint is two lines, as codex said; the plan's "one" was wrong): `greengate: GREENHARNESS_HOST_SLOT=a\u{2028}b\u{e0041} names no live lease (malformed); queueing` and `  unset it; only a slot holder sets it`; no raw U+2028 (`grep -c` 0), `od -c` shows ASCII only.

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

## Implementation review

- implementation-review (opus): round 1 approve-with-changes (names `sanitized`/`printed`, tag-run test pins seven escapes, this record); Delta approve-with-changes, this record left; 54k + 38k, 85 s + 69 s.
- backend (sonnet): approve; journal row `shown` left raw in `waits.jsonl` filed to the inbox as a follow-up; 30k, 21 s.
- lang:rust (sonnet): approve; `expect` with a message in the tag-run test applied; 39k, 21 s.
- unix (sonnet): approve; release note names the `--json` gate rows; deliberate: diagnostics that echo foreign text show the joiners escaped too; 41k, 21 s.
- tui (sonnet): approve; doc line names the joiner exception, release note says `\u{…}` replaces the character; 37k, 14 s.

## Outcome

Shipped Phase 1: one table, `greenharness_slots::is_invisible_format`, used by `ui::printable`, `ui::sanitize` and the held-marker hint; `sanitize` and the marker now escape every range `printable` does. Not shipped: the slots journal's JSON escape still leaves U+2028 and tag characters raw in `waits.jsonl` (inbox follow-up). Surprise: the refused-marker hint is two lines, not one (codex caught the plan's wording; the pilot confirms).

<!-- panel: repos=greengate adds=contract reviewers=backend,lang:rust,tui,unix,architect,po body-sha=456617fb675d -->
