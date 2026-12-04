---
status: done
plan-id: p-01M8Z1F07UVRUNSNAPSHOT00001
branch: prog/follow-ups/f07-uv-run-in-push-snapshot
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f07-uv-run-in-push-snapshot
---
# f07: `uv run` in a push snapshot reaches the source venv

## Context

Under `testPushedTree` the pytest gate probes `uv run --no-sync pytest` in the
checkout, then runs it with the snapshot as working directory, where `uv`
makes an empty `.venv` and runs a `PATH` pytest. In a rehearsal the probe
itself ran in the snapshot.

## Change

- In a snapshot, a `uv run` argv gets `UV_PROJECT_ENVIRONMENT` set to the first
  borrowed venv (the same list f05 reads) that holds `pytest` and lies outside
  the snapshot.
- In a rehearsal the probe runs from the source worktree, not the snapshot.
- f05's `PYTHONPATH` is unchanged.

## Verification

An integration test with a `uv` shim on `PATH` shows the shim sees the source
`.venv`; it fails without the change. `cargo test -p greengate --test it
pytest_gate` passes, including `uv_run_in_a_push_snapshot_uses_the_source_checkouts_venv`.

## Review panel

Single-file runtime change, test-backed; the ticket's answer shape named the
design. No panel round beyond the implementation review.

Observed: without the change the shim printed `UVENV=` (empty) and the test
failed; with it the shim names the source `.venv` and the test passes. By reading only (no test): an
already-set `UV_PROJECT_ENVIRONMENT` is left alone, and a snapshot with no
qualifying venv warns. The rehearsal probe-root change has no test of its own
(a rehearsal needs a live worker); it is covered only by reading.
