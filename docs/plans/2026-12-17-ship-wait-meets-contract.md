---
status: done
branch: prog/bounded-waits/t10-ship-wait-meets-contract
repos: [greengate, skills]
ticket: decisions:bounded-waits/t10-ship-wait-meets-contract
---
# greengate ship --wait keeps the wait contract

## Goal

Programme goal G3: one wait contract (cap, exits, re-run line, background
behaviour) is decided and every wait verb keeps it. The verb here is
`greengate ship [<pr>] --wait`, held to ADR-0114 (`harness.wait-contract`),
sections 1 to 5. N1: the verb decides nothing about what happens after the
wait. Rules: `reliability.every-wait-is-bounded`,
`reliability.retries-are-bounded` (ADR-0031), `cli.compat.interface-is-public`.

## Phase 1: the decision record

`adr/0026-ship-keeps-the-wait-contract.md` (`cli.ship-wait-contract`), before
the code: the exits of `ship` change meaning (11 was pending, 75 is), so the
record names them.

## Phase 2: the verb (`ship_run.rs`)

- Default `--wait` 540 s; above 570 is exit 2; `--wait 0` reads once.
- Exits: pending at the cap, 75; 11 blocked (needs review, a check that
  cannot be judged) and unreadable (5 failed reads in a row after a good one);
  5 failed reads with none ever good, 1; 10, 12, 13, 0, 1, 2 unchanged.
- Poll 5 s growing by 1.5 to 30 s, each interval jittered by 20 %.
- Progress: one stderr line per change of the checks, at most one every 30 s.
- `rerun: greengate ship <pr>` (plus `--wait N` when not the default) is the
  last stderr line at 75, 130 and 143; the `next: ... --wait <seconds>`
  placeholder goes.
- `--json`: verb, target, state, exit, elapsed_s, cap_s, polls, detail,
  rerun; the old keys (status, pr, sha, checks, live) stay beside them and
  inside `detail` for one release.

- A pull request that does not exist exits 3; a failed re-read before the
  merge is retried within the 5-failure count; each forge call ends in 25 s so
  570 s plus one last read stays inside the Bash tool's 600 s.

## Phase 3: callers and tests

- Unit tests for the cap, each exit, jitter and growth, the `rerun:` line and
  `--json`; the integration tests of `tests/it/ship.rs` move to 75 and 11.
- `docs/ship.md`, a `changes/` fragment.
- Skills repository: the merge-when-green skill text and its test rerun on
  75 (not 11) and say `--wait 540` with a 600000 ms timeout; a second PR there,
  merged in the same release window.

## Verification

- `cargo test -p greengate-runtime --lib ship_run`: see the Resolution of the
  ticket for the final count; covers cap, 75, 11 after a good read, 1 with none,
  exit 3, the pre-merge re-read retried five times, interval 4/6/9/13.5/20.25/24
  at jitter 0, `--json` keys, the `rerun:` line.
- `cargo test -p greengate --test it -- ship::`: all pass except five Forgejo
  tests that fail identically on unmodified main (environment, a Forgejo fixture
  read fails with an empty error): a_forgejo_green_pr_with_the_gate_on_merges_once_through_curl_pinned_to_the_judged_sha,
  a_forgejo_red_pr_with_the_gate_unset_exits_10_not_1,
  a_forgejo_remote_with_the_gate_unset_reads_the_checks_then_refuses_only_the_merge,
  a_hostile_netrc_never_puts_the_token_in_argv_stdout_or_stderr,
  the_netrc_token_never_reaches_argv_stdout_or_stderr.
- Cap: a round at the cap makes one forge call of at most 25 s; the merge and
  its verification after green checks are not part of the wait.
- Skills: `python3 -m unittest tests.test_merge_when_green_ship` passes; its PR
  is separate and merges with this release.
