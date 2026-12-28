---
status: done
branch: prog/follow-ups/molten-orchid-greengate-ship-takes-a-merge-turn
repos: [greengate]
adrs: [greengate:ADR-0033]
ticket: greengate:follow-ups/molten-orchid-greengate-ship-takes-a-merge-turn
plan-id: p-01MAYG6AX22PQNYPZ2TA2SPA4B
---
# greengate ship takes a merge turn

## Review panel

👉 **Decide:** none — approve if waiting in line beats a new exit code each caller must handle.
📍 greengate · 3 phases · 1 release · next: Phase 1. Panel: backend, lang:python, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** ends before the take leave too; a cut-off gets 5 s; a retargeted pull request is refused.
**Verdicts:** 2 approve, 3 approve-with-changes; 8 carried; words 1160 → 1606 (×1.38).
📄 Full reviews: [reviews](2026-12-28-ship-takes-a-merge-turn.reviews.md)

## Picture

```
today:  PRs in line  #2525 (turn) -> #2526 -> #2527
        ship #2650 --green--> merge            (past all three)

after:  ship #2650 --green--> take --+--> first: base check,
                                     |    merge, leave
                                     |
                                     +--> not first: wait to the cap,
                                     |    exit 75, rerun keeps the place
                                     |
                                     +--> no line, or unreadable:
                                          merge as today
```

A green pull request shipped by `ship` used to pass the line; after this plan it joins the line and merges when it is first.

## Goal

`greengate ship` stops passing the pull requests that wait in
`refs/merge-turn/<base>`. A session that ships gets its merge in turn, and the
one holding the turn no longer pays one more CI round for each `ship` that
jumped ahead.

## Decision (decided-by: agent, ADR-0080)

`ship` takes the turn right before its merge and waits when it is not first.
The other option, reading the line and exiting with a new code, lost because:

- each caller (homelab's sessions, relais's stranded pass, its fork pull
  requests) would need its own take, renew and leave code around `ship`; until
  each has it, the pull request is refused and never gets a place;
- a reader still has to parse the ref, which is the second implementation of
  the format the ticket forbids; taking the turn needs only the exit code of
  `merge_turn.py`;
- waiting maps onto the contract `ship` already has: exit 75 and a `rerun:` line.

`ship` calls the installed `merge_turn.py`; it never parses or writes the
ref's content. Moving the format into greengate lost: the skill would need a
greengate release before it could take a turn, for no gain in behaviour.

## Stock option

GitHub's merge queue and Forgejo have nothing that covers both forges; the
line's own plan (skills `2026-12-28-merge-in-turn.md`) settled that. This plan
adds no queue: it calls that one.

## Behaviour

Once the checks are green and before the first merge round, when merging is
enabled and the pull request names its base:

1. **Is there a line?** The script is `greengate.ship.merge-turn` (git config:
   a path, read with `--type=path` so `~/` expands, or `off`), else
   `~/.claude/skills/merge-when-green/merge_turn.py`.
   `off`, or no file at the default path: no line, nothing said, no extra
   remote call. A configured path with no file is said on stderr, then no line.
   Else `git ls-remote origin refs/merge-turn/<base>` with the base check's
   git settings: no such ref means no line, and `ship` never creates one.
