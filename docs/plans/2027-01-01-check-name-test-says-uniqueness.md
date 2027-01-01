---
status: done
branch: prog/follow-ups/f517-greengate-rename-table-covers-every-check
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f517-greengate-rename-table-covers-every-check
plan-id: p-01MB7EJ4MY2J9QPJQ0MNXNC3RV
---
# The fleet check-name test says it checks uniqueness

## Review panel
👉 **Decide:** none — approve if a name-only fix is enough.
📍 greengate · 1 phase · 233 words · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6).
**Changed by review:** the test command uses `--bin greengate-fleet`, since the crate has no library.
**Verdicts:** 4 approve; 0 carried; words 232 → 233 (×1.00).

## Picture

```
registry::CHECKS --map(name)--> all_checks() --sort, dedup--> names
      |                                                         |
      +------------------ same length? -------------------------+
                 shorter = a name repeats
```

The list is built from the registry, so the test can only catch a repeated name.

## Goal

In `crates/greengate-fleet/src/checks.rs`, the test
`the_table_covers_every_check` only fails when two checks share a name. Its
name promises coverage. Rename it to `no_check_name_repeats`, which is what it
asserts.

## Non-goals

- A coverage assert: `all_checks` and `rollup` both map over
  `registry::CHECKS`, so every check has a row by construction and the assert
  would compare the registry with itself.
- Removing the test because `names_are_unique_across_entrypoints_and_checks`
  in the runtime crate also covers it: the ticket asks for the name.
- Any change to the test's body or to product code.

## Code review
- greengate: backend, lang:rust (unix, tui left out: a test name only, no output change)

## Behaviour

None changes. A repeated check name still fails with `duplicate check name`.

## Phases

- [x] Phase 1 — `crates/greengate-fleet/src/checks.rs`: rename the test
  function. The same PR ticks this phase and sets this plan to `status: done`.

## Verification

- `cargo test -p greengate-fleet --bin greengate-fleet no_check_name_repeats` exits 0 and reports `1 passed` (a filter matching nothing also exits 0).
- `git grep the_table_covers_every_check -- crates` finds nothing.
- `git diff origin/main -- crates` shows one changed line.

## Result

- `cargo test -p greengate-fleet --bin greengate-fleet no_check_name_repeats` on the reviewed code: exit 0, `1 passed; 0 failed; 169 filtered out`.
- `git grep the_table_covers_every_check -- crates`: no match, exit 1.
- `git diff --numstat origin/main -- crates`: `1 1` for `checks.rs`, the function name only.

## Implementation review

- implementation-review: approve-with-changes: tick the phase and record results, both done here. 61k, 15 s.
- backend: approve. 32k, 9 s. lang:rust: approve. 26k, 7 s.

## Full reviews (reference)

- backend: approve-with-changes, then approve. `--lib` cannot run on a binary-only crate. 23k, 16 s + 16k, 12 s.
- lang:rust: approve-with-changes, then approve. Same finding. 22k, 17 s + 19k, 10 s.
- tui: approve-with-changes, then approve. Same finding. 16k, 15 s + 10k, 9 s.
- unix: approve-with-changes, then approve. Same finding. 17k, 14 s + 12k, 8 s.
- codex: approve, no finding.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=fca1a8363985 -->
