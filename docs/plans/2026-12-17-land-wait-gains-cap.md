---
status: done
branch: prog/bounded-waits/t11-land-wait-gains-cap
repos: [greengate]
ticket: decisions:bounded-waits/t11-land-wait-gains-cap
plan-id: p-01MA2AKHD3H34NB60DV8QS6RXH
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
  flags `--wait` takes besides the receipt; `--max-wait` joins `VALUED` (with an
  `--max-wait=` arm), `parse_options` stops counting `--json` against `--wait`,
  and `--max-wait` without `--wait` is a usage error.
- **Poll interval is not exempt:** receipt reads are local, but the worker is a
  push that takes seconds to minutes; the contract's 5 s growing by 1.5 to 30 s
  with 20 % jitter (first read immediate) replaces the fixed 2 s.
- **Exits:** the land's own (0 landed, 1 refused or worker died, 3 unreachable,
  4 not observed, 5 answer needed, 2 usage or no receipt) unchanged; new 75
  when the cap ends with the worker still running, 130 and 143 on SIGINT and
  SIGTERM (waiting stops, the worker keeps going). A receipt that turns
  unreadable mid-wait is retried at the next interval, 5 reads in a row, then
  exit 2 (the land's own code, a stated deviation from the ADR's 1 or 11,
  recorded in the ADR; about 65 s of retries, never past the cap). A receipt
  missing on the first read exits 2 at once; a good read resets the count.
- **Last line:** at 75, 130 and 143, `rerun: greengate land --wait '<receipt>'`
  (plus `--max-wait N` when not 540) is last on stderr. The dead-worker line
  `rerun: greengate land --detach …` stays as it is (exit 1, above).
- **Progress and stop lines (ADR-0114 section 5):** a receipt has one state
  change, running to final, and the wait ends on it, so no mid-wait progress
  line exists beyond the first `waiting on` line; on a signal or at the cap one
  line says the wait stopped, then `rerun:`.
- **`--json`:** one object: verb, target, state, exit, elapsed_s, cap_s, polls,
  detail (status, verdict, log), rerun. 0 is `ok`, 75 `pending`, 130 and 143
  `stopped`, every other land code `error` (`exit` is the authority). In json
  mode the verdict line moves into `detail` and the dead-worker lines go to
  stderr.

## Phase 1: record

`adr/0027-land-wait-keeps-the-wait-contract.md` (`cli.land-wait-contract`):
exit 75 and `--max-wait` are new public interface. Docs, a `changes/` fragment.

## Phase 2: code (`land_detach.rs`, `land.rs`, `ship_run.rs`), same PR as Phase 1

A `follow` loop with injected clock, pause, read and signal, so unit tests run
without sleeping. The real pause is sliced like ship's (`SIGNAL_SLICE`) and
checks `RECEIVED_SIGNAL`, because a sleep resumes after EINTR;
`RECEIVED_SIGNAL` and `install_signal_handlers` become `pub(crate)`. The
lock-free re-read (the worker may have finalized between the read and the
lock) is immediate and part of the same poll, no pause, and the
died-worker check (exit 1) runs before the cap check; `wait` wires it to the receipt, the monotonic clock and the
ship signal handlers. `jittered` becomes `pub(crate)`.

## Verification

- Unit tests: cap, above-570 refusal, each exit, interval growth and jitter,
  the 5-read retry, the `rerun:` line, `--json` keys.
- `cargo test -p greengate --test it -- land_detach`: 75 at a cap of 0 while a
  worker holds the lock, rerun line last on stderr.
- `--max-wait 571` exits 2; `--max-wait 0` on a finished receipt gives that
  receipt's land exit; a running receipt with a free lock at the deadline
  exits 1, not 75; SIGTERM mid-wait exits 143 within about 1 s with the worker
  alive; `--json` stdout is exactly one object at 0, 75, 130 and 2.

## Code review

- greengate: backend, lang:rust, unix (public exit code 75 and flag `--max-wait`; tui left out: no screen)

<!-- panel: repos=greengate adds=contract -->

## Verification results

Observed 2026-12-25 on the branch rebased onto `origin/main` (input → expected → actual):

- `cargo test -p greengate-runtime` → all pass → 1273 passed, 1 ignored; `land` filter 71 passed, with the cap, jitter at draws 0.0 and 1.0, the 5-read retry, the at-cap failed read and the `--json` keys.
- `cargo test -p greengate --test it -- land_detach` → 75 at a cap of 0 with the rerun line last, 143 on SIGTERM after the first line, one object per `--json` run → 30 passed.
- `land --wait=/nope --max-wait 571 --json` → exit 2, the wait object → exit 2, `"state":"error"`, `"cap_s":540`.
- `land --wait /nope --max-wait 60 --json` → exit 2, the given cap → exit 2, `"cap_s":60`.
- Running receipt, lock held, real clock, SIGTERM 2 s in → 143 within about 1 s, `rerun:` last → 143 after 0.04 s, `rerun: greengate land --wait '<r>'` last, stdout empty.
- Same, SIGINT with `--json` → 130 and one object → 130 after 0.04 s, one object with `"state":"stopped"` and `"rerun"`.
- Same, `--max-wait 0 --json` → 75, one object → 75, `"state":"pending"`, `"cap_s":0`, rerun with `--max-wait 0` last on stderr.
- Running receipt, lock free, `--max-wait 0` → exit 1, not 75 → exit 1, `worker 1 died` and its `rerun: greengate land --detach` line.

## Implementation review

- implementation-review: approve-with-changes, then the Delta and the confirming Delta. Fixed: flag args into `WaitOutput`, `State` enum, the `--wait=` usage object, the SIGTERM sleep, the jitter test, the comments and help. Deliberate: the `< 5 s` bound is a cap check (message now says so), and the real timing is recorded above. Cost ~266k tokens, 172 s.
- backend: approve-with-changes, then approve. Deliberate: a failed read at the cap stays exit 2, now stated in ADR-0027 and `--help`. Fixed: `cap_s` passed to `usage_json`, with a test. Cost ~145k tokens, 75 s.
- lang:rust: approve-with-changes, then approve on the Delta. Cost ~138k tokens, 75 s.
- unix: approve-with-changes, then approve on the Delta. 130/143 from an interrupted land are documented as such in ADR-0027. Cost ~118k tokens, 87 s.

## Outcome

Done: `land --wait` keeps the land's exits and adds the cap (`--max-wait`, default 540, refused above 570) and 75, with 130/143 on a signal and `rerun:` last. The bounded-waits ticket t11 closes when this PR merges.
