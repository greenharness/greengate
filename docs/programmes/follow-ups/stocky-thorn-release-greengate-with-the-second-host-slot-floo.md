+++
type = "task"
mode = "afk"
status = "open"
blocked_by = ["curly-hound-relais-takes-the-second-host-slot-floor"]
repos = ["greengate"]
+++
# release greengate with the second host slot floor

## Question

Cut the next greengate release, which carries the second host slot floor (greengate#870; the plan says "No release in this PR: it goes out with the next greengate release"), once curly-hound has landed in relais. Until relais takes the new `greenharness-slots` API, relais's build breaks on that release when resolved without `--locked`. Cut it with the `tag-release` skill: commit, check that HEAD advanced, tag, push the tag, then verify the published artifact.

## Look at

- `docs/plans/2026-12-24-second-host-slot-floor.md` (Decision log, Mixed clients)
- the `tag-release` skill
- this map's Handoff, for the last release's cadence

## Answer looks like

The next release tag is pushed and its artifact verified, and its release notes name the floor and `greengate.hostSecondSlot 0` as the off switch.
