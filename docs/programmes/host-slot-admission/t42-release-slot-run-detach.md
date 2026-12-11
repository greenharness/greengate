+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# Release greengate with `slot run --detach`

## Question

[t39](t39-slot-run-moving-line-timeouts.md) merged in #684 (73a9e6fb) after
v6.15.1 was tagged, so the installed greengate has no `slot run --detach` and
its timeout rows carry no `why`. Cut the next greengate release (6.16.0, a
minor: a new flag), publish `greenharness-slots` if its version moves, install
it here, and live-check it. [t41](t41-count-slot-run-after-detach.md) counts
from this install.

## Look at

- `CHANGELOG.md` `## Unreleased` on origin/main (t39's entry, #684).
- The `tag-release` skill, and `greenbelay board --repo greengate` for another
  session's release branch (sessions have collided over release versions).
- t39's Resolution and `greengate slot run --help` on the installed binary.

## Answer looks like

- Tag `v6.16.0` (or whatever version is next on main) pushed after HEAD
  advanced, its Release run's `conclusion` success with assets attached, and
  crates.io carrying the matching `greenharness-slots`, if it moved.
- `greengate --version` prints it after `brew upgrade fredericrous/tap/greengate`.
- A live check: `greengate slot run --detach -- sleep 1` prints a log path
  whose file ends `slot run exited 0`.
- The install time written into t41's Question, and t41's `due` moved to a
  week after it if the install lands after 2026-12-11.
