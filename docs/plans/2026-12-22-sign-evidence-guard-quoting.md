---
status: done
branch: prog/follow-ups/f87-sign-evidence-hint-windows-bash
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f87-sign-evidence-hint-windows-bash
plan-id: p-01MAERCEH9P54BP3A9HE1F8PRN
---
# The sign evidence guard parses in bash

## Review panel

👉 **Decide:** none — approve if rewording the guard is enough.
📍 greengate · 3 phases · 1 release · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet), codex.
**Changed by review:** hardened tests; Git Bash lookup never skips; template-equality test verifies the copies.
**Verdicts:** 3 approve, 3 approve-with-changes; 1 carried (name the new test); words 486 → 596 (×1.23); remove 0, merge 0.

## Picture

```
line 1:  : "${GATE:?... in this step's env}"
                               ^ opens a quote inside ${...}

             before                     after
GATE set     syntax error, exit 2       runs the case
GATE unset   hint plus half a script    the hint only
Windows      test ran WSL's bash        test runs Git Bash
```

One apostrophe breaks every copy of the block, set or unset.

## Goal

The `sign evidence` block that `ci-snippets` writes into consumer workflows runs. Its `GATE` guard prints its hint and nothing else, and Windows CI tests it under Git Bash.

## Observed

- macOS bash 3.2.57 and 5.3.20, body from `origin/main`: with `GATE` set, `syntax error near unexpected token ';;'`, exit 2, for every `STATUS`. With `GATE` unset, the message runs on into the script.
- Windows runner, actions run 51046096308 (a probe branch, since deleted): Git Bash 5.3.20 with `GATE` unset printed `/usr/bin/bash: line 3: GATE: set GATE: ci-main-<family> (rust, go, python or js) in this steps env}"` followed by the script.
- Same run, the old body (no guard): `/usr/bin/bash: line 5: GATE: unbound variable`.
- Same run: `Command::new("bash")` started `C:\Windows\System32\bash.exe`, the WSL launcher, which writes "no installed distributions" to stdout and nothing to stderr. That is why f80's test saw an empty stderr.
- No tag contains the guard commit (`git tag --contains e81f841c0` is empty), so no released binary ships it. The templates on `main` do carry it.

## Non-goals

No other snippet changes. No change to the other `#[cfg(unix)]` tests in `ci_templates.rs`. No release.

## Code review

- greengate: unix, lang:rust (backend left out: no service code; platform: the templates change message text only, no job, trigger or permission; tui: no terminal interface)

## Behaviour

With `GATE` set, the block reports the signature or fails on a missing one, as before f80. With `GATE` unset it stops with one line naming `GATE` and `ci-main-<family>`.

## Phases

- [x] Phase 1 — reword the guard to `in the env of this step` (no apostrophe) in `crates/greengate-runtime/templates/ci-snippets/sign-evidence.txt`, `templates/ci/github/rust.yaml`, `templates/ci/github/go.yaml`, `templates/ci/github/python.yaml`, `templates/ci/github/js.yaml`, `templates/ci/forgejo/rust.yaml`, `templates/ci/forgejo/go.yaml`, `templates/ci/forgejo/python.yaml`, `templates/ci/forgejo/js.yaml`.
- [x] Phase 2 — in `crates/greengate/tests/it/ci_snippets.rs`: drop `#[cfg(unix)]`; on Windows run Git's `bin/bash.exe`, found upward from `git --exec-path`, never the bare name (first ancestor holding `bin/bash.exe`; panic naming the exec path if none, no skip, no fallback); keep the unset-`GATE` test and require a one-line stderr and an empty stdout; add a test that runs the block with `GATE` set, in a temp `Repo` with one commit as `current_dir`, `GIT_*` stripped with `Repo::strip_git_env_impl`: `STATUS=pushed` (exit 0, stdout the whole `ci-main-rust signed by ci@main for tree <short HEAD^{tree}>: pushed` line, the hash read through `Repo::git`, empty stderr) and `STATUS=failed` (exit 1, `::error::` on stdout, the `next:` hint on stderr).
- [x] Phase 3 — release note fragment `changes/f87-sign-evidence-guard.md`; ticket Resolution in `docs/programmes/follow-ups/f87-sign-evidence-hint-windows-bash.md`.

## Decision log

- 2026-12-22 — the message is reworded rather than the quote escaped, because an escape inside `${…:?…}` inside double quotes is read differently across shells.
- 2026-12-22 — the PR carries the `full-ci` label, so the Windows job runs on it.
- 2026-12-22 — rollback is fix-forward: reverting this PR alone restores a block that does not parse.

## Verification

- Phases 1 and 2, `PATH=/bin:$PATH cargo test -p greengate --test it the_sign_evidence_block` under bash 3.2. Expected: both `..._gate_is_*` tests fail on the old body and pass on the new. Actual: old body, `1 passed; 2 failed`; new body, `3 passed; 0 failed`.
- Phase 1, `every_embedded_snippet_equals_the_block_in_both_templates` and `every_copy_of_the_snippets_is_identical`. Expected: pass. Actual: both `ok`.
- Windows: the `windows` job on the PR is a merge condition, in the PR body.

## Implementation review

- implementation-review: approve-with-changes; `r` renamed, wording fixed; Delta approve-with-changes, both left items are this commit; 100k+31k tokens, 64 s.
- unix: approve; 48k tokens, 27 s.
- lang:rust: approve-with-changes, `git --exec-path` status checked; Delta approve; 54k+14k tokens, 45 s.

## Full reviews (reference)

Round 1: backend approve-with-changes (52k, 163 s; 4 findings), lang:rust approve-with-changes (49k, 100 s; 4), platform approve-with-changes (39k, 92 s; 2 low), tui approve (14k, 12 s), unix approve-with-changes (21k, 49 s; 3). All findings accepted.

Round 2: backend approve-with-changes (40k, 102 s), lang:rust approve-with-changes (40k, 57 s), platform approve (18k, 19 s), tui approve (13k, 9 s), unix approve (15k, 11 s). The one low finding, raised by three seats, is carried into implementation: the new test is named `the_sign_evidence_block_reports_the_signature_when_gate_is_set`.

Codex: approve, no findings.

<!-- panel: repos=greengate reviewers=backend,lang:rust,platform,tui,unix body-sha=aa0456065b96 -->
