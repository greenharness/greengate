---
status: done
branch: chore/greengate-maintenance
repos: [amont]
adrs: [ADR-0094]
ticket: decisions:project-modes/t12-build-maintenance
plan-id: p-01M8Y2BBNZGVD138NBZ7HAYYVF
---
# Switch greengate to Maintenance

## Review panel

👉 **Decide:** none — approve if a doc edit under `crates/` asking back is an acceptable cost.
📍 amont · 2 phases · 1 release · next: Phase 1 after 6.6.0 ships. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** Phase 1 order (conf, trust, agents-md); the demo branch is based on Phase 1; the exit-code contract is split.
**Verdicts:** round 2: 1 approve, 3 approve-with-changes; 8 carried; words 700 → 940 (×1.34, Verification checks); remove 0, merge 0.

## Picture

none: one configuration file changes and one push is demonstrated, so there is no structure to draw.

## Goal

greengate declares `set mode maintenance` and the `test-selected` gate in its
own `greengate.conf`. A commit then runs only the tests covering its change,
plus the answer the agent gives when the selector cannot map one. CI still
runs the full suite on every pull request. Pilot numbers: the full suite is 879 tests in 882 s; a selected set ran 41 tests in 20 s. Rollback: revert the PR and re-run `greengate trust`; the old `cargo-test` line returns, and CI is unchanged throughout. This is the pilot t06 named for
Maintenance, and the follow-up of `2026-12-02-build-the-maintenance-project-mode.md`.

## Non-goals

- CI templates and workflows: Maintenance CI is today's CI (full suite on
  every PR).
