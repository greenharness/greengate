---
status: open
branch: prog/follow-ups/f256-greengate-500-then-409-reported-lost
repos: [greengate]
ticket: decisions:follow-ups/f256-greengate-500-then-409-reported-lost
plan-id: p-01MA1SY1CRD4XWNTDEJ51DA3YC
---
# publish-npm.sh: keep the 500-then-409 outcome, write why

## Review panel

none — approve if keeping the outcome and writing why is enough.
📍 greengate · 1 phase · next: Phase 1. Panel: backend (sonnet-5-5).
**Verdicts:** 2 approve-with-changes; 2 carried (cite script lines, comment may already say it).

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
- Before writing the comment, confirm the 4 x 10 s read, `timeout-minutes: 30` and the 409 wording against `scripts/publish-npm.sh` and the workflow file, and cite their `file:line` in the PR.
- Unreadable registry stays a separate "re-run, no new version needed" path.

## Phases

### Phase 1

- [ ] `scripts/test_publish_npm.sh`: replace the comment on the "500 then 409"
  case with the reason above. No assertion changes.

## Non-goals

No change to `scripts/publish-npm.sh` behaviour or messages.

## Code review
- greengate: none — comment only

## Verification

- `sh scripts/test_publish_npm.sh` and `dash scripts/test_publish_npm.sh`: input is the existing "500 then 409" case; expected is exit 0 with the same number of cases passing as on `main`; actual is recorded in the PR.
- `git diff -U0 -- scripts/test_publish_npm.sh | grep '^[+-][^+-]' | grep -v '^[+-][[:space:]]*#'` prints nothing, so only comment lines changed. `git diff --stat` shows no change to `scripts/publish-npm.sh`.

<!-- panel: repos=greengate reviewers=backend body-sha=c0aca3d2f696 -->
