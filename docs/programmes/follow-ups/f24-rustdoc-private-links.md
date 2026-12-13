+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `cargo doc -D warnings` fails on greenharness-slots' private links

## Question

`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots` fails on main with 29 existing private intra-doc link errors, so no plan can gate on it (host-slot-admission t31 scoped its check to the files it touched). Fix the links, or gate CI on them, or record why not.

## Look at

- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots` output.
- `docs/plans/2026-11-28-promote-caller-duty-doc.md` (its Verification note).

## Answer looks like

- The 29 errors fixed (public paths, `pub(crate)` items linked with backticks only, or `--document-private-items` where intended), and `-D warnings` doc clean for the crate, ideally as a CI step; merged through a PR.

## Resolution

gist: greenharness-slots' 3 private doc links are fixed, and CI's `rust` job and `make lint` now gate `cargo doc -D warnings` on slots and quiet.

On 2026-12-04, at origin/main cd64c6d9, the crate had 3 errors, not 29. The 29 was most likely `greengate-runtime`'s count (28 today). The three links pointed at private items: `Refusal::Bare` at `LEASE_WRITER_SINCE`, `record_wait_named` at `occupancy`, and `journal_path` at `journal_path_in`. In the first and last, the link now gives way to self-contained text. `occupancy` stays as inline code. `--document-private-items` was not used, because a private item is not part of the published API.

The gate is a `rustdoc (shared crates)` step in CI's `rust` job (`RUSTDOCFLAGS: -D warnings`, `cargo doc --no-deps -p greenharness-slots -p greenharness-quiet`), and the same line in `make lint`, with an echo header. `greengate-runtime` (28 errors), `greengate` (2) and `greengate-fleet` (1) are not clean yet. They are a follow-up filed through the repository inbox, and join the gate once clean.

Plan: `docs/plans/2026-12-04-rustdoc-private-links.md`.
