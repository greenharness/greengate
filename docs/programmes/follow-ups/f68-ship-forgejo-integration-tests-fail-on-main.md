+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Five Forgejo tests in crates/greengate/tests/it/ship.rs fail on main

## Question

greengate#755 (the `ship --wait` contract, decisions t10) reported five
Forgejo integration tests in `crates/greengate/tests/it/ship.rs` failing the
same way on an untouched `main` checkout, and left them alone. t10 reported
that its 46 unit tests in `ship_run` pass. Find out why the five fail
(environment, fixture or a real regression) and make them pass, or record why
they cannot run here.

## Look at

- decisions t10's Resolution, "Tests" (the report; the five names are in the
  PR #755 description and the test file's `forgejo()` cases)
- The stubbed Forgejo remote `forgejo()` in `crates/greengate/tests/it/ship.rs`,
  which seeds fake state files, and the five cases that use it

## Answer looks like

Either a merged greengate PR where the five pass on CI and locally, with the
cause recorded in the PR, or a Resolution that names the environment
requirement the tests need and where it is checked.

## Resolution

gist: the ship tests inherited the host's `SSL_CLIENT_CERT`, which added `--cert` to every curl call and defeated the fake curl's `*/status` match; the tests now clear it.

An environment cause, not a regression. `client_cert_from` reads `SSL_CLIENT_CERT`; any machine that exports it (this one does) made `Fixture::command` pass it to `ship`, which appended `--cert <pem>` to each curl argv. The fake curl matched `*/status` on the whole argument string, so the status read exited 9 and every check read failed (exit 1 instead of 0 or 10). The fix clears the variable in `Fixture::command` and lets the fake curl's `*/status` and `*/merge` patterns take trailing arguments. One more test, `zero_checks_on_a_dirty_pull_request_exit_12`, was a timing flake of the same file: `--wait 5` is 100 ms at the test's 20 ms unit, and a round that starts at the cap skips the conflict read by design (t10), so it saw exit 75 on a loaded host; it now waits 60 units. All 22 `ship::` tests pass with the variable set and unset. Follow-up: none.
