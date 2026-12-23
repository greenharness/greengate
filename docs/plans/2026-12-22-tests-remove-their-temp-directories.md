---
canonical: decisions:docs/plans/2026-12-22-tests-remove-their-temp-directories.md
phases: [3]
status: done
branch: prog/follow-ups/f565-tests-remove-their-temp-dirs
ticket: decisions:follow-ups/f565-tests-remove-their-temp-dirs
canonical-plan-id: p-01MAFXG5GPWAH4HYS9GW3S2745
---
# Tests remove their temp directories (pointer)

This repository's slice of the canonical plan in decisions: Phase 3.

## Code review
- greengate: unix (backend, lang:rust, tui left out: same script and same contract test as relais)

## Recorded

| Input | Expected | Observed |
|---|---|---|
| `cargo test --no-fail-fast` on `origin/main`, empty `TMPDIR` | entries left | 137 entries, 13 MB; exit 101 with 42 tests red under a load of 170 to 490, cause not looked into |
| the same on the branch | 0 entries, a runner directory seen during the run | 0 entries, directory seen |
| that run had 1 failing test | red, 0 entries | exit 101, 0 entries |
| that test, `cluster_gates::every_non_pass_reruns_the_gate_locally`, alone | green | passed; in the full run its stub `kubectl` timed out under a load near 400, and it is one of the 42 red on `origin/main` |
| the `runner` line deleted from `.cargo/config.toml`, then put back | contract test red, then green | exit 101, then 0 |
| new names with this suite's prefixes in `/tmp` and the per-user temp directory | none from this run | 0: 81 names came from other checkouts' test runs and from real pushes of other repositories |

A killed binary and a killed runner were checked in
greenspotter, whose script and test are the same. `/mnt/reflink` as an
explicit `TMPDIR` is what the Linux CI job runs.

## Implementation review

Round 1 on commit `d45d2b1f5`, then a Delta after a rebase that left the patch
unchanged:

- implementation-review (opus): approve, no finding, both times. A second Delta,
  after main moved again: approve-with-changes, 1 medium and 1 low on this record,
  both fixed above (the deleted `runner` line is now checked here, and the red
  test is compared with `origin/main`).
- unix (sonnet): approve, no finding, both times.
