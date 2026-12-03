- **`greengate land` says what to do when the push asks back (ADR-0094).**
  When a blocking `test-selected` asks which tests cover the change, land
  now exits **5**, status `answer-needed` (in `--json`, the verdict line and
  a detached land's receipt), instead of 1. Its last stderr line is
  `answer in .greengate/test-selection.md, then run: greengate land` (the
  same land, `--tag` included and shell-quoted). Exit 5 means an answer is
  owed: running land again without one fails the same way. A script that
  maps land's codes 0 to 4 sees 5 as unknown until it learns it; greenbelay's
  `land-retry` check reports an unknown receipt word as skipped, never as a
  pass. An answer that names a test id (or vitest file) that does not exist
  now rewrites the request, with the bad ids in it. A new branch's push
  lists each changed file once in the request. The `greengate.conf` comment
  now says a busy host defers heavy gates at commit only; land and rehearse
  wait for a slot.
