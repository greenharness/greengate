# Full reviews: f19, promote off switch docs

Reviews of [2026-12-04-promote-off-switch-docs.md](2026-12-04-promote-off-switch-docs.md).

## Round 1 (sonnet-5-5)

- **backend**: approve-with-changes (16k, 15 s). 1 medium, Goal count
  contradicts the Picture: accepted. 2 medium, `cargo doc -D warnings`:
  rejected, since f24's private doc-link errors fail it on main. 3 low,
  heading check: accepted. 4 low, note only.
- **lang:rust**: approve-with-changes (18k, 22 s). 1 medium, CHANGELOG grep
  misses a wrapped command: rejected in favour of tui 3, which keeps commands
  unwrapped. 2 low, `///` on the `Io` variant and the stale
  `PromoteError::cause` name: accepted. 3 low, sudo and which scope: accepted
  (merged). 4 low, `cargo doc` without `-D warnings` plus an href check:
  accepted.
- **tui**: approve-with-changes (13k, 11 s). 1 medium, literal sudo line:
  accepted. 2 medium, read `set by:` and confirm with `--get`: accepted
  (merged). 3 low, commands unwrapped: accepted. 4 low, optional: no edit.
- **unix**: approve-with-changes (14k, 15 s). 1 medium, precedence and
  `--show-origin --get-all`: accepted (merged). 2 low, exit 5: accepted.
  3 low, scratch `GIT_CONFIG_GLOBAL`: accepted. 4 low, `grep -c`: accepted.

## Round 2 (sonnet-5-5, resumed)

- **backend**: approve-with-changes (22k, 9 s). Every round-1 finding
  resolved. New low: test the precedence with both scopes set. Carried into
  implementation.
- **lang:rust**: approve (21k, 8 s). Every finding resolved. Optional note: a
  `sort | uniq -d` over the headings makes the check mechanical.
- **tui**: approve-with-changes (16k, 11 s). New low: `--unset` also exits 5
  on several values (`--unset-all`). New low: test both scopes. Both carried.
- **unix**: approve-with-changes (17k, 11 s). New low: confirm per scope,
  because plain `--get` reads a repo-local value. Carried.

## Codex (final)

- approve-with-changes. 1 medium: `set by: GREENGATE_HOST_PROMOTE=0` needs
  `unset GREENGATE_HOST_PROMOTE`, since clearing git leaves the env override.
  Carried. 2 medium: the href check could pass on method navigation, so check
  the `Io` variant's own doc text and link. Carried.
