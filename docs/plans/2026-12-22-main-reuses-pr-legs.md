---
status: done
branch: prog/follow-ups/f341-greengate-ci-and-templates-reuse
repos: [greengate]
adrs: [ADR-0110, ADR-0080]
ticket: decisions:follow-ups/f341-greengate-ci-and-templates-reuse
plan-id: p-01MADWN62Z9K0M1KQQYDSF97G8
---
# Main reuses a pull request's legs

## Review panel
👉 **Decide:** none — agent-run programme ticket; the bet is that reuse is a safe fallback to signatures.
📍 greengate · 2 phases · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet), codex.
**Changed by review:** PR signing kept; reuse bounded and fail-open; tool versions in template gate lines.
**Verdicts:** round 1-2 approve-with-changes, one delta blocker fixed, final approve; 3 carried; words 926 → 1180 (×1.27).
📄 Full reviews: [2026-12-22-main-reuses-pr-legs.reviews.md](2026-12-22-main-reuses-pr-legs.reviews.md)

## Picture

```
 PR (merge ref, tree T)                 push to main (tree T)
   leg passes                             verify: signature? -> skip
   └ last step: record ── annotation ──▶    else reuse <leg>: skip it
   sign job (may be late, or a fork)      sign: signs the reused gate
```

The picture shows main skipping a leg on a signature first, and else on the pull request's record of it.

## Goal

Phase 3 of decisions `docs/plans/2026-12-13-ci-reuses-pr-and-version-proof.md`
(ADR-0110, `ci.pr-proof-reuse`): greengate's CI and `templates/ci/github/*`
skip on main a leg the pull request passed on the same tree, and sign it.

greengate's pull requests already sign, and main skips what those signatures
cover, matched on declared inputs. Reuse is the fallback when no signature
exists: each leg records as it finishes, while `sign` waits for every leg.
Observed: release PR #806 merged 19 min before its `sign` job ran (a macOS
leg hung), and main run 50828000093 re-ran all eight gates on that same tree.

Measurement, before (2026-12-08 to 2026-12-22, `gh api`, pushes to main):
142 pushes (71 a week). Minutes and runs: `hooks (macos-latest)` 1205 in 94,
`load (macos-latest)` 348 in 94 (777 macOS leg minutes a week);
`hooks (ubuntu-latest)` 87 in 18, `rust` 27 in 18. Runs where the merged pull
request had passed the same leg on the same tree, so reuse could have
skipped it: 1 per macOS leg, 1 or 2 per Linux leg. The saving is small; the
templates, whose main re-runs every suite, are where it pays.

## Non-goals

- No `@version-exempt` in greengate: `.github/greensummit-inputs` declares
  gates, which closes the version route (ADR-0110), and a release bump also
  edits `greenharness.toml` and deletes `changes/*.md`, which the version
  form does not blank.
- Pull requests keep signing: dropping it would lose declared-input reuse on
  a branch's later commits.
- No functional change to `release.yaml`: `proven` reads main's notes.
- No Forgejo change (ADR-0110: GitHub first). No new template `sign` job:
  greengate#788 added it.

## Stock option

`actions/cache` cannot carry this: a pull request's cache is not visible to
main and proves no command. A merge queue needs a paid plan on private
repositories. Taken: greensummit's released `reuse/`, as it ships.

## Code review
- greengate: platform, unix, lang:rust (backend left out: no service code; tui left out: no interactive output)

## Behaviour

greengate `ci.yaml`:

- Each leg (`rust`, `msrv`, `deps`, `hooks` x2, `load` x2) ends with
  `reuse` `mode: record`, one gate, on the default `success()`. Windows
  records after its job's last step, only when `cargo test` succeeded, with
  `platform: x86_64-windows`; reuse skips that step, not the job.
- `verify` declares `permissions:` `contents`, `actions`, `checks`,
  `pull-requests`: read. On a push to main it runs one `reuse` step per gate
  no signature covers, with `workflow: .github/workflows/ci.yaml`, the leg's
  check-run name, platform and gate line, `timeout-minutes: 1` and
  `continue-on-error: true`: any failure leaves the output empty and the leg
  runs. `verify`'s job `timeout-minutes` rises from 10 to 30, above the sum
  of the step timeouts.
- `ci-attest-verify-plan.sh` takes `REUSED_LINUX`, `REUSED_MACOS`,
  `REUSED_WINDOWS` (space-separated names, whole-word match) and one
  `WHY_<GATE>` summary each (gate upper-cased, `-` as `_`: `WHY_CI_RUST`, read
  as `${WHY_CI_RUST:-}`; the `ran: ` prefix stripped, and `the reuse step
  gave no answer` when empty). A reused gate does not run:
  `<gate>: skipped, reused <leg> from run <id> (ADR-0110)`; otherwise
  `<gate>: running, no valid signature; not reused: <reason>`. `schedule`
  reuses nothing.
- `verify` outputs the three lists; `ci-attest-sign-plan.sh` reads them as
  the same variables and signs each beside the result files, only for a gate
  `expected()` declares on that platform, once, also when no results
  directory exists (every leg reused).
