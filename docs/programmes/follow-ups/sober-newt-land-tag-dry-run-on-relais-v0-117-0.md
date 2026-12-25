+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: yes: greengate 6.25.2 refuses relais `v0.117.0` on branch commit `01a8b3b92` and names merge `2e2b46728` (relais PR #1280).

Yes. Run on 2026-12-25 with greengate 6.25.2 (carries f97, greengate#846 merge `e7b3fabfa`), in a fresh detached relais worktree on `origin/main` after `git fetch origin --tags`. The tag `v0.117.0` is on `01a8b3b92a58c3cf5f95a71b46aa243ffa433e01`, which is an ancestor of `origin/main` but not on its first-parent line; f97 catches exactly that case.

```
$ greengate land --dry-run --tag v0.117.0
greengate: land: v0.117.0 is on 01a8b3b92a58 (a branch commit), not on origin/main's first-parent line; tag its merge commit 2e2b46728328 instead
    git tag -d v0.117.0 && git tag v0.117.0 2e2b46728328f09d2389a822f2409bb40a62f7cf
refused -------..01a8b3b v0.117.0
exit 1
```

The named sha `2e2b46728328f09d2389a822f2409bb40a62f7cf` is relais's "Merge pull request #1280 from fredericrous/chore/release-v0.117.0", the release PR's merge commit. No follow-up needed. The relais tag itself was not moved (a tag is never re-pointed once pushed).

## Handoff

2026-12-23: held, dry run not run. The installed and latest release is v6.24.0, which lacks f97 (greengate#846, unreleased). Any release cut from `main` also carries f98, which the ticket `sage-coyote-release-greengate-after-t35-and-count-behind-bas` holds until greenharness/skills `t35` is closed; `t35` read `open` on skills `origin/main` at `ef608cc`. A release PR (#852, v6.25.0) was opened before that ticket landed, then closed unmerged: nothing tagged or published.

Next: once a release carrying f97 is installed (sage-coyote cuts it), in a fresh relais worktree after `git fetch origin --tags`, run `greengate land --dry-run --tag v0.117.0`. The tag is on `01a8b3b92a58c3cf5f95a71b46aa243ffa433e01`; the merge commit it should name is `2e2b46728328f09d2389a822f2409bb40a62f7cf` (relais PR #1280).
