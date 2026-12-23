# Waiting for a CI run

```sh
greengate ci wait (--pr N | --sha S | --run ID) [--wait SECONDS] [--json]
```

Waits for a CI run, or for the checks of a pull request's head or a commit, on
GitHub (through `gh`) and Forgejo (through `curl`). It reads and never merges;
what to do next is yours: on a red run, read the log of the job it names.
Decision: [ADR-0025](../adr/0025-ci-wait-verb.md); the shared wait contract is
decisions ADR-0114.

- `--pr N` reads the checks of the pull request's current head.
- `--sha S` reads the checks of one commit, the ones `greengate ship` judges.
- `--run ID` reads one Actions run. On GitHub a red run names its failed jobs;
  Forgejo 15 has no per-run jobs API, so the names come from the red commit
  statuses of the run's head, else the run itself.
- `--wait SECONDS` is the cap: default 540, refused above 570 (the Bash tool
  kills a foreground command at ten minutes), `0` reads once.

Reads start 5 s apart, grow by half to 30 s, with ±20 % jitter. Five failed
reads in a row end the wait. SIGINT and SIGTERM stop the waiting only. It
behaves the same in the foreground and under `run_in_background`.

| Exit | Meaning |
| --- | --- |
| 0 | every check passed |
| 10 | a check or run is red; `failed: <name>` lines name it |
| 11 | blocked evidence, or reads that failed after an earlier good one |
| 75 | still pending at the cap; the last stderr line is `rerun: <command>` |
| 3 | the pull request, commit or run does not exist |
| 1 | environment or credential failure |
| 2 | usage |
| 130, 143 | SIGINT, SIGTERM (`rerun:` is the last line) |

`--json` prints one object on stdout: `verb`, `target`, `state`, `exit`,
`elapsed_s`, `cap_s`, `polls`, `detail`, `failed`, `rerun`.

Settings are `ship`'s: `greengate.ship.forge`, `greengate.ship.client-cert`,
`greengate.ship.client-key`; Forgejo reads `~/.netrc` (mode 600).

The cap bounds when the last read starts, not when it ends: each `gh` or
`curl` call is cut at 25 s, and `--pr` makes two calls per read, so a read
begun just before the cap on a hung forge can run past it. Use the default,
which leaves the Bash tool's kill 60 s of margin.
