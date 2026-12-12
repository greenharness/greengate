---
status: done
branch: prog/follow-ups/f228-greengate-name-missing-install-in-typecheck
repos: [greengate]
ticket: decisions:follow-ups/f228-greengate-name-missing-install-in-typecheck
plan-id: p-01M9NYGRBQPK5W3M6NENG5K2A7
---
# run-tests-js names a missing install

## Review panel

👉 **Decide:** none — approve if refusing a package with declared dependencies and no install (as the ticket asks) is acceptable.
📍 greengate · 1 phase · 1 PR · next: Phase 1. Panel: backend, lang:rust, lang:typescript, tui, unix (all sonnet).
**Changed by review:** walk up parents for `node_modules`/`.pnp.cjs`; bun lockfile; message leads with cause, no hard-coded typecheck.
**Verdicts:** 5 approve-with-changes; 3 carried (round-2 wording, later-package note, above-root case — the case is tested); words 246 → 437 (×1.8, review-driven detail); remove 0, merge 0.

## Problem

In a checkout with no installed dependencies, `pre-push-run-tests-js` runs
`npm run typecheck`, which fails with `Cannot find module '@typescript/native/package.json'`
in every workspace. The output never says an install is missing, so it reads
as a code error (happier, f160).

## Phases

- [x] Phase 1 — name the missing install: `crates/greengate-runtime/src/hooks/run_tests.rs`, `crates/greengate/tests/it/run_tests_js.rs`. `run_gate` first calls `missing_install_lines(root, folder)`. When the package's `package.json` lists an entry under `dependencies` or `devDependencies` and neither a `node_modules` nor a `.pnp.cjs` exists in the package dir or any parent up to the repo root, it prints (through `say!`, on stdout like every gate line) a warning that leads with the cause: dependencies are not installed for the package (the repo root is named as such, not `.`), run the install command, then push again. The command comes from the lockfile, package dir first, then the root: `yarn install`, `pnpm install`, `bun install`, else `npm install`. A second line says the push is refused and no script ran, without naming which script. It returns `GateRun::Failed` before any script runs, so the first failing package ends the run (one block, not one per workspace) and the exit code is 1 as for any gate failure. A package that declares no dependencies is untouched, so the existing script-only fixtures behave as before. Unit cases cover `declares_dependencies` (`{}`, `{ }`, a missing key, a non-object value, a `dependencies` key inside `scripts`), hoisted and package-level `node_modules` and `.pnp.cjs`, the lockfile commands and a malformed `package.json` (no panic, no warning). An integration test uses a `typecheck` script that writes a sentinel file: with no `node_modules` the sentinel is absent, the line is printed and the exit is 1; with `node_modules` present the sentinel is written.

## Verification

- `cargo test -p greengate-runtime missing_install` and `cargo test -p greengate --test it run_tests_js`.
- `cargo fmt --check`.
- Integration: dependencies and no `node_modules` → exit 1, the install line, no sentinel; with `node_modules` → the sentinel is written; script-only fixtures unchanged.

## Verification results

- `cargo test -p greengate-runtime missing_install`: 2 tests, exit 0.
- `cargo test -p greengate --test it run_tests_js`: all pass, including `a_missing_install_stops_the_gate_before_the_typecheck` (no `node_modules` → exit 1, line printed, sentinel absent; `node_modules` present → exit 0, sentinel written). `cargo fmt --check`: exit 0. `cargo clippy -p greengate-runtime -p greengate --all-targets -- -D warnings`: exit 0. The unit test also passes under `FORCE_COLOR=1`.
- Pilot, built `greengate pre-push-run-tests-js` on a throwaway repo with `devDependencies` and no `node_modules`: exit 1, `run-tests-js: dependencies are not installed for the repo root: run `npm install`, then push again.` then `Push refused; no script ran`, and `ran.txt` was never created.
- Noted: a pushed-tree snapshot of a repository with declared dependencies and no lockfile has no install, so it is refused too (its scripts would fail the same way).

## Non-goals

Which checks run does not change. No install is performed. An empty `node_modules` directory still counts as installed. Refusing is intended (the gate never quietly skips): the ticket asks for exit 1 without the typecheck, so a package whose scripts need no install is refused too until the install is run; that is a stated cost, not a change to which checks run. The `typecheck` output is not parsed.

## Code review

- greengate: backend, lang:rust (unix, tui, lang:typescript left out: one warning line, no new command or flag; the `.js` in the test name is a Rust file)

## Implementation review

- implementation-review (opus): approve-with-changes; fixed: `let _` reasons, `tmp`/`r` names, tick and verification, restored a test's doc comment, `is_empty`, dead line.
- lang:rust (sonnet): approve after the Delta; fixed the same comment, `is_empty`, dead line and the unsanitized `shown` (now `ui::highlight`). Kept as deliberate: `Option<Vec<String>>` return and one long layout test.
- backend (sonnet): approve-with-changes, 3 low; deliberate: an unreadable `package.json` leaves nothing to name and the scripts then surface it; a member's lockfile wins over the root's (wording only); a `node_modules` holding only a cache counts as installed (accepted cost).

## Full reviews (reference)

Round 1: backend (blocking scripts needing no install: deliberate, ticket requires exit 1; layouts, verification, parse cases: accepted), lang:rust (sentinel test, message wording, package-level pnp: accepted), lang:typescript (bun, pnp, package manager: accepted; empty node_modules as absent: rejected), tui (wording, one block: accepted; stderr: rejected, `say!` is the gate stream), unix (accepted). Round 2: backend approve-with-changes, wording only, carried.

<!-- panel: repos=greengate adds=cli reviewers=backend,lang:rust,lang:typescript,tui,unix body-sha=1332e8404528 -->
