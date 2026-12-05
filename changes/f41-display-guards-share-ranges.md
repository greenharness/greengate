- **Every display guard escapes the same invisible characters (f41).**
  `sanitize` (the trust prompt, the fleet listing, paths found on disk) and
  the refused `GREENHARNESS_HOST_SLOT` hint now escape every character
  `printable` does: besides the controls and bidi marks they already
  escaped, the soft hyphen U+00AD, U+061C, the zero-width characters
  U+200B–200D (ZWJ and ZWNJ included, so a joined emoji or a Persian word
  shows `\u{200d}` / `\u{200c}`), the separators U+2028/2029, U+2060–2064,
  U+206A–206F, the BOM U+FEFF and the tag block U+E0000–E007F. A name that
  held one now shows `\u{…}` in its place, `--json` string values that pass
  through `sanitize` (the `gates` rows) included. Characters escaped before
  print as before. `greenharness-slots` adds
  `greenharness_slots::is_invisible_format`, the one table these guards
  share.
