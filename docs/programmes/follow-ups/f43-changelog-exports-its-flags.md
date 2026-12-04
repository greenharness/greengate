+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# `changelog` exports its own flag list, as f12 did for `slot`, `land` and `test-selected`

## Question

f12 (greengate#636) made `slot`, `land` and `test-selected` export their
flag lists so the top-level allowlist in `crates/greengate/src/main.rs`
(`known_flags`) cannot fall behind them. `changelog` still parses its own flags
(`collect` refuses an unknown one, `check` parses `--base`) while its list lives
in `known_flags`. Move it to `changelog.rs` the same way, so a new `changelog`
flag cannot be hidden by the allowlist.

## Look at

- `docs/programmes/follow-ups/f12-slot-flag-allowlist.md`, its Resolution.
- `known_flags` in `crates/greengate/src/main.rs` and the `changelog` arm.
- The `changelog` module's argument parsing.

## Answer looks like

- A merged PR where `known_flags` reads `changelog`'s list from the module, with
  a test that every flag the module parses is accepted at the top level.
