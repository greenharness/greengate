---
status: open
branch: prog/follow-ups/f256-greengate-500-then-409-reported-lost
repos: [greengate]
ticket: decisions:follow-ups/f256-greengate-500-then-409-reported-lost
---
# publish-npm.sh: keep the 500-then-409 outcome, write why

## Goal

Decide what `scripts/publish-npm.sh` prints for a Sigstore 500 followed by a
409 on a package `npm view` does not list, and make the test say why.

## Decision

Keep the current outcome; no script change.

- The 409 message does not say "lost" outright. It says the package is NOT on
  npm, asks for ONE re-run of the failed job a few minutes later (npm lists a
  version late), and only then names "release the next patch version". That is
  already the "different message" a possibly-held version needs.
- Reading the registry longer in place does not help: a read after 4 x 10 s is
  followed by the re-run, which reads again minutes later with a fresh job.
  A longer in-job wait costs job minutes (timeout-minutes is 30) for the same
  evidence the re-run gives.
- A 500 then 409 is indistinguishable from a plain 409: same tarball, same
  Sigstore answer, and only the registry's listing tells them apart.
- Publishing without provenance to rescue the version stays refused (f59).
- Unreadable registry stays a separate "re-run, no new version needed" path.

## Phase 1

- [ ] `scripts/test_publish_npm.sh`: replace the comment on the "500 then 409"
  case with the reason above. No assertion changes.

## Verification

`sh scripts/test_publish_npm.sh` and `dash scripts/test_publish_npm.sh` pass.
