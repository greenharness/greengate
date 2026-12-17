---
status: active
branch: prog/bounded-waits/t11-land-wait-gains-cap
repos: [greengate]
ticket: decisions:bounded-waits/t11-land-wait-gains-cap
---
# greengate land --wait gains the cap and 75

## Goal

Programme goal G3: one wait contract (cap, exits, re-run line, background
behaviour) is decided and every wait verb keeps it. The verb here is
`greengate land --wait <receipt>`, held to ADR-0114 (`harness.wait-contract`),
sections 1 to 5, except where the ADR states the exception: it keeps the
land's own exits. N1: the verb decides nothing about what happens after the
wait. Rules: `reliability.every-wait-is-bounded`,
`reliability.retries-are-bounded` (ADR-0031), `cli.compat.interface-is-public`.

## Decisions

- **Cap spelling:** `--wait` already carries the receipt, so the cap is
  `--max-wait SECONDS` (the name `slot run` also uses). Default 540, above 570
  exit 2, 0 reads the receipt once. `--max-wait` and `--json` are the only
  flags `--wait` takes besides the receipt.
- **Poll interval is not exempt:** receipt reads are local, but the worker is a
  push that takes seconds to minutes; the contract's 5 s growing by 1.5 to 30 s
  with 20 % jitter (first read immediate) replaces the fixed 2 s.
- **Exits:** the land's own (0 landed, 1 refused or worker died, 3 unreachable,
  4 not observed, 5 answer needed, 2 usage or no receipt) unchanged; new 75
  when the cap ends with the worker still running, 130 and 143 on SIGINT and
  SIGTERM (waiting stops, the worker keeps going). A receipt that turns
  unreadable mid-wait is retried at the next interval, 5 reads in a row, then
  exit 2 as before.
- **Last line:** at 75, 130 and 143, `rerun: greengate land --wait '<receipt>'`
  (plus `--max-wait N` when not 540) is last on stderr. The dead-worker line
  `rerun: greengate land --detach …` stays as it is (exit 1, above).
- **`--json`:** one object: verb, target, state, exit, elapsed_s, cap_s, polls,
  detail (status, verdict, log), rerun. 0 is `ok`, 75 `pending`, 130 and 143
  `stopped`, every other land code `error` (`exit` is the authority). In json
  mode the verdict line moves into `detail` and the dead-worker lines go to
  stderr.

## Phase 1: record

`adr/0027-land-wait-keeps-the-wait-contract.md` (`cli.land-wait-contract`):
exit 75 and `--max-wait` are new public interface. Docs, a `changes/` fragment.

## Phase 2: code (`land_detach.rs`, `land.rs`, `ship_run.rs`)

A `follow` loop with injected clock, pause, read and signal, so unit tests run
without sleeping; `wait` wires it to the receipt, the monotonic clock and the
ship signal handlers. `jittered` becomes `pub(crate)`.

## Verification

- Unit tests: cap, above-570 refusal, each exit, interval growth and jitter,
  the 5-read retry, the `rerun:` line, `--json` keys.
- `cargo test -p greengate --test it -- land_detach`: 75 at a cap of 0 while a
  worker holds the lock, rerun line last on stderr.
