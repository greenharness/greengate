---
status: active
branch: prog/follow-ups/f59-npm-publish-recovers-without-new-version
repos: [greengate]
ticket: greengate:follow-ups/f59-npm-publish-recovers-without-new-version
adrs: []
---
# A lost npm version stays burned

## Picture

none: one message and one test assertion.

## Problem

6.15.1 lost `greengate-linux-arm64-gnu`: Sigstore logged the tarball (409), npm
never stored it. Can the job recover without a new version?

## Decision

No: path (b), the version burn stays the rule. Retrying the store step alone
is impossible (`npm publish --provenance` logs first and the log answers 409
for the same bytes forever). Publishing the one package without provenance
would work mechanically, but leaves an unattested package inside a release
whose siblings are attested, so no installer can tell a missing attestation
from a downgrade, and the log entry names bytes npm never held. The cost of a
burned patch version is one release run.

## Change

`scripts/publish-npm.sh` states the reason in its header and its 409 error
adds "do not publish it without provenance". `scripts/test_publish_npm.sh`
asserts the line on the 409-absent case.

## Verification

`sh scripts/test_publish_npm.sh` -> expected `publish-npm: ok`, exit 0; actual: `publish-npm: ok`. On the 409-absent case the script exits 1 and prints "Do not publish it without provenance"; removing that line makes the case fail with `no 'without provenance'`.

## Code review

unix
