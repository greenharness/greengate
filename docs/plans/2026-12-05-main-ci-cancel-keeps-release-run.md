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

- Input: `ruby -ryaml -e 'puts YAML.load_file(".github/workflows/ci.yaml")["concurrency"]'` (YAML parse of the workflow). Expected: exit 0 and the two expressions. Actual: recorded under Outcome.
- Semantics, per GitHub's concurrency documentation: the group may use `github` context expressions; a group keeps one running and one pending run, so the sha makes main's groups unique per commit. Expected on main: group `ci-refs/heads/main-<sha>`, cancel false. Expected on a PR: group `ci-refs/pull/N/merge`, cancel true. The first main push after the merge shows the first; a second PR push shows the second.

## Code review

Declared code review for greengate: none — a one-expression workflow change.

## Outcome

Actual: the ruby parse exited 0 and printed `group` = `ci-${{ github.ref }}${{ github.ref == 'refs/heads/main' && format('-{0}', github.sha) || '' }}` and `cancel-in-progress` = `${{ github.ref != 'refs/heads/main' }}`.
