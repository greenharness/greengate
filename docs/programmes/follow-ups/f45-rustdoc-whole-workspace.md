+++
type = "task"
mode = "afk"
status = "open"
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
