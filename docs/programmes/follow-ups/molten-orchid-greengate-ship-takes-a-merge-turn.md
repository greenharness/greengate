+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
lane = "factory"
+++
# greengate ship takes a merge turn

## Question

`greengate ship` merges a green pull request without taking a place in the merge
line, so it passes the PRs that wait there. How should it take its turn?

The line is new on 2026-12-28 (homelab's `nice-pearl`, skills v0.41.0): green PRs
of one base merge one at a time, in the order kept in `refs/merge-turn/<base>` on
the remote. `merge-when-green` step 1d uses it. Its plan left `greengate ship` out
on purpose, as a non-goal, because each merge outside the line costs the holder
one more CI round.

That cost is frequent on homelab, because `greengate ship` is the merge command
its own rules name (homelab ADR-0032, ADR-0033 and `docs/merge-bot.md`). Seen on
2026-12-28, the day the line went live: homelab #2525 held the turn and three PRs
waited. The `grey-dagger` ticket session opened #2650, a docs-only closure, and ran
`greengate ship 2650 --wait 540`. It merged at 12:26 CET, ahead of all four.
The relais stranded pass merges with `greengate ship` as well.

Decide the behaviour, then build it:

- `ship` takes the turn right before its merge and waits when it is not first, or
- `ship` only reads the line and exits with its own code when another PR holds the
  turn, so the caller takes a place.

`ship` already refuses a head behind its base (exit 12, `behind`). Keep that. A
repository with no line, or a line that cannot be read, must merge as it does today.

## Look at

- `merge_turn.py` beside the `merge-when-green` skill in the skills repository: the
  ref format, the 30 minute expiry without a renewal, the 2 hour limit, and the exit
  codes of `take`. The format has one owner: call it, or move it, but do not keep
  two implementations that can drift.
- `docs/plans/2026-12-28-merge-in-turn.md` in the skills repository: the design and
  its non-goals.
- `crates/greengate-runtime/src/pushrefs.rs`: `MERGE_TURN_PREFIX`, the only part of
  greengate that knows the line.
- The code of `greengate ship`, its exit codes and its `--json` output.
- relais `cedar-scroll` (its follow-ups map): the stranded pass's rebases. It should
  build on this ticket's answer for the merge.
- homelab `lanky-buckle`: the server refusing a head behind its base.

## Answer looks like

The behaviour chosen, `decided-by: agent`, with why the other lost, and a release of
greengate that has it. A test on a real git remote where one PR holds the turn and
`ship` runs on another green one: `ship` does not merge until the turn passes. A second
test where the line is absent or unreadable: `ship` merges as before. The help text and
homelab's `docs/merge-bot.md` say what `ship` does with the line, or a ticket is filed
for the homelab text.

## Resolution

gist: `greengate ship` takes its place in the merge line before it merges, waits while another pull request holds the turn, and exits 75 at the cap with the place kept.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/molten-orchid-greengate-ship-takes-a-merge-turn.md

- **Chosen:** `ship` takes the turn right before its merge and waits. Reading
  the line and exiting with a new code lost: each caller would have to write
  take, renew and leave around `ship`, and until it did, its pull request would
  be refused without ever getting a place.
- **One owner of the format:** `ship` runs the installed `merge_turn.py` and acts
  on its exit code. It asks git only whether the ref exists. The setting is
  `greengate.ship.merge-turn` (a path, or `off`).
- **As before:** no ref, no script, or a line that cannot be read merges as it
  did; exit 12 `behind` stays, and keeps the turn where the rebase will happen.
- Rule: greengate ADR-0033. Text: `docs/ship.md`, "The merge line". Plan and
  evidence: `docs/plans/2026-12-28-ship-takes-a-merge-turn.md`.
