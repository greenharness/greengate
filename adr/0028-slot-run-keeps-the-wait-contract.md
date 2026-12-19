---
id: ADR-0028
status: accepted
decisions:
  - key: cli.slot-run-wait-contract
    choice: "`greengate slot run --wait SECONDS` (alias `--max-wait`) keeps the wait contract of decisions ADR-0114 for the queue wait, with three stated exceptions. The default stays 90 s; a foreground cap above 570 is exit 2. When the cap ends with no slot the exit is 75 and the last stderr line is `rerun: greengate slot run [--weight N] [--wait S] -- <cmd>`, a foreground command (a `--wait` above 570 is dropped, `--detach` is not repeated); SIGINT and SIGTERM while queued exit 130 and 143 with the same line; 74, 129 and 128+signal stay; the command's own code passes through, and a command's 75, 10 or 11 prints no `rerun:`. `--json` prints one object on stdout when the verb ends without running the command. Exceptions: (1) the queue is polled every 200 ms, jittered by 20 %, not 5 s growing to 30 s, because it is a local directory read and a freed slot must be taken at once; (2) a detached worker (`--detach`), outside the Bash tool's kill, waits up to 3600 s and ends earlier on a stalled line, 300 s with no admission and no move (amended 2026-12-19, ADR-0022); (3) when the command runs, stdout is the command's, so no `--json` object is printed"
    first: true
    reason: "slot run named `--max-wait`, printed `rerun with: … --detach -- <cmd>`, which is not the command that ran and is absent in a detached worker, caught SIGTERM but not SIGINT, and had no machine-readable end; the shared contract gives agents one flag and one line to re-run"
---
# 0028 — slot run keeps the wait contract

Applies decisions ADR-0114 to `greengate slot run`, as its ticket t12 of the
programme bounded-waits. Documented in [`docs/host-slots.md`](../docs/host-slots.md).

## Decision

Exit codes and flags are public interface, so the change is stated before the
code. No exit changes meaning: 75, 74, 129 and 128+signal are the verb's own
codes above 64 that ADR-0114 section 2 keeps, and 130 and 143 were already
128+signal for a SIGTERM; SIGINT is newly caught while queued so that it ends
the wait with 130 and the rerun line (its default disposition returns once the
command is admitted, so a terminal Ctrl-C reaches the command as before).
`--max-wait` is kept as an alias. A caller that passed `--max-wait` above 570
now gets exit 2: use `--detach`, or a wait of 570 or less and rerun on 75.

The three exceptions are the choice's. The rerun line is always a foreground
command, so a worker that timed out after 3600 s, or stalled, prints the 90 s
form; that is a recorded departure, not a surprise.

Amended 2026-12-19 (follow-ups f70): the worker's wait was a fixed 1800 s; it
now ends on a stalled line (300 s) or at a 3600 s safety bound, so a moving
line keeps it waiting past half an hour. Exit 75 and the rerun line are
unchanged for both ends.

## Retired

The `rerun with: greengate slot run --detach -- <cmd>` line, now `or detached:`
before the `rerun:` line, and `--max-wait` as the primary name.
