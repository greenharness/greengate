---
status: done
branch: prog/follow-ups/f83-ship-opening-read-retest
repos: [greengate]
adrs: [ADR-0030]
ticket: greengate:follow-ups/f83-ship-opening-read-retest
plan-id: p-01MAEFP5SWZFX43RF3YP0D9H4S
---
# ship waits out a re-test at its first read

## Review panel

👉 **Decide:** none (programme ticket)
📍 greengate · 2 phases · next: merge. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** GitHub DIRTY stays immediate; a failed third read exits 11; zero-checks change dropped.
**Verdicts:** round 2: 1 approve, 3 approve-with-changes; codex approve-with-changes; carried findings listed below the body.
📄 Full reviews: [reviews](2026-12-22-ship-waits-out-a-retest.reviews.md)

## Picture

```
 today                                  after this plan
 -----                                  ---------------
 ship --read--> mergeable:false         ship --read--> mergeable:false
                      |                                      |
                      v                        read again (5 s, 7.5 s)
              exit 12 conflicting                  |                 |
                                              true: judge       still false:
                                              checks, merge     exit 12
```

A pull request that Forgejo is still re-testing used to end `ship` at its
first read; after this plan `ship` reads it up to 3 times.

## Goal

`greengate ship` on a green Forgejo pull request whose base just moved merges
it with no new push. Today the first read answers `mergeable: false` while
Forgejo re-tests, and `ship` exits 12 `conflicting` before it reads a check.

## Non-goals

No new flag, exit code or config key. No longer wait than the merge rounds
already use (ADR-0030). No change to the merge rounds, to how checks are
judged, or to GitHub's `DIRTY` handling.

## Code review

- greengate: backend, lang:rust, unix (tui left out: one stderr progress line, already worded by the merge rounds)

## Behaviour

- **First read.** While the pull request reads open and `mergeable: false`,
  `ship` reads it again, at most 3 reads in all, 5 s then 7.5 s apart
  (jittered), announcing `not mergeable (n/3), forge may be re-testing;
  retrying in Ns`. The state, head and verdict come from the last good read, so
  a re-read showing it merged, closed or at a new head is handled as such.
- A GitHub `DIRTY` read ends exit 12 at once, as today: it names a real
  conflict. `CONFLICTING` without `DIRTY` is read again.
- **Still not mergeable** after 3 reads: exit 12 `conflicting`, `why:` naming
  both causes (a merge conflict, or a re-test still running), then two `next:`
  lines: `rerun_command()` (keeps `<pr>` and `--wait`), and `if it is a real
  conflict, rebase onto the base and push first`. About 12.5 s; before it was
  immediate.
- A failed re-read counts as one of the 3 and is noted on stderr (`pull request
  read failed (n/3): <error>`). If the third read fails, exit 11 `unreadable`,
  not 12. A signal between reads exits 130 or 143, nothing merged. `--wait 0`
  re-reads too, as the merge rounds pause whatever `--wait` is.
- The "merging on Forgejo is off" note is printed before the first pause. The
  later `waiting on` line states the time left (`--wait` minus elapsed) and its
  deadline, so the pauses do not make it late.
- **No checks reported:** unchanged. A green pull request has checks, so it is
  not on that path; one with none still ends at its first poll.
- A re-test longer than the reads still ends exit 12; `docs/ship.md` says so.

## Phases

- [x] Phase 1 — re-read at the first read, with unit tests and an end-to-end
  test whose fake `curl` answers `mergeable: false` first and true after:
  `crates/greengate-runtime/src/ship_run.rs`, `crates/greengate/tests/it/ship.rs`
- [x] Phase 2 — say the wait (also in the caller-timeout advice), add the release note, close the ticket:
  `docs/ship.md`, `changes/f83-ship-rereads-a-retested-pr.md`,
  `docs/programmes/follow-ups/f83-ship-opening-read-retest.md`

## Verification

| input | expected | actual |
|---|---|---|
| end-to-end test on the unfixed code | exit 12 `conflicting` (the ticket's answer) | exit 12, `why: the pull request has a merge conflict` |
| same test after the fix | exit 0, one merge pinned to the judged head, the note on stderr | exit 0, one merge request, `not mergeable (2/3)` on stderr |
| unit: 3 not-mergeable first reads | exit 12, no merge request, 2 pauses, both `next:` lines | passed: exit 12, both `next:` lines, pauses 4 s and 6 s at jitter 0 |
| unit: first read `DIRTY` | exit 12, no pause | passed: exit 12, no pause |
| unit: re-read shows a new head / merged / closed | new head judged / exit 0 / exit 12 `closed` | passed, checks and merge got the new head; red new head exits 10 |
| unit: one failed re-read, then mergeable | judged and merged | passed, `(2/3)` failure noted |
| unit: not mergeable, then both re-reads fail | exit 11 `unreadable`, no merge request | passed: exit 11, `next:` rerun line |
| unit: signal in the first-read pause | exit 143, no merge request | passed: exit 143 |
| unit: `--wait 0`, not mergeable then clear, green | exit 0, one merge request | passed |
| unit: first-read pause, then checks | `waiting on` shows `--wait` minus elapsed | passed: 530 s given and printed |
| `greengate` and `greengate-runtime` tests, clippy | pass | passed: `ship::` unit and end-to-end tests, clippy `-D warnings` |
| unit: signal during a first read | exit 143; a read showing merged exits 0 | passed |
| unit: merging off; both retry budgets | note first; 20 s and 30 s of pauses | passed |

## Implementation review

- implementation-review (opus): approve-with-changes, then Delta the same; timeout wording fixed, plan records closed here. 153k, 102 s.
- backend (sonnet): approve-with-changes, then approve; signal in last read, timeout wording, holds-until fixed. 96k.
- lang:rust (sonnet): approve-with-changes, then approve; exit moved into helper, one why sentence. 84k.
- unix (sonnet): approve-with-changes, then approve; signal in last read fixed. 88k.

## Decision log

- 2026-12-22: no new ADR. ADR-0030 bounds merge rounds and requests; these are
  reads before any request, with the same count and pauses.
- 2026-12-22: implemented by hand: relais refused the run (`native_unpriced`,
  no price for claude-sonnet-5-6 in `machine.toml`).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix,codex body-sha=c7c265a9c070 -->
