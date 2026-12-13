---
status: active
branch: prog/follow-ups/f61-npm-500-then-409-says-next-patch
repos: [greengate]
ticket: greengate:follow-ups/f61-npm-500-then-409-says-next-patch
adrs: []
plan-id: p-01M9RRXHPYFSTXJNN8RHDSPD1T
---
# An npm 409 says re-run once before a new version

## Review panel

👉 **Decide:** none — approve if one re-run before burning a version is the right order.
📍 greengate · 1 phase · next: Phase 1. Panel: backend (sonnet).
**Changed by review:** Verification names the cases and the listed-case re-run check.
**Verdicts:** 1 approve-with-changes; 2 carried; words 305 → 340.

## Picture

none: one message and its test assertions.

## Problem

Release run 48789419842 (v6.16.0) printed "NOT on npm ... Release the next
patch version" on a pure Sigstore 500 (its job logs hold no 409): attempt 1
for `linux-arm64-gnu`, attempt 2 for `win32-x64`, attempt 3 for
`linux-arm64-gnu` again. Each next re-run published them. f59's script
already treats a 500 as transient, so that case is fixed. What is left is a
409 after a 500 (or alone) on a package `listed()` does not see within its
about 30 s: npm listed a version about two minutes late (t42 run 48789419842, f60), so
the message can still send a person to burn a version while one more re-run
(which then continues) would succeed.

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

## Phases

- [x] Phase 1 — message and test: `scripts/publish-npm.sh`, `scripts/test_publish_npm.sh`

## Verification

`sh scripts/test_publish_npm.sh` -> `publish-npm: ok`, exit 0; actual: `publish-npm: ok`. Cases: 409 absent and 500-then-409 print "re-run the failed job once" and "release the next patch version" (exit 1); persistent-500 and unreadable-registry cases still print no "next patch version". The re-run claim is the 409-on-listed case (same 409 output, package listed, exit 0).

## Non-goals

No longer in-job wait; no unattested publish (f59).

## Code review

- greengate: none — no reviewed file type (a shell script and its test)

## Implementation review

- implementation-review: approve-with-changes; 4 findings fixed (re-run wording, header wrap, listed-case assertion, phase ticked).
<!-- panel: repos=greengate reviewers=backend body-sha=856ae6947b4b -->
