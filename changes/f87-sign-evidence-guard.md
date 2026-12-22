- The `sign evidence` CI block parses in bash again: the apostrophe in its
  `GATE` hint made it a syntax error with `GATE` set, and garbled the hint with
  it unset (never in a release). Re-run `greengate ci-snippets` on a copy taken from `main`.
