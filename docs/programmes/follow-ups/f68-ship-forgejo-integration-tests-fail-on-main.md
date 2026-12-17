+++
type = "task"
mode = "afk"
status = "open"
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
