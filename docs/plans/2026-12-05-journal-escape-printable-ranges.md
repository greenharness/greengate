---
status: done
branch: prog/follow-ups/f53-journal-escape-printable-ranges
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f53-journal-escape-printable-ranges
plan-id: p-01M92YA91VBN1NYX9QA76Z97ZD
---
# f53: the journal escapes the printable ranges

## Review panel

👉 **Decide:** none — approve if escaping the shared ranges as `\uXXXX` (surrogate pairs) in the journal is enough.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, rust, tui, unix (sonnet).
**Changed by review:** lone surrogates read back as U+FFFD; boundary and legacy-line tests; shared `escape()` callers named.
**Verdicts:** round 2: 4 approve; 5 carried (hex-digit strictness of `\u`, malformed-hex wording, rollback note, real-file grep, `format!` lint check); words 134 → 257 (×1.9); remove 0, merge 0.

## Context

The slots journal's `escape()` writes U+2028 and Unicode tag characters raw into `waits.jsonl`. f41 shared `is_invisible_format` (display.rs) among the display guards; the journal was left out.

## Change

- Phase 1: `escape()` in `crates/greenharness-slots/src/lib.rs` writes `\uXXXX` for every `char::is_control` or `is_invisible_format` character; a character beyond the BMP (the tag block) is a surrogate pair, as JSON spells it. `unescape()` joins a pair back, so a name reads back unchanged. A fragment `changes/f53-journal-escape-printable-ranges.md`, which says the journal now shows `\uXXXX` where it held raw characters.
- `escape()` is shared by every record the crate writes (wait journal, holder and lease), so all gain it; lines written before still read back, since `unescape` accepts raw characters. A half surrogate with no partner reads back as U+FFFD, never a silent drop.
- Tests: U+2028, U+E0041, U+0085 and U+0001 through `record_wait_named` come back escaped in `waits.jsonl` (`\u2028`, `\udb40\udc41`, no raw character) and read back equal; `escape`/`unescape` round trip over the table's edges (U+00AD, U+E0000, U+E007F, U+007F) with U+1F600 left raw; lone high and low surrogates, a high half before a non-low escape, and a raw legacy U+2028 line.

## Phases

- Phase 1: `crates/greenharness-slots/src/lib.rs`, `changes/`.

## Verification

- Input: name `a\u{2028}b` / `a\u{E0041}b` through `record_wait_named`. Expected: the line holds `a\u2028b` / `a\udb40\udc41b` and no raw character, the name reads back equal. Observed: `cargo test -p greenharness-slots` passes the journal tests, which fail on `main`'s `escape`; clippy and fmt clean.

## Non-goals

Other journals; changing `is_invisible_format`.

## Code review
- greengate: lang:rust

## Implementation review

- implementation-review round 1: approve; scratch dir of the new helper not removed, `deliberate: best-effort scratch in /tmp, as the sibling tests`; 8 candidates fine.
- lang:rust round 1: approve; `match` refactor and non-hex drop `deliberate: predates the change, carried`.

## Full reviews (reference)

Round 1: backend, rust, tui, unix approve-with-changes (tests too narrow, lone surrogate undefined, shared callers, legacy lines). Round 2: all approve. Carried: `\u+041` parses via `from_str_radix`; invalid-hex escapes dropped as before; an older binary drops astral chars of new lines; grep a real `waits.jsonl`; check `clippy::format_push_string`.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=e446cb17452c -->
