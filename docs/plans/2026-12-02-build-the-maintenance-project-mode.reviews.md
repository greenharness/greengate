# Full reviews: Build the Maintenance project mode

All seats ran on sonnet. Round 1 on body `6f9b3e6b0b7d`, round 2 on
`7aa6673b4aac`, backend's final re-run on `17b3d4747189`.

## Round 1

- **architect**, approve-with-changes (23k, 26 s). 1 medium: the Phase 1
  file list named `GREENGATE_TREE` (accepted). 2 medium: the drop's "not
  skipped" predicate belongs in `project_mode.rs`, shared with t09's drop
  (accepted). 3 low: the scope column must cover every extension under
  `crates/` (carried into the switch plan). 4 low: the switch needs a
  minimum greengate version (carried into the switch plan).
- **backend**, approve-with-changes (27k, 40 s). 1 medium: the same variable
  name (accepted). 2 medium: the `rehearse` env check had no expected value
  (accepted). 3 medium: no numbers; a per-run stderr summary line and a
  timing check (accepted). 4 medium: build the nextest filter from the
  matched list entries, not raw answer text (accepted). 5 low, remove:
  Phase 4 is a separate plan, made a follow-up note (accepted). 6 low:
  verify the AGENTS.md paragraph (accepted).
- **lang:rust**, approve-with-changes (23k, 28 s). 1 high: the variable
  name (accepted). 2 high: test where the pre-push reads its answer
  (accepted, as: from the source worktree). 3 medium: partial staging
  (rejected: pre-commit runs under `hold_unstaged`). 4 medium: an automated
  test that a Maintenance pass never names `cargo-test` (accepted). 5
  medium: `spawn_budget` with the gate declared (accepted). 6 low: release
  number (rejected: `tag-release` decides it).
- **po**, approve-with-changes (21k, 29 s). 1 and 2 high: numeric
  acceptance and rollback in Outcome (rejected: t10's dated after-measure
  owns roll out, tune or revert). 3 medium: the `full` escape rate
  (covered by the summary line). 4 medium: the variable name (accepted). 5
  medium: defer vitest (rejected: the ticket's Question asks for it). 6 low:
  no edit.
- **tui**, approve-with-changes (22k, 26 s). 1 high: cap the changed list,
  `## Answer` last (accepted). 2 high: copy-pasteable escapes and undo
  (accepted). 3 medium: say why an empty change list refuses (accepted). 4
  medium: name the stale tree and the unknown id (accepted). 5 medium:
  progress line (folded into the summary line). 6 low: count mismatch in
  the example (accepted). 7 low: glyph (rejected, then withdrawn in round
  2). 8 low: exact install commands (accepted).
- **unix**, approve-with-changes (22k, 28 s). 1 high: distinct exit codes
  (accepted). 2 high: escape precedence (accepted). 3 medium: atomic
  writes (accepted; signal forwarding not added, the child shares the
  process group and the hook deadline kills the tree). 4 medium: stderr
  only, EPIPE (accepted). 5 medium: newline paths, argv (accepted). 6 low:
  stdin null (accepted).

## Round 2

- **backend**, approve-with-changes (42k, 14 s): exit 1 left in the Picture
  and the request bullet; the tip-checkout line contradicted the source
  worktree rule. Both fixed; final-body re-run **approve** (44k, 5 s).
- **architect**, approve-with-changes (28k, 13 s): the same exit code
  (fixed); low: a newline path cannot be told apart in `GREENGATE_FILES`
  (carried into implementation: compare against the NUL-separated list).
- **lang:rust**, approve-with-changes (30k, 11 s): the exit code and the
  tip-checkout line (fixed); low: test the summary line's format (carried
  into implementation).
- **po**, approve-with-changes (28k, 14 s): the exit code (fixed); low:
  the ticket closes only when the switch plan's demo runs (carried: the
  ticket Resolution records it).
- **tui**, approve-with-changes (29k, 19 s): the exit code (fixed); the
  glyph line now names `ui::warning_sign()` (fixed); low: one line, not
  two, under the sticky `full` key (carried into implementation).
- **unix**, approve-with-changes (28k, 14 s): the exit code (fixed).

## Delta (implementation changed the plan, 2026-12-03)

- **backend**, approve-with-changes: the rewritten Phase 2 Verification
  dropped the attestation assertion and the spawn_budget scenario (high,
  accepted: two tests added, `a_maintenance_pass_stamps_the_selector_and_never_the_full_suite`
  and `declaring_the_selector_adds_no_git_spawn`); the "declined: one shared
  drop result" wording contradicted "computed once" (accepted, reworded); a
  `*.md` inside a crate is cannot-map (accepted, the Decision log qualified);
  the Phase 1 heading said "one PR" (accepted). Merging Phases 1 and 2 into
  one PR is acceptable.
- **lang:rust**, approve-with-changes: the same two highs (accepted, as
  above); the newline-path rule is covered by unit tests only (carried).
- **backend**, final-body re-run on `21a887532162`: **approve** (the spawn test's
  control is a `skip` line beside one kept gate, which isolates the policy
  read).
- Backend's patches were applied as written; the body then changed by those
  four edits only, and no further round was run (a delta is one round).

codex: not run (programme ticket session).
