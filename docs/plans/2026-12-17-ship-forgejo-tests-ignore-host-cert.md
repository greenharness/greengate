---
status: open
branch: prog/follow-ups/f68-ship-forgejo-integration-tests-fail-on-main
repos: [greengate]
ticket: greengate:follow-ups/f68-ship-forgejo-integration-tests-fail-on-main
---
# The ship Forgejo tests ignore the host's client certificate

## Goal

Programme follow-ups: work noticed in greengate is closed by a merged change.
Five Forgejo tests in `crates/greengate/tests/it/ship.rs` fail on any machine
that exports `SSL_CLIENT_CERT` (this one does).

## Cause

`client_cert_from` reads `SSL_CLIENT_CERT` from the process environment, so
`ship` appends `--cert <pem>` to every curl argv. The fake curl in the test
fixture matches `*/status` against the whole argument string, which then no
longer ends in `/status`: it exits 9, every check read fails. The tests
inherit the variable because `Fixture::command` never clears it.

## Change

1. `Fixture::command` removes `SSL_CLIENT_CERT` from the child environment, so
   the tests do not depend on the host.
2. The fake curl matches `*/status` and `*/merge` with or without trailing
   arguments, so a configured certificate cannot hide a call.

## Verification

The five tests pass with `SSL_CLIENT_CERT` set and unset; `ship::` suite green.
