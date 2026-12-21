+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Does `greengate ship` merge a green PR that loses a race with a sibling merge?

## Question

From homelab t162. On 2026-12-11 Forgejo's scheduled merge lost a race with a sibling merge (`PushRejected`, "incorrect old value provided", PR 1675) and dropped its schedule, so the all-green PR stayed open until a new push. homelab's scheduler is gone; a session now merges with `greengate ship`. When `ship`'s merge call is rejected because a sibling merged first, does it retry (or re-read the head and merge again) without a new push, or does it exit with the PR still open?

## Look at

- `greengate ship`'s merge path: how it reads a 409 or `PushRejected` from the Forgejo merge call, and its exit codes (12 is a foreign merge).
- A test or a live run: two green PRs on one base, merged back to back.

## Answer looks like

The observed result of two green PRs shipped at once, with the exit code and whether the second merged with no new push. If it does not, a fix with a test.

## Done when

A green PR that loses the race merges through `ship` with no new push, or `docs/` says it does not and names the retry.
