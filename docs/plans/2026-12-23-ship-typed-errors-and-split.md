---
status: done
branch: prog/follow-ups/humane-tunnel-ship-code-gets-typed-errors-and-a-split
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/humane-tunnel-ship-code-gets-typed-errors-and-a-split
plan-id: p-01MAH514E8SKCM15W4HCA0973Q
---
# Ship typed errors and split

## Review panel

👉 **Decide:** none; the agent takes the reviewed plan (programme drive, ADR-0080).
📍 greengate · 1 phase · done. Panel: architect, backend, lang:rust, po, tui, unix (sonnet).
**Changed by review:** more forge helpers leave the flow file; `ci wait` keeps its own classification; new `live:` tests.
**Verdicts:** 6 approve-with-changes, lang:rust approve on the delta; 6 carried; words 509 → 777 (×1.53), accepted as protecting moved code; codex: usage limit.

## Picture

```
 today: one file                after this plan
 ship_run.rs                    ship_run.rs             ship_gateway.rs
 ├ flow ─> Gateway ─┐           ├ flow ─> Gateway <──── CliGateway
 ├ CliGateway <─────┘           └ conclude                   │
 └ conclude ─> fast_forward()       └─> Gateway::fast_forward┘─> live_ff
```

The merged run now reaches the live checkout through the `Gateway` seam.

## Goal

`greengate ship` gets typed errors (`GatewayError`, `LiveFfError`,
`OptionsError`), a `ShipStatus` enum with `exit()`, and a gateway file of its
own, so a later second caller of the live fast-forward (bot mode) goes through
`Gateway::fast_forward`. Nothing a person or a caller sees changes.

## Non-goals

- No behaviour change: same stdout, stderr, `--json` bytes and exit codes.
- Bot mode (`greengate.ship.mode`) and anything from tickets `f90` and `f91`.
- `ci wait` keeps its own exit constants and its string-typed `Read`: it turns
  a `GatewayError` into its `Display` string (`map_err`) where it calls
  `read_forge` and `checks`.
- `live_ff::Outcome::LeftAlone` keeps its `String` reason.
- No release and no change fragment: nothing is user-visible.

## Code review

- greengate: backend, lang:rust (unix, tui left out: no process or output change, code is moved as it is)

## Behaviour

Unchanged. Every error's `Display` is the string printed today.

## Phases

