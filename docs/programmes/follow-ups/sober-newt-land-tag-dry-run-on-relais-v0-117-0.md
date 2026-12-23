+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# `land --tag` dry run on relais v0.117.0 names its merge

## Question

f97 (greengate#846) was not tried on the incident that prompted it. Run on a release of greengate carrying f97, in a fresh relais worktree after `git fetch`: does `greengate land --dry-run --tag v0.117.0` refuse the tag on `01a8b3b92` and name the release PR's merge commit on relais `main`?

## Look at

- relais tag `v0.117.0` (on `01a8b3b92`) and its release PR's merge commit on `origin/main`.
- `greengate --version` must be a release carrying f97.

## Answer looks like

The dry run's output, and a yes or no; on no, the wrong sha or the pass, with a follow-up filed here.

## Done when

The dry run has run against relais `v0.117.0` and its result is recorded in the Resolution.
