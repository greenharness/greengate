# Full reviews: Requirements names sent by provenance

## Round 1 (body ffb548ac347b)

- backend (sonnet), approve-with-changes, 31k, 31 s: precedence row 1
  contradicted the `# from <other>` hold and the pilot (high, accepted);
  gap/recording verification (accepted); pilot finding counts drift
  (accepted); observability (accepted: the warnings are the signal);
  multi-pin annotation tests (accepted); code-review line, merge/remove
  (no edit).
- lang:rust (sonnet), approve-with-changes, 35k, 38 s: same row-1
  contradiction (high, accepted); host after the last `@` with unit cases
  (accepted); per-name annotation storage in `HashedPins` (accepted, rule
  corrected: unproven only when a non-PyPI source exists);
  `PIP_NO_INDEX` values and read-once (accepted); all-held and `~` cases
  (accepted).
- tui (sonnet), approve-with-changes, 28k, 26 s: not-sent line names its
  packages (high, accepted); Next line runnable (high, accepted in part:
  the route cannot know the compile input, so it names command and flags);
  hostless phrasing (accepted); name cap (merged into 1); output
  assertions (accepted in part).
- unix (sonnet), approve-with-changes, 28k, 24 s: FIFO/device/URL
  includes never opened (accepted); control characters escaped (accepted);
  stream stated (accepted: `common::warn`); `PIP_NO_INDEX` values
  (accepted).

## Round 2 (body a9e611e01fc8)

- backend: approve, 40k, 10 s.
- lang:rust: approve, 42k, 10 s (note: a real FIFO unit test).
- unix: approve, 34k, 10 s (low, carried: an `@` in the path; kept
  deliberate in implementation: the host is taken after the last `@`
  anywhere, so a password never shows, at the cost of a wrong host).
- tui: approve-with-changes, 35k, 15 s (low, carried: the Next line ends
  at the command with the reason in parentheses; the names list keeps
  `skipped_line`'s `(a, b +K more)` shape).

## Codex (gpt, high effort), approve-with-changes

1. [high, applied] config paths were not pip's superset (`XDG_CONFIG_DIRS`);
   an existing unreadable config file is unproven.
2. [high, applied] direct URL, path and `-e` requirements leaked a name
   with no index configured; such a directory is now held whole.

## After Codex (body c20aacb584a2)

- backend: approve, 45k, 10 s (low, carried: say that a direct reference
  takes the unhashed path).
- lang:rust: approve-with-changes, 44k, 11 s (medium, carried: record in
  the Decision log and CHANGELOG that `-e .` directories now read did NOT
  run).
