+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: `ship` now asks again: up to 3 merge rounds on a Forgejo 409/405 "try again later" or GitHub 405 "Base branch was modified", each pinned and read back (greengate ADR-0030).

Before this change it did not. A merge refused because a sibling merged first ended exit 12 `rejected` after one request, and the PR stayed open until `ship` ran again (no new push was needed for that). Forgejo 15's source showed a second form of the race. After a base moves, Forgejo re-tests every PR on it: its API reads `mergeable: false`, and a merge gets 405 "Please try again later". `ship` read that as `head-moved` or `rejected`.

Now `ship` runs up to 3 rounds (re-read, merge pinned to the judged head, read back), 5 s then 7.5 s apart, inside its 595 s deadline. A green PR that loses the race merges with no new push. That is shown end to end through the binary with a fake `curl` that answers the first merge 409 (`PushRejected`): exit 0, 2 requests, both pinned. Exit 12 after the rounds means three refusals in a row. 130 and 143 still mean a signal before any merge request. Documented in `docs/ship.md` ("Losing a race with a sibling merge"). Plan: `docs/plans/2026-12-21-ship-retries-a-lost-merge-race.md`.

decided-by: agent (ADR-0080): the retry bound (3 rounds), and replacing ADR-0023's one-request rule with greengate ADR-0030.
