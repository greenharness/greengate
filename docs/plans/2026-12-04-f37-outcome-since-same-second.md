---
status: active
branch: prog/follow-ups/f37-outcome-since-same-second
repos: [greengate]
ticket: greengate:follow-ups/f37-outcome-since-same-second
phases: [1]
---
# f37: pin the same-second `since` rule

Accept the whole-second collision in `land_outcomes::window` rather than add a finer clock (a record-format change for a sub-second window). Add a doc note and a test pinning `at == since` as inside the window.

## Code review

- greengate: backend, lang:rust
