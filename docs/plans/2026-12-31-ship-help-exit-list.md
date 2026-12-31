---
status: done
branch: prog/follow-ups/f439-greengate-ship-help-says-11-pending
repos: [greengate]
adrs: [greengate:ADR-0026, greengate:ADR-0033]
ticket: decisions:follow-ups/f439-greengate-ship-help-says-11-pending
plan-id: p-01MB4TZ4QKH1KX00F3EP9PGWRQ
---
# ship's help names every exit

## Review panel

👉 **Decide:** none — approve if the help should name every exit of `ship`.
📍 greengate · 1 phase · 467 words · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6), codex.
**Changed by review:** 130 and 143 join the list; the test takes its codes from the verb's constants.
**Verdicts:** 4 approve, codex approve-with-changes; 1 carried; words 403 → 467 (×1.16).
📄 Full reviews: [reviews](2026-12-31-ship-help-exit-list.reviews.md)

## Picture

```
ship ends as          greengate --help today    after
no such pull request  (absent)                  3 not found
blocked, unreadable   11 blocked                11 blocked or unreadable
pending at the cap    75 pending ...            unchanged, pinned by a test
signal before merge   (absent)                  130 SIGINT, 143 SIGTERM
```

The help gains the exits it never listed (3, 130, 143), and a test keeps the
list.

## Goal

An agent that reads `greengate --help` can act on every exit of `ship`. Today
the `ship` entry omits exits 3, 130 and 143 and says 11 is "blocked" only, and
no test notices when the text drifts from the verb, which is how "11 pending" outlived
the change to 75.

## Decision (decided-by: agent, ADR-0080)

No new ADR. The ticket asks for a record that replaces ADR-0023's exit list.
That was done after the ticket was found: ADR-0030, then ADR-0032, then
ADR-0033 replace `cli.ship-verb`, and ADR-0033 reads "11 blocked or
unreadable" and "75 checks still pending". Exit 3 is decided by ADR-0026
(`cli.ship-wait-contract`), which is active. A further record would copy
ADR-0033's whole choice to restate one code another active record holds.

## Behaviour

The exit list of the `ship` entry in `greengate --help` reads, in the block's
own indentation:

```
exits 0 merged, 10 red check, 11 blocked or unreadable,
12 not mergeable, 13 outcome unknown, 75 pending or
waiting its turn at the cap, 3 not found, 1 environment,
2 usage, 130 SIGINT or 143 SIGTERM before any merge request
```

"3 not found" is the wording the `ci wait` entry above it uses. No exit code,
flag or other output changes.

## Non-goals

- The exits of `ship`, `docs/ship.md` (its table is already right) and the
  other verbs' help.
- A release: the text ships with the next one.

## Code review

- greengate: backend, lang:rust, unix, tui

## Phases

- [x] Phase 1 — the help text in `crates/greengate/src/main.rs`; a test in
  `crates/greengate/tests/it/cli_dispatch.rs` that cuts the `ship` entry out
  of `--help`, joins its lines and compares the exit list with the sentence
  above, its codes formatted from `greengate_runtime::ship_run::EXIT_*` (130
  and 143 stay literals; the test is `#[cfg(unix)]`, as the module is), so a
  renumbered exit fails it (a newly added one is not caught); the note
  `changes/ship-help-exit-list.md`.

## Decision log

- 2026-12-31 — the change is made by hand, not through relais: one edit and
  one check.
- 2026-12-31 — the decisions pack was one revision behind, so its refresh rides
  this branch as its own commit, unedited `greentopo add` output.

## Verification

- The new test on the old text → fails naming the list; on the new → passes.
- `EXIT_BLOCKED` changed temporarily, help untouched → the new test fails.
- Built binary, `greengate --help` → the list above, none past 80
  columns.
- Built binary, `greengate ship 999999 --wait 0` in this repository → exit 3,
  as the help now says.

## Verification results

2026-12-31, on the committed code.

- New test, old text → fails, printing the list it expected and `11 blocked, 12 not mergeable, 75 pending ...`; new text → passes, with the rest of `cli_dispatch`.
- `EXIT_BLOCKED` set to 14, help untouched → fails: expected `14 blocked or unreadable`, got `11`. Reverted.
- Built binary, `greengate --help` → the list as in Behaviour; the longest line of the `ship` entry is 78 columns.
- Exit 3: `ship 999999 --wait 0` was not run against the live repository (Codex's finding: it needs the network and could merge). `a_pull_request_that_does_not_exist_exits_3` passes instead.
- Clippy, deferred by a busy host at the commit, run after it → exit 0.

## Implementation review

- implementation-review (opus): approve-with-changes; results were not recorded: fixed above. 74k, 43 s.
- implementation-review, low: the pack refresh was not explained: fixed, Decision log.
- backend, lang:rust, unix, tui (sonnet): approve, no findings. 50k, 40k, 38k, 31k; 16 to 21 s.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=ef15b745fc2d -->
