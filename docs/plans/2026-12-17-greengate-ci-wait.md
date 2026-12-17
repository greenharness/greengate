---
status: open
branch: prog/bounded-waits/t06-greengate-ci-wait
repos: [greengate]
ticket: decisions:bounded-waits/t06-greengate-ci-wait
---
# greengate ci wait: one bounded wait for a CI run

## Goal

Programme goal G2: a greengate verb waits for a CI run, on GitHub and Forgejo,
under the shared contract. G3: it keeps the contract of ADR-0114
(`harness.wait-contract`: cap, exits, `rerun:` line, background behaviour).
N1: the verb decides nothing about what happens after the wait; N2: it is
greengate's, not relais's (ADR-0107).

## Phase 1: the decision record

`adr/0025-ci-wait-verb.md` (`cli.ci-wait-verb`), before the code
(`cli.compat.interface-is-public`): `greengate ci wait (--pr N | --sha S |
--run ID) [--wait SECONDS] [--json]`, the exits of ADR-0114 (0 ok, 10 bad,
11 blocked or unreadable, 75 pending at the cap, 3 target unknown, 1
environment, 2 usage, 130/143), the `rerun:` last line, the name of the
failing job or check on 10.

## Phase 2: the verb

New `crates/greengate-runtime/src/ci_wait.rs`, wired as `greengate ci wait` in
`main.rs`.

- `--sha` and `--pr` (head sha through ship's view argv) read checks per sha
  through ship's reading (`forge.rs` argv and parsers, `ship::dedupe`,
  `ship::decide`), so the verb judges what the merge gate judges. Check
  reading is split out of ship's `Gateway` into its own small trait so the
  verb needs neither `view` nor `merge`.
- `--run` reads one Actions run by id: GitHub `actions/runs/{id}` and its
  `/jobs`; Forgejo `actions/runs/{id}` (no jobs API: the failing name comes
  from the head sha's commit statuses). GitHub `startup_failure` and `stale`
  read as bad.
- On 10 it prints `failed: <job or check name>` and, when known, its URL.
- Polling, cap (default 540, above 570 refused, 0 reads once), jitter, 5
  failed reads and the `--json` object follow ADR-0114.
- SIGINT/SIGTERM stop the wait only: 130/143 with `rerun:`.

## Phase 3: tests and docs

Unit tests on both forges' fixtures: ok, bad (names the job), pending at the
cap (75 and the rerun line), unknown run (3), unreadable (11/1), usage (2),
cap above 570 (2). `docs/ci-wait.md`, the `--help` table, a `changes/`
fragment.
