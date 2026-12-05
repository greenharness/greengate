- **The slots journal escapes the invisible characters (f53).** `waits.jsonl`
  and the holder and lease records now write U+2028 and the other characters
  the display guards escape (the tag block, bidirectional marks, zero-width
  characters, C1 controls) as `\uXXXX`, a surrogate pair beyond the BMP, so
  a name read back from the journal cannot hide them. Older lines with the
  raw characters still read back.
