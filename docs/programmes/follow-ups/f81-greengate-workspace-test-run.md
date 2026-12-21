+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Run the full greengate workspace test suite after the marked-block change

## Question

f346 (greengate#805) ran `cargo test -p greengate --test it ci_` (69 passed) and the runtime `ci_snippets` tests (9 passed). Its full workspace run did not finish within the tool's time limit, so it was not completed. The f346 plan's Verification names that run.

## Look at

- The f346 plan's Verification section, in the greengate repository's `docs/plans/`.
- Greengate's `Makefile` or CI workflow for the workspace test command.

## Answer looks like

The full greengate workspace test run finishes with its conclusion read explicitly (passed or failed, with the failing test names if any), run in the background with a long timeout, on the merged `main` at or after `ea547f2`.

## Resolution

Open.
