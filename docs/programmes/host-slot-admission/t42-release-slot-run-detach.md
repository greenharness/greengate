+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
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

## Resolution

gist: greengate 6.16.0 carries `slot run --detach` and `why` on timeout rows; installed here 2026-12-11 14:16 +0100 (13:16:57Z), live check passed.

- Release: greenharness/greengate#686 (version files, `## v6.16.0` collected
  from the fragment); tag `v6.16.0` on its merge commit `63e63e97`, pushed
  after main's CI on that commit and v6.15.2's Release run had both concluded
  `success`. v6.15.2 does not carry #684: it was tagged on its pull request's
  head.
- Release run 48789419842: `success` on its 6th attempt. Every job passed at
  once except `publish to npm`, which met Sigstore's `(500) unexpected result
  from transparency log` on five attempts, each on a different package or the
  root; each re-run of the failed job published more, and the last published
  `@greenharness/greengate@6.16.0`.
- Published: the GitHub release with its 14 assets; crates.io 6.16.0 for
  `greenharness-slots`, `greenharness-quiet`, `greengate-runtime`, `greengate`
  and `greengate-fleet`; the six npm platform packages and the root at 6.16.0;
  the Homebrew tap at 6.16.0.
- Install: `brew upgrade fredericrous/tap/greengate` (6.15.1 → 6.16.0) at
  2026-12-11T13:16:57Z, 14:16 +0100; `/usr/local/bin/greengate --version`
  prints `greengate 6.16.0`.
- Live check: `greengate slot run --detach -- sleep 1` exited 0 and printed
  `/tmp/greenharness-slots-501/detached/1796995024-6308.log`, whose lines are
  `slot run queued, pid 6333` and `slot run exited 0`.
- t41 counts from 2026-12-11 14:16 +0100. The install landed on 2026-12-11,
  so its `due` (2026-12-18) stands. This session did not edit t41 (a ticket
  session writes only its own ticket): the driver writes the install time
  into t41's Question.
- Learned: the workflow's message for a `TLOG_CREATE_ENTRY_ERROR` ("Sigstore
  already logs this exact tarball (409) ... release the next patch version")
  is printed for a 500 as well, and for a package npm accepted under two
  minutes earlier and does not list yet. Both were recovered here by
  re-running the failed job; 6.15.1 was abandoned on that message.
- Plan: `docs/plans/2026-12-11-greengate-6-16-0-release.md`.
