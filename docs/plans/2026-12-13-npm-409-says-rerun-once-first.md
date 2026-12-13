---
status: active
branch: prog/follow-ups/f61-npm-500-then-409-says-next-patch
repos: [greengate]
ticket: greengate:follow-ups/f61-npm-500-then-409-says-next-patch
adrs: []
---
# An npm 409 says re-run once before a new version

## Picture

none: one message and its test assertions.

## Problem

Release run 48789419842 (v6.16.0) printed "NOT on npm ... Release the next
patch version" on a pure Sigstore 500 (its job logs hold no 409): attempt 1
for `linux-arm64-gnu`, attempt 2 for `win32-x64`, attempt 3 for
`linux-arm64-gnu` again. Each next re-run published them. f59's script
already treats a 500 as transient, so that case is fixed. What is left is a
409 after a 500 (or alone) on a package `listed()` does not see within its
about 30 s: npm listed a version about two minutes late in t42 and f60, so
the message can still send a person to burn a version while one more re-run
(whose publish answers "already published") would succeed.

## Decision

The message was wrong in a real case (the 500s above, since fixed by f59) and
is still too eager for the late-listing 409. Keep the exit 1 and the burn as
the last step (f59: a lost version stays burned), but the 409 message first
says: re-run the failed job once, a few minutes later; only a re-run that ends
on the same message means release the next patch version. No new retry loop:
a longer in-job wait costs runner minutes on every true loss.

## Change

`scripts/publish-npm.sh`: the 409 error and the header say so.
`scripts/test_publish_npm.sh`: the 409-absent and 500-then-409 cases assert
"re-run the failed job once" and "release the next patch version".

## Verification

`sh scripts/test_publish_npm.sh` -> `publish-npm: ok`, exit 0; actual: `publish-npm: ok`.

## Code review

unix
