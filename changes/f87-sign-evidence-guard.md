- The `sign evidence` CI block parses in bash again: the apostrophe in its
  `GATE` hint made every run a syntax error, with `GATE` set or unset (never in a
  release). Re-run `greengate ci-snippets` on a copy taken from `main`.
