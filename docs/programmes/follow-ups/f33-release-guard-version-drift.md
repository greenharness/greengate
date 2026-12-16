+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
due = "2026-12-16"
+++
# A release bump moves every file the release guard reads

## Question

v6.3.0 was tagged and never published because `Cargo.toml` was bumped and `greenharness.toml` `[extension] version` was not; the guard refused at tag time (fixed by v6.3.1). What makes the next bump fail before the tag instead: a test or `make lint` check that `Cargo.toml` and `greenharness.toml` agree, or a bump script?

## Look at

- `.github/workflows/release.yaml` guard job (the three comparisons: `Cargo.toml`, `greenharness.toml`, a `## v<version>` heading in `CHANGELOG.md`).
- `Makefile` lint target, `scripts/`.
- The `tag-release` skill's version-files paragraph (skills PR 69).

## Answer looks like

A check that exits 1 when the two version files differ, run by `make lint` and CI, with a test that fails on a drifted fixture.

## Resolution

gist: `scripts/check-release-versions.py` exits 1 when `Cargo.toml` and `greenharness.toml` versions differ; `make lint` and CI's `rust` job run it and its drifted-fixture test.

The CHANGELOG heading is not checked before the tag: it does not exist until the release is cut, so the guard keeps that one.
