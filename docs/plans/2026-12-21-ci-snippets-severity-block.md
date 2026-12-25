---
status: approved
branch: prog/follow-ups/f345-greengate-release-ci-snippets
repos: [greengate]
adrs: [ADR-0002]
ticket: decisions:follow-ups/f345-greengate-release-ci-snippets
plan-id: p-01MACESNY5J28Z5N96C928C7CD
---

# A severity line makes ci-snippets drift block

## Review panel

👉 **Decide:** none — approve if drift the check leaves in place should reach the severity fold as `Failed`.
📍 greengate · 2 phases · 1 release · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-5); codex: not run.
**Changed by review:** block test also through the hook; asserts the fix hint; warn summary line stated in the fragment.
**Verdicts:** round 2: 3 approve, 1 approve-with-changes; 3 carried; words 341 → 395 (×1.16); remove 0, merge 0.

## Picture

```
pre-commit-ci-snippets
  copy matches ............................ Passed
  copy differs, rewritten (fix on) ........ Fixed
  rewritten, another file left alone ...... Failed (was Warned)
  unpaired marker ......................... Warned (unchanged)
  copy differs, not rewritten ............. Failed (was Warned)
        |
        v  runner: severity_of(check)
     warn (declared default) -> "reported a problem (severity warn)"
     block (severity line)   -> commit refused
```

A drift the check leaves in place now reaches the severity fold.

## Goal

f345 (decisions follow-ups) raises ticket-vision's `pre-commit-ci-snippets`
to `block`. On greengate 6.23.0 `greengate list` reports
`effective_severity: block`, yet a commit with a drifted copy goes
through: the hook returns `Outcome::Warned` for drift, and the runner
applies the severity only to `Outcome::Failed`. The documentation
(`docs/checks.md`, `docs/ci.md`) already says a `severity` line raises it.
Make that true, then release it so ticket-vision can use it.

## Phases

- Phase 1 — `crates/greengate-runtime/src/hooks/ci_snippets_drift.rs`,
  `crates/greengate/tests/it/ci_snippets.rs`, `docs/ci.md`,
  `changes/ci-snippets-severity-block.md`: a drifted copy the check does not
  rewrite returns `Failed`. That covers fixing off, and fixing on with a file
  left alone (unstaged changes or untracked). An unpaired marker stays
  `Warned`, as documented. Two new tests: with
  `greengate.severity.pre-commit-ci-snippets block`, a stale copy fails
  `greengate run` and the hook as a commit calls it, naming the fix
  (`set greengate.fix true or run greengate ci-snippets`), and a matching
  one passes; under block with fixing on, a file left alone still fails. At
  `warn` the commit still passes; its summary adds `reported a problem but
  are set to warn`, which the fragment states. Checked red without the fix.
- Phase 2 — `Cargo.toml`, `CHANGELOG.md`, `greenharness.toml`: the next
  greengate release (6.24.0, carrying the queued `changes/` fragments) by
  the `tag-release` skill, as the f345 ticket asks.

## Verification

- `cargo test -p greengate --test it ci_snippets`: 28 passed. Stale copy at
  block → refused by `run` and the hook; at warn → exit 0 (existing tests,
  the left-alone one included); matching copy → exit 0.
- The push gates via `greengate land`.
- After the release: install it, then a drifted commit in ticket-vision is
  refused.

## Non-goals

- `pre-commit-agents-md` returns `Warned` the same way. It is guidance, and
  no repository raises it, so it is left alone.

## Code review

- greengate: backend, lang:rust, unix, tui

## Full reviews (reference)

- backend (round 1 approve-with-changes 19k 19 s; round 2 approve 20k 6 s): 1 verification as
  input → expected (accepted), 2 picture branches (accepted), 3 code-review
  reasons (rejected), 4 mixed versions (rejected: one committing host).
  Round 2: hint exists? (carried: yes, line 104), picture warn wording
  (carried: the commit summary says "set to warn").
- lang:rust (round 1 approve-with-changes 17k 17 s; round 2 approve 19k 6 s): 1 hook path (accepted),
  2 warn left-alone (rejected: existing test), 3 unpaired (rejected:
  pinned), 4 ADR-0002 (accepted), 5 fragment type (rejected: patch).
- tui (round 1 approve-with-changes 15k 13 s; round 2 approve 18k 6 s): 1 warn wording (accepted, measured),
  2 next command (accepted, asserted), 3 and 4 rejected (no text change).
- unix (round 1 approve-with-changes 15k 11 s; round 2 approve-with-changes 17k 7 s): 1 warn exit 0 (accepted),
  2 exit code, 3 streams and 4 precedence (rejected). Round 2: hint exists?
  (carried: yes).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=4b285484eb66 -->
