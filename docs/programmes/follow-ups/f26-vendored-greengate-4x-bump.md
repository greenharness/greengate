+++
type = "task"
mode = "afk"
status = "closed"
due = "2026-12-03"
blocked_by = []
repos = ["duro-app", "duro-design-system", "greenrack"]
+++
# Bump the vendored greengate 4.x in three repositories

## Question

From host-slot-admission t15 phase 3 (greengate 6.2.0 refuses a bare
`GREENHARNESS_HOST_SLOT=held`): duro-app, duro-design-system and greenrack
still pin `@greenharness/greengate` `^4.11` (lockfiles 4.11.0). A 4.x
holder exports bare `held`, so a 6.2 reader under it now queues for its own
slot instead of running nested. The t15 gate saw no `marker_bare` row from
them in its window, but each repository bumps to `^6.2` in its own PR, as
the plan's Verification answers a 4.x writer.

## Look at

- Each repository's `package.json` and lockfile, and its `prepare:
  greengate init` (a worktree install re-bakes the hooks).
- amont `docs/plans/2026-11-26-held-marker-names-live-lease.md`, Decision
  log 2026-11-30.

## Answer looks like

- One merged PR per repository moving `@greenharness/greengate` to `^6.2`,
  with the lockfile resolving 6.2.x and the hooks reinstalled.
- `waits.jsonl` shows no `marker_refused` row with reason `bare` from a
  commit in those repositories after the bump.

## Resolution

gist: duro-app and greenrack now pin `@greenharness/greengate` `^6.11.0` (lockfiles 6.11.0, hooks re-baked, AGENTS.md regenerated); duro-design-system is a symlink to the greenrack checkout, so it is the same repository and needed no PR of its own.

- greenrack: https://github.com/greenharness/greenrack/pull/263 (merged)
- duro-app: https://github.com/fredericrous/duro-app/pull/208 (merged)
- Not checked at close: `waits.jsonl` shows no `marker_refused` row with reason `bare` from these repositories after the bump; it needs a window of commits, so read it with the next count (f35).
