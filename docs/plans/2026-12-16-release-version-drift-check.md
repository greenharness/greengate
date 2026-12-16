---
status: open
branch: prog/follow-ups/f33-release-guard-version-drift
repos: [greengate]
ticket: greengate:follow-ups/f33-release-guard-version-drift
---
# A release bump moves every file the release guard reads

## Goal

v6.3.0 was tagged and never published: `Cargo.toml` was bumped and
`greenharness.toml` `[extension] version` was not, and the release guard
refused at tag time. The next bump must fail before the tag.

## Phase 1

- `scripts/check-release-versions.py [root]`: exits 1 when `Cargo.toml`
  `[workspace.package] version` and `greenharness.toml` `[extension] version`
  differ (or either is unreadable); exit 0 and a one-line statement otherwise.
  Python 3.11+, stdlib only, run as `python3 -I`.
- `scripts/test_check_release_versions.py`: agreeing fixture passes, drifted
  fixture fails naming both versions, missing key fails, and the real tree
  agrees.
- Run by `make lint` and CI's `rust` job beside the other script tests.
- Not checked here: the `## v<version>` CHANGELOG heading, which legitimately
  does not exist until the release is cut (the guard still checks it).
