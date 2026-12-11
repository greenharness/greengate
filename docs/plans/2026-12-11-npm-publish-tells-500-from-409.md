---
status: active
branch: prog/follow-ups/f216-greengate-npm-sigstore-500-not-lost
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f216-greengate-npm-sigstore-500-not-lost
---
# npm publish tells a Sigstore 500 from a lost version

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
2. Before anything else that is not auth, ask the registry (`npm view
   pkg@ver version`, retried a few times: npm lists a new version late). Listed:
   continue.
3. `(409) an equivalent entry already exists` and not listed after the wait:
   lost, print "Release the next patch version", exit 1.
4. `(500)` / 5xx from the transparency log, `TLOG_CREATE_ENTRY_ERROR` without a
   409, `ETIMEDOUT`, `ECONNRESET`, `E5xx`: retry publish with backoff (up to 5
   tries), re-checking the registry after each failure; after the last, fail
   with a message that says re-running the job is safe and a new version is not
   needed.
5. E403/E404/ENEEDAUTH: trusted-publisher message (unchanged).

## Verification

`scripts/test_publish_npm.sh` runs the script over stubbed npm with recorded
outputs: a 500 then success; a 500 five times (fails, no "next patch"); an
accepted-but-unlisted package (listed on the third view); a 409 on a listed
package (continues); a 409 on an absent one (the only "next patch version");
auth errors. Wired into ci.yaml and `make lint`. Red proof: the old
classification fails the 500 cases.

## Release

The change is released with the next greengate release, cut by the person's
usual release flow; this PR does not tag.
