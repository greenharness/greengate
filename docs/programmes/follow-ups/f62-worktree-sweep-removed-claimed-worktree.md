+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A worktree sweep removed a worktree whose ticket claim was live

## Question

During t42 (2026-12-11) a worktree sweep removed a worktree while the ticket's claim was still live. The `worktree-sweep` skill and `greenbelay board` are the user's tooling, not this repository's. Which one decides "merged and released" without reading the claim, and what must it read before removing? File the fix in the repository that owns the sweep, and close this ticket with a pointer to it.

## Look at

- The `worktree-sweep` skill, and `greenbelay board --repo greengate` (claims).
- t42's session log for the removed worktree's path.

## Answer looks like

A Resolution naming the owner of the sweep and the claim check it lacks, and a merged change there, or a ticket in that repository's follow-ups map.

## Resolution

gist: the sweep is the user's global `worktree-sweep` skill, outside this repository; it gained the claim check on 2026-12-12, so no greengate change.

- Owner: `~/.claude/skills/worktree-sweep/` (`SKILL.md`, `sweep.py`), a user-global skill that no repository versions. `greenbelay board` only reports claims (`owner`, state `live`); it removes nothing.
- What it lacked: the "merged and released" verdict read git and forge state only, never the ticket's claim, so a worktree whose claim was live (t42, 2026-12-11) was removed.
- The fix is already in place there (SKILL.md last modified 2026-12-12, the day after t42; whether it was absent on 2026-12-11 is inferred from that and the ticket, not proven): `live_claim()` in `sweep.py` reads `greenbelay board --repo <name> --json`'s `owner`, and a live claim makes the verdict HOLD (`ticket claim live: <ticket> / <session>`), at classify time and again, uncached, right before each removal (`sweep.py` lines ~799 and ~1669). An unreadable board is logged (`claim check unavailable`) and leaves the verdict to the other gates.
- Not done: t42's session log and the removed path were not re-read; the gap is closed by the check above, not reproduced. No repository holds that file, so there is no PR or follow-ups ticket to point to.
