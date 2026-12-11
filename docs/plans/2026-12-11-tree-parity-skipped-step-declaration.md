---
status: active
branch: prog/follow-ups/f55-tree-parity-skipped-step
repos: [greengate]
adrs: [ADR-0024]
ticket: greengate:follow-ups/f55-tree-parity-skipped-step
plan-id: p-01M9KGQBZ6W5XS7HDAKZ2ZZ74T
---
# tree-parity compares a skipped step's declaration

## Review panel

👉 **Decide:** none — approve if comparing a skipped step with the declaration the gate defers to, warn-only, is the right fix.
📍 greengate · 1 phase · 1 release · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** noise and quoting rules explicit; first blocking line as `pair_verdict`; stderr-only, exit code unchanged.
**Verdicts:** final 3 approve, 2 approve-with-changes; 8 carried; words 778 → 1014 (×1.30, Codex high exempt); remove 0, merge 1.
📄 Full reviews: [2026-12-11-tree-parity-skipped-step-declaration.reviews.md](2026-12-11-tree-parity-skipped-step-declaration.reviews.md)

## Picture

```
 CI step  if: !contains(gates, 'pre-push-cargo-test')
          run: cargo test --workspace --all-features
                 |                         |
       compared today              compared by this plan (new)
                 v                         v
  built-in pre-push-cargo-test     pre-commit cargo-test ... block <cmd>
  (cargo test [--workspace]        (greengate.conf / amont.conf line;
   [--all-features])                its stamps also earn the signature)
```

A skipped step's command is compared with both commands that can earn its signature, not only the built-in's.


## Goal

A CI step skipped on a built-in test gate (`!contains(…, 'pre-push-cargo-test')`)
is today compared with the built-in's own command only. But the push gate
also defers to the stamps of a same-named blocking `pre-commit` declaration
(`pair_verdict`: `pre-commit cargo-test … block cargo test --locked`), so a
signature can come from a command that differs from the step's, and nothing
says so. Seen in greenbelay t27 (2026-12-08): the declaration ran
`cargo test --workspace --locked`, the step `cargo test --workspace --all-features`,
5 feature-gated tests never ran in CI. After this change, `tree-parity` (the
commit check and the `greengate tree-parity` verb) also warns when the step's
command differs from that declaration's.

## Non-goals

- No change to which signatures CI or the push gate accept, nor to
  `pair_verdict`; this is a report only.
- Severity stays warn, like the built-in drift it sits beside (#288): the
  text comes from `builtin_drift`, so the verb prints it on stderr as
  `warning: …` and its exit code does not change; it never joins
  `check_repo`'s problems.
- `pre-push-run-tests-js`: the npm gate pairs per script (`typecheck`,
  `test:unit`, `test`), not by its own short name. Here the step's script is
  mapped to `pre-commit <script>` (see Behaviour); a step whose command names
  no script is not compared with any declaration.
- Config-level severity overrides and `hook.skip` are not read: this is a
  text-against-text check (`greengate tree-parity` needs no trust). A
  declaration demoted to warn by config still gets compared; the cost is a
  warning that may not apply. A manifest `skip <name>` is not honoured
  either, on purpose: `amont run --stamp pre-commit-<name>` (a full id)
  ignores the skip and still stamps, and that stamp still earns the
  signature (greenbelay does exactly this).

## Code review

- greengate: backend, lang:rust, unix (tui left out: one new warning line in the existing warning format)

## Behaviour

For each workflow step skipped on a built-in test gate `G` (existing
`skipped_builtin`), after the existing built-in comparison:

1. Find the declaration the gate defers to, as `pair_verdict` does: the
   first line in manifest order (`manifest_name(root)`, parsed with
   `parse_of`) with stage `pre-commit`, kind `Runnable`, declared severity
   `block`, and short name `short_name(G)` (`cargo-test`, `go-test`,
   `pytest`); a same-named `warn` line is skipped. For
   `pre-push-run-tests-js`, the name is the GATE script the step runs, by
   the npm/pnpm/yarn extraction `builtin_matches` uses, moved to one shared
   helper.
2. None found, or no readable manifest: nothing more (today's behaviour).
3. Found: split both commands on whitespace, drop `NOISE` (`-q`/`-v`, the
   filter `builtin_matches` uses, shared), and compare token for token.
   A non-simple step command (`is_simple` false) differs, and so does a
   `files` declaration (paths appended), and so does a step whose words
   carry shell quoting, escapes, expansion or globs (`'`, `"`, `\\`, `$`,
   `*`, `?`, `[`, `~`): its shell rewrites them, while a declaration runs
   its words as written. On a difference, one warning at
   the `run:` line, in the one-line `file:line: what` form every
   tree-parity problem takes, commands as written:
   `` `G` defers to `pre-commit <name>` (<manifest>:<line>), which runs `<cmd>`, but this step runs `<got>`; make the two commands the same ``.
   A `files` declaration's `<cmd>` ends with `(plus the changed files)`;
   with no line number the position is the manifest's name alone.
4. A step already reported for an inherited `env:`, its own `env:`/`shell:`/
   `working-directory:`, a missing `run:` or an unreadable scalar gets no
   second warning (it is already a problem).

Every caller passes the text through `ui::sanitize`, as today.

Both warnings can fire on one step (the step matches neither), which is
correct: two commands earn the signature. The built-in one comes first,
both at the same line.

`parse_of` builds `Scope`s that leak once per call; the commit hook calls it
once per process, which is acceptable.

## Phases

- [ ] Phase 1 — failing test first (the t27 shape: declaration
  `cargo test --workspace --locked`, step `cargo test --workspace --all-features`,
  silent today), then the fix in
  `crates/greengate-runtime/src/hooks/tree_parity.rs` (`builtin_drift`
  feeds the verb and `run`, so `crates/greengate/src/main.rs` is unchanged;
  `builtin_drift_texts` gains the manifest name and its declarations, and
  its tests pass manifest text through `parse_of`); tests for: matches both
  (silent), matches the built-in only (new warning), matches the
  declaration only (existing warning only), `-q` on one side only (silent),
  no declaration or a `warn` one (unchanged), a `warn` line before a
  `block` one (the block one is compared), a `files` declaration, a piped
  step, a quoted step equal in text (`cargo test 'smoke'`, warns), the js
  mapping (`pnpm test:unit`, `yarn test`). In the same phase
  and PR, the docs and release note: `docs/checks.md`, `docs/ci.md`,
  `changes/tree-parity-skipped-step-declaration.md`.

## Verification

| Check | Input | Expected |
|---|---|---|
| unit | the Phase 1 tests | red before the fix for the t27 case, all green after |
| piloted | the built `greengate tree-parity` in a detached worktree of greenbelay at a commit pinned in the PR (its step runs `cargo test --workspace --all-features`, its declaration `cargo test --workspace --all-features --locked`) | exactly one new `warning:` line naming `pre-commit cargo-test` and both commands, on stderr (`2>err >out`: `out` unchanged, exit status as before) |
| piloted | the same binary on this repository (no step here is skipped on a built-in gate; run before and after) | no new warning, same exit status |
| suite | the commit gate (`cargo test --locked`, clippy) | green |

## Decision log

- 2026-12-11 — exact token equality with the declaration, not `builtin_matches`'
  equivalences: those describe the built-in's own command, while a
  declaration is the author's command and only that command earns its stamp
  (`gate_identity`).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix,codex body-sha=7b5bde5afb33 -->
