+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `cargo doc -D warnings` passes on the whole workspace

## Question

f24 (greengate#639) fixed greenharness-slots' private doc links and made CI's
`rust` job and `make lint` gate `cargo doc -D warnings` on slots and quiet
(the step "rustdoc (shared crates)"). The other crates still fail:
`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greengate-runtime -p
greengate -p greengate-fleet` gives 28, 2 and 1 errors: private links,
`[0]`-style unresolved links and unclosed HTML tags. Fix them and widen the
gate to the workspace.

## Look at

- `docs/programmes/follow-ups/f24-rustdoc-private-links.md`, its Resolution.
- The "rustdoc (shared crates)" step in `.github/workflows/ci.yaml` and the
  `lint` target in the `Makefile`.
- The output of the command above, crate by crate.

## Answer looks like

- A merged PR where `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
  --workspace` exits 0, and the CI step and `make lint` run it on the whole
  workspace.

## Resolution

gist: the whole workspace documents clean under `-D warnings`, gated in CI's `rust` job and `make lint`.

Comment-only fixes in 20 files: private links lose their brackets, index text (`[0]`, `argv[0]`) is escaped or code-spanned, pseudo-HTML sits in code spans, and the `line` link is disambiguated. CI's step is now `rustdoc (workspace)` and `make lint` runs the same `cargo doc --no-deps --workspace`. With a broken link in `greengate-runtime`, `cargo doc` exits 101 and `make lint` exits 2; the clean tree exits 0. Windows-only cfg docs are not checked (the gate runs on ubuntu). Plan: `docs/plans/2026-12-05-rustdoc-whole-workspace.md`.
