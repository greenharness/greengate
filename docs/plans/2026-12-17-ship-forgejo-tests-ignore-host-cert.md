---
status: done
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
   arguments.

3. `zero_checks_on_a_dirty_pull_request_exit_12` waited `--wait 5` (100 ms at
   the test's 20 ms unit). A round that starts at the cap makes one forge call
   and skips the conflict read (the t10 contract, `ship_run.rs`), so on a host
   where two process spawns take over 100 ms the test saw exit 75. It now
   waits 60 units; the contract is unchanged.

## Verification

Seen before the change, with `SSL_CLIENT_CERT=~/.config/mtls/daddyshome-client.pem`
exported: `a_forgejo_green_pr_with_the_gate_on_merges_once…`,
`a_forgejo_remote_with_the_gate_unset_reads_the_checks_then_refuses_only_the_merge`
and `a_forgejo_red_pr_with_the_gate_unset_exits_10_not_1` failed with
"check read failed (5/5)" (the fake curl exited 9 on `…/status --cert …`);
the other two Forgejo cases fail the same way.
`cargo test -p greengate --test it -- ship::` after the change: 22 passed,
twice with the variable exported and once with it unset
(`env -u SSL_CLIENT_CERT`). Change 2 only loosens the fake's patterns; no test
sets a certificate on purpose, so the claim is not exercised separately.
