+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# regenerate AGENTS.md and CLAUDE.md with greengate agents-md

## Question

greengate 6.25.2 warns "AGENTS.md is behind what greengate 6.25.2 generates" on commit in greengate. Does regenerating AGENTS.md and CLAUDE.md with the installed greengate clear the warning, and does it land?

## Look at

- `greengate --version` must report 6.25.2 or later.
- The generated block in `AGENTS.md` and `CLAUDE.md` at greengate `origin/main`.

## Answer looks like

A PR that carries only the regenerated `AGENTS.md` and `CLAUDE.md`, merged on green, with the commit no longer warning that AGENTS.md is behind.

## Done when

`greengate agents-md` run in a task worktree from `origin/main` leaves no diff, or the regenerated files are merged, and a commit in greengate no longer prints the "behind" warning.

## Resolution