- A pull request labelled `no-pr-sign` is not signed. It only removes trust,
  and lets a pilot show the fallback.

Templates (`templates/ci/github/{rust,go,python,js}.yaml`):

- The suite job ends with `record` of `ci-main-<lang>`; on a push to main it
  asks `reuse` first, and a reused gate skips the check steps. `sign` then
  signs `ci-main-<lang>` as if they had run.
- The gate's command is the job's check commands on one line joined by
  `&&`, and ends with the resolved tool versions as a comment. `reuse` runs no
  shell over its input, so a step after tool setup and installs, before
  `reuse`, reads the versions (`rustc`, `go`, `node`, or `python`, `pytest`,
  `ruff` and `pyright`) and writes the whole gate line to `$GITHUB_OUTPUT`.
  `reuse` and `record` both read that output, so another version hashes
  differently and runs. Setup and installs are never skipped. `workflow:` is derived at run time
  from `GITHUB_WORKFLOW_REF`, so a renamed copy still matches.
- `maintenance` only: JS reads `needs.mode.outputs.mode`; Rust, Go and
  Python gain the `greengate project mode` snippet, verbatim with markers.
- The job gains `contents`, `actions`, `checks`, `pull-requests`: read (JS
  keeps `statuses: write`).

**Who stops a route.** The agent or person handling a red run on main that
fails a gate an earlier run reused on that tree, the same day:

```sh
gh variable set CI_PR_PROOF_REUSE --body off --repo <owner>/<repo>
```

Every `reuse` step's `if` reads it (greengate and templates), and greengate's
summary says `reuse is off`. That person holds releases until the fix, a new
tree, is on main; files a ticket to revisit ADR-0110; and runs
`gh variable delete CI_PR_PROOF_REUSE --repo <owner>/<repo>` once the cause is
fixed. greengate's Monday `schedule` run reuses nothing and is the detector;
the templates have none, so a miss there is seen only when a later change
fails on the same behaviour. A version-form
skip is stopped by removing its `@version-exempt` line. decided-by: agent
(ADR-0080).

greengate's own legs compare no tool version: the toolchain is pinned, the
installed linters float, as on the signature route today. A greensummit
ticket (tool versions in the record) is left over.

Pin: `greenharness/greensummit/reuse@7e00ef11a4cbc01c9c45738d7da7ea7f94f99984 # v2.1.0`;
verify and sign stay at v2.0.0.

## Phases
- [x] Phase 1 — greengate CI: `.github/workflows/ci.yaml`, `scripts/ci-attest-verify-plan.sh`, `scripts/ci-attest-sign-plan.sh`, `crates/greengate/tests/it/ci_attest_scripts.rs`
- [x] Phase 2 — templates and docs: `templates/ci/github/rust.yaml`, `templates/ci/github/go.yaml`, `templates/ci/github/python.yaml`, `templates/ci/github/js.yaml`, `crates/greengate/tests/it/ci_templates.rs`, `docs/ci.md` (summary lines, event table, stop and undo), a fragment under `changes/`

## Verification
Observed before the push:
- `cargo test -p greengate --test it ci_` → pass, with the new cases: a reused
  gate skips its job and leg and names the run; a signature wins; only a push
  reuses; the off switch in any case; a reused gate is signed once, only on
  its platform, also with no results directory; each read's job holds the
  matching record; `verify` read permissions and job timeout; `sign` honours
  the label; each template records and reuses in `maintenance`, skips and
  names every check, and its gate step tells two tool versions, a renamed
  workflow and an unreadable version apart.
- `actionlint .github/workflows/ci.yaml` → clean; on the GitHub templates →
  the same 16 shellcheck notes `HEAD` had before this branch, no new one.
- `make test` → no failure in the part that ran; the session's background
  limit stopped it mid-suite. The pull request's CI runs it whole.

The annotations on the pull request and the reused leg on main are observed
after the push; they are recorded in the ticket
`decisions:follow-ups/f341-greengate-ci-and-templates-reuse`.

## Decision log
- Adding a label while opening a pull request starts a second CI run that
  cancels the first; its cancelled checks stay on that head. On run
  50972066817 (head dc9b2d3b) every leg passed and recorded, and nothing was
  signed. decided-by: agent (ADR-0080): this note is the new head.

## Implementation review
- implementation-review (opus): approve-with-changes, delta and confirming delta too; findings fixed. 149k 174 s, 71k 59 s, 29k 22 s.
- implementation-review, deliberate: a matrix record's platform expression is not asserted (low test gap, after the last delta).
- platform (sonnet): approve-with-changes, then approve; rollback runbook and `unlabeled` note fixed. 81k 197 s.
- unix (sonnet): approve-with-changes, then approve; sign-plan messages kept on stdout, deliberate. 73k 114 s.
- lang:rust (sonnet): approve-with-changes, then approve; all three fixed. 69k 79 s.

<!-- panel: repos=greengate reviewers=backend,lang:rust,platform,unix,tui,codex body-sha=34f0ac059a62 -->
