+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# `cargo doc -D warnings` fails on greenharness-slots' private links

## Question

`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots` fails on main with 29 existing private intra-doc link errors, so no plan can gate on it (host-slot-admission t31 scoped its check to the files it touched). Fix the links, or gate CI on them, or record why not.

## Look at

- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots` output.
- `docs/plans/2026-11-28-promote-caller-duty-doc.md` (its Verification note).

## Answer looks like

- The 29 errors fixed (public paths, `pub(crate)` items linked with backticks only, or `--document-private-items` where intended), and `-D warnings` doc clean for the crate, ideally as a CI step; merged through a PR.
