+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The promote off switch's unset line, caller doc and error text need fixes

## Question

The promote off switch (t23, #541) has four gaps that its callers and docs
will hit: the unset command, the caller contract, the error text, and a
duplicated plan. Which of them does one change fix, and does t24 depend on
the caller contract?

## Look at

- `CHANGELOG.md` and `docs/host-slots.md`: both give only
  `git config --global --unset greengate.hostPromote`. A value set with
  `--system` needs `--system --unset`.
- The `promote_in_waiting` doc comment: it should say that callers check the
  switch first. t24 needs this stated.
- `PromoteError`'s Display: it no longer prints its cause, so callers should
  use `one_line()`.
- `docs/plans/2026-11-27-promote-off-switch.md`: its duplicated sections need
  repairing.

## Answer looks like

Each of the four fixed in one merged change, or named `deliberate: <reason>`:
the docs show both unset forms, the caller contract is written on
`promote_in_waiting`, the Display output carries the cause through
`one_line()`, and the plan has no duplicated sections.

## Resolution

gist: both unset forms (and the env undo) are documented; the caller contract was already on main and t24 does not need it; `PromoteError`'s rustdoc points to `one_line()`; the old plan's glued line is split.

All four answered in one change (plan
[2026-12-04-promote-off-switch-docs.md](../../plans/2026-12-04-promote-off-switch-docs.md)):

- **Unset.** `docs/host-slots.md` ("Turning it off") now gives one undo line per
  `set by:` source: `git config --global --unset`, `sudo git config --system
  --unset`, and `unset GREENGATE_HOST_PROMOTE`. It also covers precedence: a
  `--global` value hides a `--system` one, so list every value with
  `--show-origin --get-all` and confirm each scope with `--get`. It says that
  exit 5 means the scope is empty, or holds several values (`--unset-all`).
  `docs/configuration.md` and the released v6.0.0 note in `CHANGELOG.md` give
  both forms. Each form was checked against scratch `GIT_CONFIG_GLOBAL` and
  `GIT_CONFIG_SYSTEM` files.
- **Caller contract.** This was already written on `promote_in_waiting`,
  `promote_in` and `promote_off` in bd7a0c28, before this ticket ran. t24
  does not depend on it: relais moves its jobs only through
  `greengate slot promote`, which resolves the switch before the crate (see
  t24's Resolution).
- **Display.** greengate's only caller already printed `one_line()`. The `Io`
  variant's rustdoc now says that Display leaves out the cause and links
  [`PromoteError::one_line`]. The stale `PromoteError::cause` name in the
  impl comment is gone.
- **Plan.** #552 had already removed the duplicated body. The Phase 2 close-out
  bullet, which was glued onto the `<!-- panel -->` comment, now sits on its own
  line under `## Implementation review`, and the comment is the last line again.
