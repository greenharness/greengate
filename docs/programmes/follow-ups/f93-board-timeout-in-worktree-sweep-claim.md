+++
type = "research"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# `greenbelay board --repo greengate --json` exceeds 30 s in the sweep's claim check

## Question

The worktree sweep's claim check runs `greenbelay board --repo greengate --json` under a 30-second timeout. On 2026-12-22 that run timed out, so the sweep went on without the claim check. Why does the command take longer than 30 s here, and what should the sweep do when it cannot read the board?

## Look at

- f88's Resolution, the leftover on the sweep's claim check.
- `live_claim()` in the user-global `worktree-sweep` skill (`sweep.py`, under `~/.claude/skills/worktree-sweep/`), which reads `greenbelay board --repo <name> --json`. The skill is user-global: no repository versions it, so a fix may land in greenbelay or in the skill, and this ticket decides which.
- The `greenbelay board` command: time it on this host with `--repo greengate --json`, and name which part is slow.

## Answer looks like

A timed run of `greenbelay board --repo greengate --json` on this host, with the slow part named. A verdict: either the board command is fixed so it answers within the sweep's budget, or the claim check is bounded so that a timeout holds the removal instead of proceeding without the check (f62's rule: a probe that cannot answer keeps the worktree). Name the file or repository where the change lands; the user-global skill edit is the person's to apply and is reported, not made.
