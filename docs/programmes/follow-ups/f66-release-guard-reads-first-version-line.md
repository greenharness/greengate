+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# The release guard and the drift check read `Cargo.toml` differently

## Question

The release guard (`.github/workflows/release.yaml`) reads the first `^version = ` line of `Cargo.toml`; `scripts/check-release-versions.py` (f33) reads `[workspace.package] version` by key. They agree today. Should the guard read the same table key, so the two cannot split if a `version = ` line is added above `[workspace.package]`?

## Look at

- The `guard` job's `grep -m1 '^version = ' Cargo.toml`.
- `scripts/check-release-versions.py` and its test.

## Answer looks like

The guard and the check reading the version the same way, with a test that fails when a stray `version = ` line precedes the table, or a Resolution saying why one line is enough.
