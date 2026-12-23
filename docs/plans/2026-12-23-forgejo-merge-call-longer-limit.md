---
status: done
branch: prog/follow-ups/t27-greengate-forgejo-merge-time-limit
repos: [greengate]
adrs: [ADR-0030]
ticket: skills:follow-ups/t27-greengate-forgejo-merge-time-limit
plan-id: p-01MAG5ZZM3ZW2AJSGZG80CRYJK
---
# Forgejo merge call gets a longer limit

## Review panel

👉 **Decide:** none (programme ticket)
📍 greengate · 2 phases · 1 release note · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** a Forgejo merge without room for 305 s exits 75; callers allow 600 s; the note names the limit.
**Verdicts:** round 2: 2 approve, 2 approve-with-changes; codex rework, answered; 2 carried; words 644 → 799 (×1.24).
📄 Full reviews: [reviews](2026-12-23-forgejo-merge-call-longer-limit.reviews.md)

## Picture

```
 today                                after this plan
 -----                                ---------------
 ship --merge--> Forgejo (slow)       ship --merge--> Forgejo (slow)
   |                                    |
   +-- 25 s: curl is killed             +-- waits up to 300 s
   v                                    v
 merge aborted, PR answers 405        merged, read back, exit 0

                                      too late in the verb for 300 s:
                                      no request, exit 75, rerun merges
```

`ship` used to hang up on a slow Forgejo merge after 25 s, which aborts it;
after this plan it stays on the line for up to 300 s.

## Goal

A Forgejo merge that takes longer than 25 s completes instead of being aborted
by `greengate ship` hanging up. A client that disconnects during a merge makes
Forgejo abort it, and the pull request can then answer 405.

Two limits cut the call today: curl's `--max-time 30`, shared by every Forgejo
call, and the 25 s process deadline `exec` puts on every child, which fires
first. The ticket names only curl's. Raising it alone would change nothing, so
both move for the merge call.

## Non-goals

- Every other Forgejo call keeps `--max-time 30` and the 25 s process deadline.
- GitHub's merge request keeps the 25 s deadline.
- The 595 s verb deadline, `--wait`, the exit codes and the number of merge
  rounds do not change. No new flag or config key.

## Code review

- greengate: backend, lang:rust, unix (tui left out: one stderr note, worded below)

## Behaviour

- `forgejo_merge_argv` passes `--max-time 300`. The other Forgejo argvs pass 30.
- The merge child's process deadline on Forgejo is 305 s, so curl reports its
  own timeout first. It is counted in `millis_per_unit()` units with the 2 s
  floor, like `call_deadline()`, and comes from a `Gateway` method whose default
  is `call_deadline()`, so GitHub keeps 25 s.
- The room checks before a merge (before the re-read, before the request, and
  before the pause of another round) count that deadline for the merge call
  instead of 25 s. On Forgejo the re-read therefore starts only in the first
  240 s and the request in the first 265 s. Later, `ship` exits 75 as it does
  today with no room: nothing merged, `rerun:` printed, and the rerun sees green
  checks and merges at once. This keeps the wait contract (decisions ADR-0119).
- The stderr note before a Forgejo request becomes `merging <sha> pinned to the
  judged head; this can take up to 305s, and a signal waits for it and
  its read-back`.
- A merge that still times out is an unknown outcome, as today: read back,
  exit 13 if it does not read merged, never asked again.
- A signal during the merge request still lets it finish first, which can now
  take up to 300 s; `docs/ship.md` says so.
- `docs/ship.md` asks callers for a timeout of the cap plus 45 s, which would
  now kill `ship` during a slow merge: it asks for 600 s, whatever `--wait` is.
  It also says each child's deadline is 45 s: it becomes 25 s for a forge call
  and 305 s for this merge (the fast-forward's git calls have their own).

## Phases

- [x] Phase 1 — the two limits, with their tests:
  `crates/greengate-runtime/src/forge.rs`,
  `crates/greengate-runtime/src/ship_run.rs`,
  `crates/greengate/tests/it/ship.rs`
- [x] Phase 2 — docs and release note: `docs/ship.md`,
  `changes/t27-forgejo-merge-limit.md`, `docs/ci-wait.md`

The ticket's Resolution is a separate docs PR in skills, after this one merges.

## Verification

| input | expected | actual |
|---|---|---|
| unit: `--max-time` of every Forgejo argv | merge 300; status, view and run 30 | passed: `only_the_forgejo_merge_gets_the_longer_max_time` |
| unit: merge deadline of a Forgejo and of a GitHub gateway | 305 s; 25 s | passed: `only_a_forgejo_merge_gets_the_longer_deadline` |
| unit: 305 s merge deadline, green with room, and past each room check | merged; exit 75, no (further) merge request | passed: merged at 240 s, exit 75 at 241 s, after a slow re-read, and before a second round |
| unit: the note before a 305 s merge, and a 25 s one | names the limit; unchanged | passed |
| end-to-end: fake `curl` whose merge sleeps 3 s (old deadline 2 s, new 6.1 s in 20 ms units; a real wait, since the deadline kills a process), code before the fix | exit 13, not merged | exit 13, `does not read as merged` |
| same test after the fix | exit 0, one merge request | passed: `a_slow_forgejo_merge_is_not_hung_up_on` |
| unit: merging off on Forgejo, green at 241 s (added by the implementation review) | exit 1 as before, not 75 | passed: exit 1 `environment`, no merge request |

## Implementation review

- implementation-review (opus): approve-with-changes, Delta the same; exit 1 kept with merging off, comments and plan records fixed. 148k, 88 s.
- backend (sonnet): approve. 73k, 83 s.
- lang:rust (sonnet): approve-with-changes, then approve; comments and visibility fixed. 66k, 39 s.
- unix (sonnet): approve-with-changes, then approve; `deliberate:` a second Ctrl-C does not end a merge early (follow-up). 82k, 62 s.

## Decision log

- 2026-12-23: 300 s was decided in the ticket (decided-by: agent, ADR-0080).
- 2026-12-23: a Forgejo merge without room for 305 s exits 75 instead of
  getting a shorter limit: a cut call aborts the merge and is never asked
  again, while a rerun merges at once. The cost is one rerun when the checks
  take over 240 s.
- 2026-12-23: implemented by hand: relais refused the run (`native_unpriced`,
  no price for claude-sonnet-5-6 in `machine.toml`).
- 2026-12-23: from the implementation review: with Forgejo merging off the room
  checks keep 25 s, so exit 1 is not turned into 75; the note ends 
  `and its read-back`; `docs/ci-wait.md` had the same stale 45 s.
- 2026-12-23: no new ADR. ADR-0030 bounds rounds and the verb, not one call.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix,codex body-sha=c4821437f658 -->
