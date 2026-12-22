+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Exercise the Forgejo templates' evidence paths the f89 canary skipped

## Question

f89 (greengate#830) ran the host-mode canary of the go, python and rust Forgejo templates green, `sign` and `evidence` included. Its tag was pushed after every `sign` had finished, and every note was present and signed, so three `evidence` paths never ran: waiting for a note that lands late, refusing a missing note or one not signed by `ci@main`, and skipping a test that a `pre-push-*` note already covers. Does each behave as the templates intend on this Forgejo's `ubuntu-latest`?

## Look at

- f89's Resolution: the scratch setup (user-space toolchains, the zig `cc` wrapper for rust, the throwaway `ATTEST_SIGNING_KEY` and `allowed_signers` line) and "Not exercised".
- f75 and f79: why the canary is host-mode and the scratch repository is under `fredericrous`.
- The `evidence` job and the `sign evidence` snippet in `templates/ci/forgejo/{go,python,rust}.yaml`.
- `forgejo-recipes` for the API and for reading a job log.

## Answer looks like

Runs in a private scratch repository under `fredericrous`, set up as in f89, one per path: a `v*` tag pushed while `sign` is still running (the evidence job waits, then passes); a tag whose tree has no `ci@main` note, and one whose note is signed by a key outside `allowed_signers` (the evidence job refuses, naming the cause); a tree carrying a signed `pre-push-*` note for a test (that test is skipped). Record each job's conclusion and the log line showing the path taken. Delete the scratch repository afterwards. The published templates are not changed unless a path misbehaves, and then the defect is the finding.

## Done when

Each of the three paths has a recorded run with its conclusion and log evidence, or a recorded reason it cannot run on this fleet.
