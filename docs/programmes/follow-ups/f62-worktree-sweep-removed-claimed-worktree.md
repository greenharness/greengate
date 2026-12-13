+++
type = "task"
mode = "afk"
status = "open"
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
