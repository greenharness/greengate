---
status: approved
branch: prog/bounded-waits/t12-slot-run-flag-and-rerun
repos: [greengate]
ticket: decisions:bounded-waits/t12-slot-run-flag-and-rerun
plan-id: p-01MA2D65EECYFKF14X7CYX9TK1
---
# greengate slot run keeps the wait contract

## Review panel

none — approve if the 200 ms local poll (jittered) is accepted as an exception to ADR-0114's 5 s to 30 s.
📍 greengate · 2 phases · next: ADR-0028, then the verb. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** rerun line is always a foreground command; SIGINT restored after admission; two more ADR exceptions named.
**Verdicts:** 4 approve-with-changes, round 2 backend approve-with-changes; 6 carried into implementation (ADR first, extra checks, picture branches); words 543 → 810 (×1.49, fixes of wrong statements).

## Picture

```
slot run --wait S -- cmd
  queue (local read, 200 ms)
    |-- admitted -> child runs, its code passes through
    |-- cap reached -> 75, then stderr "rerun: ..."
    |-- SIGINT / SIGTERM -> 130 / 143, then "rerun: ..."
    '-- queue fails -> 74
  --json: one object on stdout when no child ran
```

The picture shows the ways the verb ends; only a 75, 130 or 143 prints the rerun line.

## Goal

Programme goal G3: one wait contract (cap, exits, re-run line, background
behaviour) is decided and every wait verb keeps it. The verb here is
`greengate slot run`, held to ADR-0114 (`harness.wait-contract`), sections 1 to
5, except what the ADR excepts: the default stays 90 s, the child's code
passes through, and 75, 74, 129 and 128+signal stay. N1: the verb decides
nothing about what happens after the wait. Rules:
`reliability.every-wait-is-bounded`, `reliability.retries-are-bounded`
(ADR-0031), `cli.compat.interface-is-public`.

## Phases

### Phase 1: the verb (`crates/greengate-runtime/src/slot_cmd.rs`)

- `--wait SECONDS` is the flag and `--max-wait` stays as its alias; both given is exit 2 naming both. Default 90 s. Above 570 is exit 2 with `--wait N exceeds 570 (the Bash tool's kill is 600 s); use --wait 570 or --detach`, a deliberate break for callers passing `--max-wait` above 570, named in `changes/slot-run-wait-contract.md`. The cap applies to the foreground wait only: a detached worker (`--detach`, `GREENGATE_SLOT_DETACHED`) is not under the Bash tool's kill and keeps its 1800 s, and `--detach --wait N` above 570 is accepted. `--wait 0` reads the queue once (tested: full queue, 75, under 200 ms). The worker re-exec, usage string, `--now` conflict message, `end_message` and `RUN_VALUED` move to `--wait`. `--json` is parsed before any usage error. (`slot_cmd.rs`)
- At 75 the last stderr line is `rerun: greengate slot run [--weight N] [--wait S] -- <cmd…>`: always a foreground command, POSIX single-quoted from `OsStr` (`'` as `'\''`, no lossy conversion), `--weight` only when not 1, `--wait` only when not 90 and at most 570 (a detached worker's 1800 s is dropped, `--detach` is not repeated), in a detached worker too. The old `rerun with: … --detach` hint stays before it as `or detached: …`, outside a detached worker. Under `--json` the line is still printed and the same string is the `rerun` field. (`slot_cmd.rs`)
- SIGINT is caught while waiting (as SIGTERM already is); after admission its default disposition is restored, so a terminal Ctrl-C reaches the command as today. A wait stopped by SIGINT or SIGTERM leaves the line, prints one `stopped waiting (SIGINT|SIGTERM); left the line` line, exits 130 or 143 and prints the `rerun:` line last. A signal after admission and before spawn drops the slot, exits 128+signal and prints the stop line and the `rerun:` line too; a signal while the command runs, and 129 (parent gone, state `stopped`, cause `parent_gone`), print no `rerun:`. Progress stays as it is: one line per 30 s while behind a holder. (`slot_cmd.rs`)
- `--json`: while the verb ends by itself without running the command (75, 74, 129, 130, 143, and a usage error once `--json` is parsed) one object goes to stdout: verb, target (the command), state, exit, elapsed_s, cap_s, polls, detail, rerun on 75, 130, 143. When the command runs, stdout is the command's and the verb adds none. (`slot_cmd.rs`)
- The child's code 75, 10 or 11 prints no `rerun:` and no JSON; help says only a `rerun:` line means the queue timed out. (`slot_cmd.rs`)
- Poll interval, checked against 5 s growing to 30 s: kept at 200 ms, now jittered by 20 % so parallel waiters do not read together. The queue is a local directory read (5 reads a second a waiter) with no remote host to spare, and a freed slot must be taken at once, not 5 to 30 s later. Stated in ADR-0028 (`cli.slot-run-wait-contract`), written first, with the two other exceptions: the 1800 s worker cap and no `--json` object when the command ran. (`slot_cmd.rs`)

### Phase 2: record and docs

`adr/0028-slot-run-keeps-the-wait-contract.md`, `docs/host-slots.md`, the help text in `crates/greengate/src/main.rs` (default 90 s not 540, the command's code passes through, `--max-wait` alias), `changes/slot-run-wait-contract.md`.

## Verification

Each check is input, expected, actual: queue held, `--wait 1`, exit 75, last stderr line `rerun: …` and `sh -c` of it queues the same command, one JSON object on stdout. Unit tests: flag and alias parse, cap refusal at 571 and acceptance at 570,
the rerun command quoting, the JSON object. Integration tests in
`crates/greengate/tests/it/slot_run.rs`: timeout prints `rerun:` last and `--json` object, SIGINT
and SIGTERM while queued exit 130 and 143 with the line, a child exiting 75
prints no rerun, `--wait 0`, the detached log carries the rerun line.
`cargo test`, clippy, fmt.

## Non-goals

No change to the queue crate, the child's runtime bound, or `land`/`ship`.

## Code review

backend, lang:rust, unix

## Full reviews (reference)

- backend r1: approve-with-changes (code-review line, cap break named, rerun spec, races, checks). r2: approve-with-changes; carried: ADR listed in Phase 2 but committed first; checks for 600 refusal, both flags, stop line, SIGINT after admission, 129 json, jitter range, non-UTF-8 rerun; picture lacks 129, usage error and pre-spawn branches.
- lang:rust: approve-with-changes (detached rerun, SIGINT lifetime, 129 vs SIGHUP, call sites, `--wait 0`).
- tui: approve-with-changes (rerun must run, stop line, error texts, second json exception, help).
- unix: approve-with-changes (jitter, quoting, detach exception, signal path).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=24a2c5363708 -->
