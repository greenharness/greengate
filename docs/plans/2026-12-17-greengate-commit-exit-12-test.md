---
status: open
branch: prog/mechanical-verbs/t09-greengate-commit-exit-12-test
repos: [greengate]
ticket: decisions:mechanical-verbs/t09-greengate-commit-exit-12-test
---
# Test greengate commit's exit 12 with a git that lies

## Goal

Programme goal G1: one commit verb replaces the hand
`git status; git add; git commit; git log -1` idiom.
Invariant: exit 12 is reached only when git reports success and HEAD did not
advance, and the test names that exit code.

## Phase 1

One test in `crates/greengate/tests/it/commit_verb.rs`. A stub `git` first on
PATH exits 0 for `commit` (skipping leading options such as
`--literal-pathspecs`) and execs the real git for everything else. The test
runs `greengate commit a.txt -m "feat: add a"` and asserts exit 12, the text
"HEAD did not advance", no sha or `--stat` output, and HEAD unchanged.
No production code changes.
