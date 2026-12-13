+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# `tree_gates` tests fail under load and pass alone

## Question

Two `tree_gates` tests failed in a 1,059 s run under load and passed when run
alone. The agent that fixed #546 saw the likely load flakes. Which two tests
are they, and what makes them depend on load?

## Look at

- The 1,059 s run's log. The failing test names were not recorded, so search
  the local and CI logs for `tree_gates` failures from 2026-11-28.
- The `tree_gates` test module: waits or wall-clock bounds that load can exceed.
- The #546 pull request, which describes the load flakes it saw.

## Answer looks like

The two test names, the wait each one depends on, and either a merged fix
after which they pass 50 runs in a row under load, or the race named.

## Handoff

held: the two failing tests cannot be named. No local or CI log from
2026-11-28 records a `tree_gates` failure. The failures did not reproduce:
`tree_gates::` passed 11 of 11 runs at load 50 to 600, and the two suspects
passed 12 of 12 runs alone at load 500 to 600. Do not rerun the same search.
To continue, it needs the output of a failing run on a loaded host, with the
test names kept.

Suspects, unconfirmed (2026-12-11 session):

- `.cargo/config.toml` sets `GREENGATE_TEST_CLOCK_SCALE=0.25`. With it the gate
  sleeps 0.5 s and the cover 0.75 s, against a 1 s slack. A gate that starts
  late is reported as still running when the commit was ready, and goes
  unstamped.
- `a_gate_runs_behind_a_long_check_and_is_skipped_when_nothing_covers_it`
  still has the 3 s cover. The #546 fix widened only the cover of
  `an_unmeasured_covering_check_counts_as_cover`.
- `a_killed_amont_leaves_no_gate_running` has a fixed 5 s grace.
