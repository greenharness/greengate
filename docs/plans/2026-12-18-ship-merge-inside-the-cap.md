---
status: approved
branch: prog/bounded-waits/t15-ship-merge-inside-the-cap
repos: [greengate]
ticket: decisions:bounded-waits/t15-ship-merge-inside-the-cap
---
# greengate ship: the re-read and the merge stay inside the 600 s limit

## Review panel

none — small change to one function, approve as written.

## Picture

```
poll loop (cap 540, max 570) -> green
  re-read (retries) --\
  merge request ------+-- each starts only while elapsed + reserve <= 595 s
  verify read --------/
  no room left before the merge request -> exit 75, "rerun: greengate ship <pr>"
```

## Goal

Programme goal G3: one wait contract (cap, exits, re-run line, background
behaviour) is decided and every wait verb keeps it. In `greengate ship --wait`
the pre-merge re-read and the merge sit outside the cap, so the verb can pass
the Bash tool's 600 s kill. ADR-0114; rules `reliability.every-wait-is-bounded`,
`reliability.retries-are-bounded` (ADR-0031); `cli.compat.interface-is-public`.

## Phases

### Phase 1: `crates/greengate-runtime/src/ship_run.rs`

- A verb deadline of 595 s. A forge call ends in 25 s, so the pre-merge re-read
  (and each of its retries) starts only while `elapsed + 3 calls <= 595 s`
  (re-read, merge, verify read), and the merge request only while
  `elapsed + 2 calls <= 595 s`. When no room is left the verb ends as pending,
  exit 75 with the `rerun:` line, nothing merged: the rerun finds the checks
  green and merges. After the merge request the verify read is the last call.
- No other exit changes. Tests: a fake clock where each forge call costs 25 s
  (slow merge, slow re-read): the verb ends under 600 s with 75 and no merge
  request; a fast forge still merges.

## Verification

Input, expected, actual (fake clock, every forge call charged):
- green at 560 s, calls 25 s: 75, no merge request, ends < 600 s: seen.
- re-read at 488 s start with 30 s calls (over its deadline): 75, no merge: seen.
- retried re-read with no room: 75, no merge: seen.
- 300 s start, 25 s calls: merges, exit 0, ends < 600 s: seen.
- the poll loop's empty-checks view and UNKNOWN re-read also need room: guarded.
`cargo test -p greengate-runtime ship_run`: all pass.