2. **Take.** `python3 <script> take --repo . --base <base> --pr <n> --wait 0`,
   repeated every 30 s (jittered). `--wait 0` keeps each call short, so a
   signal is seen between calls and each call renews the place. One call is
   cut off after 50 s, or 590 s into the verb if sooner; it then gets 5 s
   between SIGTERM and SIGKILL (not `bounded_child`'s 200 ms; wall clock, never scaled by the test time unit), because the
   script runs git in its own session and needs up to 4 s to stop it: a
   surviving push would write the place back. Its stdout is captured, and its
   line is said on stderr with `ship`'s prefix.
   - 0: the turn is held for that base. The merge rounds run as today: re-read,
     base check, merge, read back. A re-read that shows another base ends exit 12
     as `head-moved` does (the pull request changed), with the rerun command and
     no merge request; `leave` always names the base the turn was taken for.
   - 75: waiting. The line is said when it changes. Before the first pause
     `ship` also says the deadline and the command to re-run, as the wait for
     checks does. At the `--wait` cap it exits 75, status `pending`, `why:` that
     line and that a rerun within 30 minutes keeps the place, last stderr line
     `rerun:`. `--wait 0` asks once.
   - 10: another worktree has this pull request's place. Exit 11, status
     `blocked`, `why:` the script's line (it names the expiry), `next:` run
     `ship` from that worktree, or here after the expiry. Nothing merged.
   - anything else (1, 2, no `python3`, a timeout, a failed `ls-remote`): the
     line cannot be read. Said on stderr, without the script's own `next:` line
     (it tells the reader to delete the ref), and tried 3 times, 5 s apart,
     then `ship` says it goes on without the line and merges as it does today.
     When an earlier call of this run answered 75, the run ends at 75 instead:
     one network failure must not pass a line known to be there.
3. **Leave.** Where there is a line, `ship` leaves it after it merged and on
   every other end of an open or merged pull request, ends before the take
   included (a red check, a moved head), so that a place an earlier run kept
   does not block the others. SIGINT and SIGTERM count, as the skill's stop
   does; SIGHUP is not caught and the place expires. After a signal the
   `rerun:` joins at the back, and `ship` says so. Two ends keep the place: 75,
   whose rerun resumes it, and `behind` when the judged head is what this
   worktree has checked out, since the rebase its `next:` names is what the turn
   is for; it then says the turn is kept for 30 minutes. After exit 10 there is
   no `leave`, and a `leave` answered 10 is not a failure: the place is not
   ours. `leave` has the cut-off of `take`; with under 5 s left it is not run.
   Then, or when it fails, one stderr line says the place expires within 30
   minutes. It never changes the exit.

No new flag, exit code or `--json` key. `--help` stays one usage line; the
verb's line in `greengate --help` says it merges in turn. `docs/ship.md` holds the rest.

## Non-goals

- `ship` does not renew a place while it polls checks. After `behind`, a
  gate and CI round longer than 30 minutes loses the place; `merge-when-green`
  renews it with `take` meanwhile, and `ship` joins again at the back.
- relais and homelab. relais's fork pull requests already ask again on 75; its
  stranded pass (`ship --wait 0`) reads 75 as a failed step, which this makes
  more frequent and `cedar-scroll` owns: nothing merges wrongly, but a place
  nobody reruns blocks those behind it, once first, until it expires (at most
  30 minutes). homelab's `docs/merge-bot.md` and relais's reading of 75 are
  follow-ups in the report.
- The race between the base check and the merge (ADR-0032) stays.

## Code review

- greengate: backend, lang:rust, unix, tui (lang:python left out: the only Python is a byte copy used by tests)

## Phases

- [x] Phase 1 — the turn in the flow, behind two `Gateway` calls, and the
  calls themselves: `crates/greengate-runtime/src/ship_turn.rs` (new: the
  `Turn` answers and the wait), `crates/greengate-runtime/src/ship_run.rs`,
  `crates/greengate-runtime/src/ship_gateway.rs`,
  `crates/greengate-runtime/src/bounded_child.rs` (a grace the caller sets),
  `crates/greengate-runtime/src/pushrefs.rs` (share `MERGE_TURN_PREFIX`),
  `crates/greengate-runtime/src/lib.rs`, `crates/greengate/src/main.rs` (help).
  Tests: `crates/greengate/tests/it/ship.rs`, with
  `crates/greengate/tests/fixtures/merge_turn.py`, a byte copy of the skill's
  script at skills v0.41.0 (MIT, same owner). It is run by tests only, so the
  tests prove the real contract; a stand-in would be the second implementation.
  The fixture sets `HOME` to a scratch directory, so no test reads the host's
  installed script, and its fake `git` sends every call that names
  `refs/merge-turn/` to the fixture's forge.
- [x] Phase 2 — what it says: `docs/ship.md`,
  `adr/0033-ship-merges-in-turn.md` (replaces ADR-0032), `adr/HEADS.md`,
  `changes/ship-merges-in-turn.md`, the ticket's Resolution.
- [x] Phase 3 — release greengate, then `brew upgrade` on this host:
  `CHANGELOG.md`, `Cargo.toml`, `Cargo.lock`, `greenharness.toml`.

## Decision log

- 2026-12-28 — the turn is taken before the re-read of the first round, not
  before each round: a lost race is retried while still holding the turn.
- 2026-12-28 — "a rerun within 30 minutes keeps the place" is its own stderr
  line, not part of `why:`, which ran past 80 columns with two labels.

## Verification

- Real git remote, `merge_turn.py` itself: #5 holds the turn, `ship 7
  --wait 0` → exit 75, no merge request, #7 second in the ref, `rerun:` last.
  Then #5 leaves, `ship 7` → exit 0, one merge, #7 gone from the ref.
- `ship 7` waits, #5 leaves meanwhile → the same run merges.
- No ref on the remote → merges, and no ref was created.
- The ref holds text that is not a line → merges after 3 tries, said on stderr.
- `merge-turn` is `off` → merges with no `ls-remote`.
- #7's place belongs to another worktree → exit 11, no merge request.
- Head behind its base with the turn → exit 12; place kept when `HEAD` is the
  judged head, left when it is not.
- SIGTERM while waiting → exit 143, no merge, #7 gone from the ref.
- `--json` while waiting → stdout is one JSON object.
- The pull request is retargeted while it waits → exit 12, no merge request,
  #7 gone from the first base's ref.
- The ref turns into text that is not a line after a 75 → exit 75, no merge.
- `leave` refused after the merge → exit 0, one stderr line.
- #7 has a kept place and a check is red → exit 10, #7 gone from the ref.
- Script at the default path under the test `HOME` → used; no file there →
  merges with no `ls-remote`; a configured path with no file → said, merges.
- A `take` cut off during its push, where the fake `git` runs `trap '' TERM`,
  sleeps past the cut-off, then would push → no git left, and the ref is still
  unchanged after the sleep's end. It fails with a 200 ms grace.
- Piloted: the release build against a scratch bare remote with the installed
  script, exit codes and stderr recorded here.

## Verification results

2026-12-28, each on a real bare git remote with `merge_turn.py` itself.

- `ship::` and `ci_wait` in the `it` suite: 55 of 55 pass; the `ship` unit tests all pass, 7 of them new for the turn.
- #5 holds the turn → `another_pull_requests_turn_holds_the_merge_until_it_passes`: 75 with no merge request, then 0 with one.
- Waits, then merges in the same run → `a_waiting_ship_merges_in_the_same_run_once_the_turn_passes`: 0.
- No ref → merged, none created. Text that is not a line → merged after `(3/3)`, no `--delete` on stderr. `off` → merged, the remote not asked.
- Another worktree's place → 11, ref unchanged. Behind → 12, place kept only where the head is checked out. SIGTERM → 143, #7 gone.
- `--json` while waiting → one object. Unreadable after a 75 → 75. Refused `leave` → 0 and one line. Kept place, red check → 10, #7 gone. Retargeted → 12, #7 gone.
- Script at the default path, at a configured path, under `~/` → used; no file → merged.
- Cut-off during a push that ignores SIGTERM → no git left, ref unchanged; with the grace set to 200 ms the test fails, as it must.
- Piloted: the release build with the installed script and a scratch remote. `ship 7 --wait 0` while #5 holds: exit 75 in 0.8 s, 0 merge requests, line `#5 holding, #7 waiting`, last line `rerun: greengate ship 7 --wait 0`. `ship 7` with #5 leaving after 12 s: exit 0 in 28 s, 1 merge request, `no one in line`. No ref: exit 0, none created.

## Implementation review

- implementation-review: approve-with-changes on the confirming delta. Fixed: the 595 s cap, the output parameter, recorded results, a second signal during the leave.
- `deliberate:` (decided-by: agent) a first signal during the `ls-remote` of an early end leaves the second one unheard for one `leave`, at most 55 s. Reported to file.
- backend, unix, tui: approve on the confirming delta. lang:rust: approve on the delta.
- implementation-review: approve on the 6.28.0 release commit.
- Three rounds, about 900k tokens, 80 s for the slowest seat each.

<!-- panel: repos=greengate adds= reviewers=backend,lang:python,lang:rust,tui,unix body-sha=a04c50558087 -->
