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

## Handoff

2026-12-23: held, dry run not run. The installed and latest release is v6.24.0, which lacks f97 (greengate#846, unreleased). Any release cut from `main` also carries f98, which the ticket `sage-coyote-release-greengate-after-t35-and-count-behind-bas` holds until greenharness/skills `t35` is closed; `t35` read `open` on skills `origin/main` at `ef608cc`. A release PR (#852, v6.25.0) was opened before that ticket landed, then closed unmerged: nothing tagged or published.

Next: once a release carrying f97 is installed (sage-coyote cuts it), in a fresh relais worktree after `git fetch origin --tags`, run `greengate land --dry-run --tag v0.117.0`. The tag is on `01a8b3b92a58c3cf5f95a71b46aa243ffa433e01`; the merge commit it should name is `2e2b46728328f09d2389a822f2409bb40a62f7cf` (relais PR #1280).
