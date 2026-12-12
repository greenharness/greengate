+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# The `pre-push-audit-rust` record ignores `.cargo/audit.toml`

## Question

From relais f53: the `pre-push-audit-rust` result is cached in git notes for 24 hours, keyed on the commit's `Cargo.lock` alone. A change to `.cargo/audit.toml` (an ignore added or removed) leaves `Cargo.lock` unchanged, so a land within a day replays the old warning, or hides a new one. Should `.cargo/audit.toml` be part of the key?

## Look at

- The `audit-rust` check and its record key in the greengate source.
- relais PR #803, whose own land printed the old chrono warning.

## Answer looks like

A key that includes the contents of `.cargo/audit.toml`, with a test that changing it invalidates a cached record, or the reason it stays out.
