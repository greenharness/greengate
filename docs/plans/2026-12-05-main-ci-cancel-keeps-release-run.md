---
status: active
branch: prog/follow-ups/f49-main-ci-cancel-drops-release-run
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f49-main-ci-cancel-drops-release-run
---
# f49: a merge to main keeps the run a release waits on

## Context

`ci.yaml` used `group: ci-${{ github.ref }}` with `cancel-in-progress: true`, so a merge to main cancelled the run for the previous main commit, the run a release waits on.

## Decision

Main's group carries the sha and `cancel-in-progress` is false on main. Both are needed: a group keeps one running and one pending run and drops older pending ones even without cancel-in-progress. PR refs keep the old group and cancel.

## Verification

- The workflow file still parses as YAML.
- Documented semantics: on `refs/heads/main` the group is `ci-refs/heads/main-<sha>`, unique per commit, cancel false; on `refs/pull/N/merge` the group is `ci-refs/pull/N/merge`, cancel true.

## Code review

Declared code review for greengate: none — a one-expression workflow change.