- [x] Phase 1 — the refactor: `crates/greengate-runtime/src/ship_run.rs`,
  `crates/greengate-runtime/src/ship_gateway.rs`,
  `crates/greengate-runtime/src/ship_command.rs`,
  `crates/greengate/src/main.rs`,
  `crates/greengate-runtime/src/live_ff.rs`,
  `crates/greengate-runtime/src/ci_wait.rs`,
  `crates/greengate-runtime/src/lib.rs`.
  - `ship_gateway.rs`, declared `#[cfg(unix)]` in `lib.rs` like `ship_run`,
    takes `CliGateway` and its impls, `Exec`/`exec`,
    `git_output`, `config`, `parse_view`, the merge-failure classifiers,
    `resolve_pr`/`Resolve`, `github_reports`/`forgejo_reports`,
    `client_cert_from`, `over_curl`, `with_cert_hint`, `netrc_path`,
    `check_netrc` (with their constants), and
    `live_checkout`/`shell_quote`/the live fast-forward,
    the last as the body of `CliGateway`'s `Gateway::fast_forward`.
    `command` builds the gateway through a `pub(crate)` constructor, `ci_wait.rs`
    imports from the new file, and both module docs say what each file holds.
  - `ship_run.rs` keeps the `Gateway` trait, which gains the required method
    `fast_forward(&self) -> String` (the `live:` clause). `conclude` takes the
    gateway and calls it, only on exit 0, as today. `CliGateway`'s body also
    keeps printing the `live: left alone (...); run: git -C <dir> pull
    --ff-only` stderr line.
  - `GatewayError` (`NotFound`, `Call`, `Response`) is the error of
    `view`, `checks` and `read_forge`; the not-found classification moves from
    `names_no_such_pull_request` into its constructor. The scripted gateway keeps
    its `String` errors and converts them through that same constructor, so the
    not-found test still ends 3.
  - `ci_wait.rs` turns a `GatewayError` into its `Display` string and keeps
    `classify_error` on that text; it never matches on `GatewayError::NotFound`,
    whose rule is narrower than its own.
  - `OptionsError` is `parse_options`'s error; `LiveFfError` is the error
    inside `live_ff.rs`, turned into the `LeftAlone` reason at
    `fast_forward_live`.
  - `ShipStatus` replaces `Flow`'s `exit` and `status` pair: `exit()`,
    `as_str()` (the `--json` `status`) and `state()` (the contract's `state`),
    with `NotFound` and `OutcomeUnknown` both having `as_str()` `unknown`
    (`state()` is `unknown` for `NotFound`, `blocked` for `OutcomeUnknown`) and
    `Interrupted(signal)` exiting `128 + signal`. It also covers usage, and
    `fail` takes a `ShipStatus` instead of an exit number, so there is one table.
  - Existing tests change only how they reach a value (`flow.status.exit()`,
    imports, the scripted gateway's new method), never what they assert. The one
    exception: `each_exit_maps_to_the_contracts_state` moves to `ShipStatus`
    values and keeps every row, exit 2 as the usage variant (`state()` is
    `error`).
    New tests pin `ShipStatus`'s table and each error's `Display` text.
    A unit test counts the scripted gateway's `fast_forward` calls through
    `conclude` (one on exit 0, none otherwise), one pins that `ci wait` still
    reads a 422 as not found, and integration tests in
    `crates/greengate/tests/it/ship.rs` pin the `live:` clause of a merged pull
    request and the left-alone stderr line on a dirty live checkout.

## Decision log

- 2026-12-23 — The `Gateway` trait stays in the flow file: it is the flow's
  port, and the ticket asks that `CliGateway` and the `fast_forward`
  definition leave, not the declaration. decided-by: agent (ADR-0080).
- 2026-12-23 — `Gateway::fast_forward` returns the `live:` clause as a
  `String`, because a typed outcome would have no second reader until bot mode.
  decided-by: agent (ADR-0080).
- 2026-12-23 — `command` moves to a third file, `ship_command.rs`, and
  `http_status` sits beside `GatewayError`: the implementation review found
  that the two files imported each other. decided-by: agent (ADR-0080).

## Verification

- `cargo test -p greengate-runtime` and `cargo test -p greengate ship` → all
  pass, the `ship` assertions unchanged → 1257 passed (1 ignored) and 46 passed,
  0 failed; `cargo clippy --all-targets -D warnings` exits 0. The two new
  `live:` tests also pass against the `origin/main` binary
- `grep -nE 'struct CliGateway|fn fast_forward|fn live_checkout|live_ff::'` on
  `ship_run.rs` → only the trait declaration and the scripted test gateway's
  method → those two lines only; the four types exist once each, no `state_word`
- Binary from the branch against binary from `origin/main`, each in its own
  scratch clone at the same commit (exit 0 fast-forwards the main worktree,
  never the live checkout), once clean and once with a tracked file modified,
  on `ship --help`, a bad `--wait`, an unknown flag (with `--json`), `ship <n>
  --wait 0` with and without `--json` on a merged PR, and `ship 999999999
  --wait 0 --json` and `ci wait --pr 999999999 --wait 0 --json` → identical
  stdout, stderr and exit (bar `elapsed_s` and the clone path) → identical in all 14
  cases against `3d988a361`, merged runs (#855) exit 0, `live:` fast-forwarded
  when clean and left alone when dirty. Signals: the integration tests (130, 143)

## Implementation review

- implementation-review: round 1 approve-with-changes (import cycle, a weak name: fixed); delta approve-with-changes, only plan bookkeeping, done here (209k + 65k tokens).
- backend: approve (80k).
- lang:rust: round 1 approve-with-changes (rerun by variant, private helpers: fixed); delta approve (92k + 26k).

## Outcome

The flow file names no adapter: `ship_command.rs` builds `CliGateway`, and bot
mode's second caller asks `Gateway::fast_forward`. Unreleased; nothing visible.

## Full reviews (reference)

- Round 1: backend (63k), lang:rust (64k), tui (48k), unix (41k): all approve-with-changes; 16 findings, all applied.
- Round 2: backend (49k), lang:rust (34k), architect (51k), po (44k): approve-with-changes. Applied: the two high ones.
- Final delta: backend (34k) approve-with-changes, lang:rust (29k) approve.
- Codex: ⚠ exit 1 twice, usage limit.
- Carried into implementation: `GatewayError` and `http_status` are defined in one place, `http_status` moving with the adapter and `GatewayError` beside the trait with no import back into the flow beyond it; adapter tests move with their code; the two new integration tests are committed first and pass on unmoved code; the scratch clone is of the GitHub remote, reset behind origin before each merged run, and the merged runs exit 0; `ci_wait.rs` converts at `view` too; a grep shows the four types and no `state_word`.

<!-- panel: repos=greengate adds=contract reviewers=architect,backend,lang:rust,po,tui,unix body-sha=661dd395887e -->
