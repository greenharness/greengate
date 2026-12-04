---
status: done
branch: prog/follow-ups/f19-promote-off-switch-docs
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f19-promote-off-switch-docs
plan-id: p-01M90HK9HJABJ52FX9YJMCPTWR
---
# f19: promote off switch docs

## Review panel
👉 **Decide:** none — approve if docs plus one rustdoc line close f19, with the caller contract already on main.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-5), codex.
**Changed by review:** sudo and per-scope unset with `--show-origin`; rustdoc on the `Io` variant; checks that avoid f24's `-D warnings`.
**Verdicts:** round 2: 1 approve, 3 approve-with-changes; 6 carried (two-scope check, exit 5 for several values, per-scope `--get`; codex: env undo, `Io` doc check); words 653 → 765 (×1.17); remove 0, merge 0.
📄 Full reviews: [2026-12-04-promote-off-switch-docs.reviews.md](2026-12-04-promote-off-switch-docs.reviews.md)

## Picture

```
before                         after
unset: --global only     --->  --global and --system (sudo) forms
PromoteError Display     --->  /// cause left out; use one_line()
plan: bullet glued to    --->  bullet on its own line,
  the <!-- panel --> line        the comment stays last
caller contract, t24     --->  done (bd7a0c28); t24 uses the CLI
```

The picture shows each of the ticket's four gaps, before and after: three
change in this branch, and the caller contract is already on main.

## Goal

The promote off switch (t23, #541) left four gaps. This closes the three that
are still open on main (the unset line, the Display note, the plan's glued bullet),
and records the caller contract as already fixed (bd7a0c28).
After it, a person who set `greengate.hostPromote 0` with `--system` finds
the command that turns it back on. A crate user learns from rustdoc that
`PromoteError`'s Display leaves out the cause.

## Non-goals

- No behaviour change: no code path, exit code or message moves.
- The caller contract on `promote_in_waiting` is already written (bd7a0c28).
  The witness argument stays planned for t29.
- No fragment under `changes/`. Docs and rustdoc only, so nobody upgrading
  sees a difference.

## Code review

- greengate: lang:rust (backend, unix, tui left out: docs and one rustdoc line, no behaviour, flag or output change)

## Behaviour

1. **Both unset forms.** `docs/host-slots.md` ("Turning it off") and
   `docs/configuration.md` (`greengate.hostPromote`) give both commands:
   `git config --global --unset greengate.hostPromote` for a global value,
   and `sudo git config --system --unset greengate.hostPromote` for a system
   one, each a copyable line, never wrapped. `--global` beats `--system`, so
   unsetting one scope can uncover the other: the docs say to read the
   refusal's `set by:` line, list every value with `git config --show-origin
   --get-all greengate.hostPromote`, unset each scope that holds one, and
   confirm with `git config --get greengate.hostPromote` (no output, exit 1).
   `--unset` exits 5 when that scope holds no value, which is not an error.
   The released v6.0.0 note in
   `CHANGELOG.md` gets the same correction in place. That note already says
   `--system` turns it off, so it must say how to undo it. `amont changelog
   check` guards only `## Unreleased`.
2. **The caller contract.** It is already on `promote_in_waiting`, `promote_in`
   and `promote_off`, from bd7a0c28. Nothing to add. t24 does not depend on it:
   relais moves its jobs only through `greengate slot promote` (t24's
   Resolution), and that command resolves the switch before the crate.
3. **Display and `one_line()`.** greengate's only caller already prints
   `error.one_line()` (`slot_cmd.rs`). Today the note that Display leaves out
   the cause is a `//` comment, which crate users never see. A `///` line on
   the `Io` variant (not inside the `Display` match) says so and points to
   [`PromoteError::one_line`]; the old comment's stale `PromoteError::cause`
   name goes. That is a
   public item, so `cargo doc` sees no private link.
4. **The plan's duplicated sections.** #552 removed the duplicated body. One
   artefact is left: the Phase 2 close-out bullet is glued onto the end of the
   `<!-- panel … -->` comment line. Split it so the bullet sits under
   `## Implementation review` and the comment stays the last line. Also note
   under that section that the `promote_in_waiting` follow-up the plan lists is
   done (bd7a0c28). The plan's `body-sha` already differs from the file, since
   it was edited after its review. That is history, so it is not recomputed.

## Phases

- [x] Phase 1 — docs and rustdoc: `docs/host-slots.md`, `docs/configuration.md`, `CHANGELOG.md`, `crates/greenharness-slots/src/reorder.rs`, `docs/plans/2026-11-27-promote-off-switch.md`, `docs/programmes/follow-ups/f19-promote-off-switch-docs.md`

## Decision log

- 2026-12-04 — Fix the released CHANGELOG note in place, without adding a
  fragment. The released note is wrong for a `--system` setter, and
  `amont changelog check` guards only `## Unreleased`.

## Verification

Observed on commit ceb18f87, before the push.

- `grep -c "system --unset greengate.hostPromote"` → expected 1 in each →
  `docs/host-slots.md` 1, `docs/configuration.md` 1, `CHANGELOG.md` 1.
- Scratch `GIT_CONFIG_SYSTEM` and `GIT_CONFIG_GLOBAL` files (the `sudo` form
  is not testable this way). Expected: the documented behaviour. Observed:
  - system `0`, then `--system --unset`: `--get` exits 1.
  - system `0`, then `--global --unset` on an empty global: exits 5, and
    `--get` still prints `0`.
  - both scopes `0`: `--show-origin --get-all` lists both files;
    `--global --unset` leaves `--get` printing `0`; after `--system --unset`,
    `--get` exits 1.
  - two global values: `--unset` exits 5 (multiple values), and
    `--unset-all` exits 0.
  - a local `0`: plain `--get` prints it; `--global --get` and
    `--system --get` both exit 1.
- `cargo doc -p greenharness-slots --no-deps` → expected exit 0, with no
  warning naming `PromoteError` or `one_line` → exit 0, and none of its 4
  existing warnings names them. In `enum.PromoteError.html`, the `Io`
  variant's own doc block has the "prints only that" text and
  `href="enum.PromoteError.html#method.one_line"`.
- The old plan → expected each heading once, with the panel comment as the
  last line → `grep '^## ' | sort | uniq -d` prints nothing; the last line is
  the `<!-- panel` comment, and the Phase 2 close-out bullet sits on its own
  line above it.

## Outcome

All four gaps were answered in one change. This PR closes three: the
`--system` and environment undo lines, the `Io` rustdoc pointing to
`one_line`, and the split line in the old plan. The caller contract was
already on main (bd7a0c28), and t24 does not depend on it. The released
v6.0.0 note was corrected in place. The commit gate asked for a test
selection on a comment-only `reorder.rs` change; it was answered `none`.

## Implementation review

- implementation-review (opus): approve-with-changes. Fixed: the Verification section now records what was observed. Deliberate: "the old plan is not in the diff": the brief leaves out `docs/plans/`, and ceb18f87 carries it. 35k tokens, 32 s.
- lang:rust (sonnet): approve. Two lows, no edit; `source()` returns the cause for `Io` (reorder.rs `impl Error`). 31k tokens, 12 s.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=762857632b90 -->
