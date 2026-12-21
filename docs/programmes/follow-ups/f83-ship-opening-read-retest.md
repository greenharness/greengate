+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Does `ship`'s opening read handle a Forgejo PR that is still being re-tested?

## Question

f77 (greengate#803) made `ship` ask again, up to 3 merge rounds, when a merge is refused with a Forgejo 409/405 "try again later" or a GitHub 405 "Base branch was modified". Its answer left the opening read open: after a base moves, Forgejo re-tests every PR on it, and the API reads `mergeable: false` until the re-test ends. Does `ship`'s first read of the PR, before any merge request, take that state for `head-moved` or `rejected` and exit, instead of waiting for the re-test?

## Look at

- `greengate ship`'s opening PR read and how it judges `mergeable: false` (`docs/ship.md`, "Losing a race with a sibling merge"; greengate ADR-0030).
- The f77 fake-`curl` test, which covers the merge call, not the opening read.

## Answer looks like

Whether the opening read waits or exits on a PR under re-test, shown by a test with a fake `curl` that answers `mergeable: false` first and true after. If it exits, a fix with that test.

## Done when

A green PR still being re-tested merges through `ship` with no new push, or `docs/ship.md` says it does not and names the wait.
