---
id: ADR-0027
status: accepted
decisions:
  - key: cli.land-wait-contract
    choice: "`greengate land --wait <receipt> [--max-wait SECONDS] [--json]` keeps the land's own exits (0 landed, 1 refused or worker died, 3 unreachable, 4 not observed, 5 answer needed, 2 usage or no receipt) and gains the cap of decisions ADR-0114: `--max-wait` defaults to 540, is refused above 570 (exit 2), and 0 reads once. `--wait` carries the receipt, so the cap has its own spelling, the one `slot run` uses. Exit 75 means the cap ended with the worker still running; 130 and 143 with `rerun:` last on stderr (`state` `stopped` in `--json`) mean SIGINT or SIGTERM stopped the waiting, never the land; without that line they are the code of a land that was itself interrupted. At 75, 130 and 143 the last stderr line is `rerun: greengate land --wait '<receipt>'` (with `--max-wait N` when not 540); the dead-worker line `rerun: greengate land --detach …` is a different command and stays above it. Polling is 5 s growing by 1.5 to 30 s, 20 % jitter; five failed receipt reads in a row, or a failed last read at the cap, end the wait with 2, the land's own code, not the contract's 1 or 11. `--json` prints verb, target, state, exit, elapsed_s, cap_s, polls, detail, rerun, and the verdict line moves into detail"
    first: true
    reason: "`land --wait` polled every 2 s with no cap, so the Bash tool killed it at ten minutes and an agent polled by hand; the contract's stated exception keeps the land's exits and adds the cap and 75"
---
# 0027 — land --wait keeps the wait contract

Applies decisions ADR-0114 to `greengate land --wait`, as ticket t11 of the
programme bounded-waits. Exit codes and flags are public interface, so this is
stated before the code.

## Decision

Two things are new: exit 75 and `--max-wait`. A wait without the flag is capped
at 540 s where it had no cap; a caller that relied on it waiting for hours
reruns the printed line. The poll interval is not exempt: the worker is a push
that takes seconds to minutes, so the contract's interval replaces the fixed
2 s. Exit 3 (unreachable) keeps the land's meaning, not the contract's unknown.
