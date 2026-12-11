---
status: active
branch: prog/follow-ups/f216-greengate-npm-sigstore-500-not-lost
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f216-greengate-npm-sigstore-500-not-lost
plan-id: p-01M9K9HYK0FXVFGAYC74Y9WRXP
---
# npm publish tells a Sigstore 500 from a lost version

## Review panel

(pending)

## Picture

```
npm publish fails
  |-- already published ----------> continue
  |-- npm view lists it (retried) --> continue
  |-- 409, not listed ------------> exit 1: release next patch
  |-- 5xx / network --------------> backoff, retry x5, then exit 1: re-run
  '-- 403/404/auth ---------------> trusted-publisher message
```

The picture shows how a failed `npm publish` is classified, first match wins.

## Problem

`release.yaml`'s `publish to npm` step treats `TLOG_CREATE_ENTRY_ERROR` like
Sigstore's `(409) an equivalent entry already exists`, and prints "Release the
next patch version" for both. In 6.16.0 a plain `(500) unexpected result from
transparency log` hit five attempts, and npm once accepted a package it did not
list yet. A 500 is transient and a 409 on an absent package is the only lost
version.

## Change

One phase, one PR. The per-package publish moves from the workflow into
`scripts/publish-npm.sh <dir>` (env: `DIST_TAG`; stubs `PUBLISH_NPM_NPM`,
`PUBLISH_NPM_SLEEP` for the test). The workflow's explicit package list stays
in the workflow (`npm_packaging.rs` reads it) and calls the script.

Classification of a failed `npm publish`, in order:

1. "cannot publish over" / "previously published" / EPUBLISHCONFLICT: already
   published, continue (unchanged).
2. After the auth check (5 below, run first so an auth error does not wait on views), ask the registry (`npm view
   pkg@ver version`, retried a few times: npm lists a new version late). Listed:
   continue.
3. `(409) an equivalent entry already exists` and not listed after the wait:
   lost, print "Release the next patch version", exit 1.
4. `(500)` / 5xx from the transparency log, `TLOG_CREATE_ENTRY_ERROR` without a
   409, `ETIMEDOUT`, `ECONNRESET`, `E5xx`: retry publish with backoff (up to 5
   tries), re-checking the registry after each failure; after the last, fail
   with a message that says re-running the job is safe and a new version is not
   needed.
5. E403/E404/ENEEDAUTH: trusted-publisher message (unchanged; checked first).

A registry read that itself fails (not an E404) is never taken as "not listed":
the step ends with the re-run message, not "next patch version".

Known ambiguity: the log may record an entry before answering 500, so a retry
can then meet a 409 on an unlisted package. That is reported as the lost
version (the entry is real and the tarball is the same); a test pins it.

## Verification

`scripts/test_publish_npm.sh` runs the script over stubbed npm with recorded
outputs: a 500 then success; a 500 five times (fails, no "next patch"); an
accepted-but-unlisted package (listed on the third view); a 409 on a listed
package (continues); a 409 on an absent one (the only "next patch version");
a 500 then a 409 on an unlisted package (lost); auth errors. Wired into ci.yaml and `make lint`. Red proof: the old
classification fails the 500 cases.

## Budget and rollback

Worst case for one package is about 6 min (200 s backoff plus 5 registry
checks of 30 s); the first package to exhaust its retries fails the job. The
job's `timeout-minutes` goes from 20 to 30; a cancelled job is safe to re-run.
Rollback: revert the PR; no state is written; published versions are unaffected.

## Release

The change is released with the next greengate release, cut by the person's
usual release flow; this PR does not tag.



## Phases

- [ ] Phase 1 — script, test, wiring: `scripts/publish-npm.sh`, `scripts/test_publish_npm.sh`, `.github/workflows/release.yaml`, `.github/workflows/ci.yaml`, `Makefile`

## Non-goals

No tag or release here; no change to the package list or dist-tag logic.

## Code review
- greengate: backend, platform (unix left out: CI-only script, no installed binary or CLI output)

<!-- panel: repos=greengate -->