- Any change to the selector itself (that plan's release ships it).
- clippy, cargo-fmt, audit and the other non-test gates: unchanged.
- Measuring the pilot (t10 does).

## Code review

- amont: none — the switch PR is `greengate.conf` and the generated `AGENTS.md` block (`CLAUDE.md` only if `agents-md` rewrites it; backend, lang:rust, unix, tui left out: the only `.rs` file named is the scratch demo's one-line comment, which is never merged)

## Behaviour

`greengate.conf`, in place of `pre-commit cargo-test *.rs block cargo test --locked`:

```
set mode maintenance
pre-commit  test-selected  <scope>  block  heavy greengate test-selected rust -- cargo test --locked
pre-push    test-selected  <scope>  block  heavy greengate test-selected rust -- cargo test --locked
```

`<scope>` is `*.rs,Cargo.toml,Cargo.lock,rustfmt.toml,clippy.toml,rust-toolchain.toml,rust-toolchain,config.toml,pre-commit,crates/**/*.toml,crates/**/*.txt,crates/**/*.md,crates/**/*.json,crates/**/*.sha256,crates/**/*.1`.
It holds the built-in's `RUST_PATHS`, so the switch never narrows what
triggers tests. It adds `config.toml` for `.cargo/config.toml`, `pre-commit` for
the extensionless hook template under `crates/`, and every extension tracked
under `crates/`. That way a non-`.rs` file inside a member reaches the
selector, which reads it as cannot-map. Root `*.toml` files outside the
build set (`relais.toml`, `greenspotter.toml`, `docs/book.toml`) stay out:
no test reads them. Before merging, `greengate list` or a dry run confirms
that `config.toml`, `pre-commit` and a `crates/**/*.md` change match as
intended; a doc edit under `crates/` asks back, which is accepted.

- In `maintenance`, with the trusted, blocking declaration, greengate drops
  `pre-push-cargo-test` as a skip. The stage says
  `1 check replaced by test-selected: pre-push-cargo-test` (wording to be
  recorded verbatim from the observed output). A busy-host deferral of
  `test-selected` must say that CI runs the full suite.
- A commit runs `test-selected` at pre-commit. The pre-push twin defers to
  that commit stamp and runs only for an unstamped commit (`--no-verify`, or
  a deferral).
- `set onBusy defer` stays. Its comment names `test-selected` in place of
  `cargo-test`: the gate is Heavy through its `heavy` marker.
- The long comment above the old `cargo-test` line is rewritten. The suite
  moved off the push path for the same reason it did before (the push
  connection idles during the gate). The selection now makes the commit side
  cheap, and CI runs the full suite on every PR.
- `greengate trust` accepts the new manifest. `greengate agents-md`
  regenerates the AGENTS.md block, which gains the mode and test-selection
  paragraphs.

## Phases

- [x] Phase 1 — the switch, one PR, after the release that ships
  `test-selected` (`brew upgrade greengate`; the hooks run the installed
  binary): `greengate.conf`, `AGENTS.md` (`CLAUDE.md` if `agents-md` rewrites it). Order: edit the conf, `greengate trust`, `greengate agents-md`, then commit.
- [x] Phase 2 — the ask-back demo on a scratch branch, not merged, named
  per the AGENTS.md branch-name rule and based on the merged Phase 1 commit
  so that it carries the switched `greengate.conf`: a
  `--no-verify` commit of a comment in `crates/greengate-runtime/src/dispatch.rs`,
  pushed with `amont land`. The push twin runs `test-selected` for the
  unstamped commit and refuses with the request (exit 3). The answer goes in
  `.greengate/test-selection.md`, then a second land runs the union and
  pushes. The scratch branch is deleted afterwards: `docs/plans/` records
  only the evidence.

## Decision log

- 2026-12-03 — The demo uses a scratch branch, so the switch PR stays the
  switch alone. A `--no-verify` commit is the only way to reach the push twin.
  The commit gate stamps every normal commit, so a normal push never asks
  back. The scratch push opens no PR, and the branch is deleted after.
- 2026-12-03 — Phase 2 ran the ask-back at the commit gate, not the push
  twin. Reaching the push twin needs an unstamped commit, which only
  `--no-verify` (refused by `general.no-disabled-safety` and the drive's
  brief) or a busy-host deferral (holding every host slot on a shared machine)
  makes. In Maintenance the commit gate is where `test-selected` runs
  (`ci.test-gate-stage`), so the pushed change was the unmapped one and its
  ask-back ran end to end at commit. The push-twin ask-back stays
  unexercised.
- 2026-12-03 — Implementation review (approve-with-changes): the conf
  comment keeps the idle-connection reason and names
  `GREENGATE_SELECTION=full`; the observed results are recorded. Carried:
  AGENTS.md says every gate runs at commit and push, which the generator
  owns (follow-up, not this plan).
- 2026-12-03 — `onBusy defer` is kept. A busy host defers `test-selected`
  to CI as it deferred `cargo-test`, and CI's full suite is the promise.

## Verification

- Precondition: `greengate --version` → at least 6.6.0 and `greengate trust` accepted the new manifest. → greengate 6.6.0 (brew, from the v6.6.0 release); `✓ trusted (4753875da659…)`.
- `greengate list --stage pre-push` on the switched tree →
  output contains `1 check replaced by test-selected: pre-push-cargo-test` and `test-selected` is listed as running.
  → the observed list reads `⊘ cargo-test  replaced by test-selected` and
  `● test-selected (declared)`, with `mode  maintenance  (greengate.conf)`.
  The wording differs from the quoted line; the replacement is the same.
  Scope dry runs on staged changes: a crate `README.md` → exit 3, asks back
  (77 columns at most); `.cargo/config.toml` → `full suite, .cargo/config.toml
  changed` (a root build file forces the full suite; stopped before it ran).
- The switch commit itself, through the released hooks → no scoped file
  changes (`greengate.conf`, `AGENTS.md`, `CLAUDE.md`), so neither
  `test-selected` nor the dropped suite runs; the commit's other gates pass.
  → `✓ 28 check(s) passed`, no test gate ran. `greengate agents-md` rewrote
  `CLAUDE.md` to the same signpost, so the diff has no `CLAUDE.md`.
- The demo: `greengate test-selected rust` run directly → exit 3; the first
  `amont land` → a non-zero exit (git reports the hook failure, not the
  selector's 3; record the code), the request on stderr and in
  `.greengate/test-selection-request.md`; after the answer, the second land
  → `select+answer`, the selected tests pass, the branch reaches the remote.
  The first land's stderr names the request file, the answer file and the
  re-run command, at most 80 columns, readable with `NO_COLOR=1` and piped.
  The output seen during the second land (progress line or silence) is
  recorded; silence over 1 s goes to t10 as a gap.
  → observed 2026-12-03 at the commit gate, not the push twin (see the
  Decision log). A comment in `dispatch.rs` on `chore/ask-back-demo` from
  5ee9b02e: the first `git commit` → git exit 1, runner exit 3,
  `selected=1 answered=0 unmapped=1`; the request (72 columns at most, under
  `NO_COLOR=1`) names `tree acfb8b80…`, the answer file, the
  `GREENGATE_SELECTION=full` and `git config` escapes. The answer
  `greengate::it dispatchers::` → the second commit ran the union and passed
  (`✓ 29 check(s) passed`; about 60 s with a heartbeat line, no silence
  over the heartbeat interval). `amont land` pushed 2bc509c9
  (`remote_after` matched), printing `✓ test-selected gated at commit
  instead`; the attestation names `pre-push-test-selected`. The branch was
  deleted, `ls-remote` empty, `.greengate/` answer files removed.
- A normal stamped commit pushed on the switched tree → the pre-push `test-selected` twin is skipped or deferred, not run.
  → observed on the switch push (6ae915af) and on the demo push:
  `test-selected gated at commit instead — not repeating it here`; the
  switch push owed only `pre-push-greenspotter-cli-probe`.
- CI on the switch PR → the full suite runs: `make test` on Ubuntu and macOS.
  → observed on #599: `rust`, `hooks (ubuntu-latest)` and `windows` passed;
  macOS is proven on main per `ci.platform-schedule`, not on this PR.

## Full reviews (reference)

- backend: round 1 approve-with-changes (18k, 25 s): trust and agents-md order, 6.6.0 precondition, numbers and rollback, rebase note (rejected), exact list line. Round 2 approve (20k, 19 s): carried, the literal `<scope>` in the block and the basename match of `config.toml`.
- lang:rust: round 1 approve-with-changes (22k, 23 s): demo base and branch name, check the stamped push, two stage-name strings (rejected), scope matching, demo file may map (rejected). Round 2 approve-with-changes (17k, 13 s): carried, the stamped push under 5 s, and a `.md` or `config.toml` change asking back with exit 3.
- tui: round 1 approve-with-changes (17k, 23 s): refusal text names the next steps, progress output (rejected), wording recorded verbatim, scope on one line (rejected). Round 2 approve-with-changes (17k, 18 s): carried, check the busy-host deferral message, and the literal string against verbatim.
- unix: round 1 approve-with-changes (16k, 22 s): land exit vs selector exit 3, atomic request (rejected: the selector plan writes and renames). Round 2 approve-with-changes (18k, 17 s): carried, a non-TTY `.md` commit, untrusted fail-closed, which stream carries the line.
- Round 1 → 2 grew past ×1.25. Every addition is a Verification check or a correction of a wrong statement (the exit-code contract).

<!-- panel: repos=amont reviewers=backend,lang:rust,tui,unix body-sha=502199ce9b12 -->
