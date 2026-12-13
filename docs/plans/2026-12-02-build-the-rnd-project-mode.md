---
status: active
branch: feat/set-mode-rnd
repos: [greengate, skills]
adrs: [ADR-0094, ADR-0009, ADR-0017, ADR-0029, ADR-0053, ADR-0087]
ticket: decisions:project-modes/t09-build-pilots
plan-id: p-01M8W4C0KQM1EK6R47VRQHR9DR
---
# Build the R&D project mode

## Review panel

👉 **Decide:** none — approve if a pull request may be `rnd` only when its base and head both are.
📍 amont, skills · 4 phases · 1 release · next: Phase 1. Panel: architect, backend, rust, platform, po, tui, unix (sonnet).
**Changed by review:** base-and-head mode rule; red-main status never green without a report; snippet tested over parser fixtures.
**Verdicts:** round 2: 3 approve, 4 approve-with-changes; 11 carried; words 1292 → 1822 (×1.41, high findings); remove 0, merge 0.
📄 Full reviews: [2026-12-02-build-the-rnd-project-mode.reviews.md](2026-12-02-build-the-rnd-project-mode.reviews.md)

## Picture

```
 greengate.conf: set mode rnd   (trusted; absent = maintenance)
        |
        v
 laptop: commit + push gates --- test gates dropped (skip source "mode")
        |   clippy, lint, format, typecheck, secrets, audits still run
        v
 signed note on the head tree  (refs/notes/greensummit)
        |
        v
 PR CI (one job): verify note --> status greensummit/push-gate
        |                               |
        |                     merge-when-green: green = this status
        v
 merge to main --> full CI, every step --> failing ids labelled
                     new / still failing --> status greensummit/main-tests
                                                  |
                     next merger: red? --> inbox "red main since <sha>"
```

In `rnd` the laptop drops only the test gates, a pull request's CI only
verifies the signed note and posts one status, and main carries the full
proof, whose failures the next merging agent files without blocking.

## Goal

ADR-0094 gives each repository a mode, `rnd` or `maintenance`, declared as
`set mode` in its trusted `greengate.conf`. This plan builds the R&D half:
greengate parses the key and, in `rnd`, drops the test gates at commit and
push; the JS CI templates run only a verify-only job on an `rnd` pull request
and the full, labelled set on main; `merge-when-green` takes the
`greensummit/push-gate` status as green in `rnd` and files a red main. The
ticket-vision switch is its own plan, after this release.

## Non-goals

- The Maintenance half (`test-selected`, the selectors, the ask-back,
  `--full`): t12. This plan adds the `mode` key and a `ProjectMode` reader
  that t12 extends; the test-gate list lives once in `ProjectMode` (not a second copy beside the HEAVY list in `host_slots.rs`), and the skip source "mode" is only how `rnd` uses it, so t12's `test-selected` can replace the drop without touching `configured_skips` callers; in `maintenance` nothing changes here.
- The Rust, Go and Python CI templates: their main-run failure ids need a
  per-tool extraction (nextest, `go test -json`, pytest junit). They follow
  with the first repository of that stack that switches (t11).
- greensummit: no change. The verify-only job uses the existing
  `greensummit@v2` action (its `gates` output) and posts the status itself,
  so no greensummit release sits in the switch's path.
- The board, the status line and the PR body naming the mode (ADR-0094
  leaves them to a later plan).
- Any `git config greengate.mode` override: a mode is the repository's,
  changed only by a plan (`ci.mode-is-declared-and-planned`).

## Code review

- amont: backend, lang:rust, platform, unix, architect (tui left out: one added list line, no new interaction)
- skills: none — one skill's prose; implementation-review reads it

## Behaviour

**The key.** `set mode rnd` or `set mode maintenance` in `greengate.conf`
(`amont.conf` only where `greengate.conf` is absent). Strict, like
`onBusy`: any other value, or a second `set mode`, is a broken line
`set mode: the value is `rnd` or `maintenance`, not "…"` / `set mode: it is
set twice`, reported where the other broken lines are. The value is stored
lowercase.

**Where it applies.** Only from a trusted manifest: the mode rides the
policy, which `manifest::load` fills only when the file is trusted. An
untrusted, absent or unreadable key reads `maintenance`, so a missing key
never weakens a gate. `git config greengate.mode` is not read. When the file declares a mode but is untrusted, `greengate list` and each stage banner say `mode  maintenance  (greengate.conf declares rnd, not trusted, so not applied)` and print the trust step the existing untrusted-manifest message gives.

**What `rnd` drops.** The test gates, at both stages: the four built-ins
`pre-push-run-tests-js`, `pre-push-cargo-test`, `pre-push-go-test`,
`pre-push-pytest`, and any declared check whose short name is one of theirs
(`run-tests-js`, `cargo-test`, `go-test`, `pytest`), such as amont's own
`pre-commit cargo-test`. clippy, go-vet and pyright stay (ADR-0094). A
dropped gate behaves as a skip does today: it does not run, the hooks and
`greengate land` do not owe it (`run_stamp::default_gates`), and each stage
prints once `⚠ N checks skipped by mode rnd: <ids>`, apart from the
`hook.skip` and `greengate.conf` skip lines.

**What shows it.** `greengate list` prints `mode  rnd  (greengate.conf)`
above the commit-style block and marks each dropped gate
`⊘ skipped via mode rnd`; `greengate list --json` adds a top-level
`"mode": "rnd"|"maintenance"` (additive to `greengate-list-v1`) and the
dropped gates carry `"status": "skipped"`, `"reason": "skipped via mode rnd"`.
The generated AGENTS.md block gains one paragraph only when the manifest
declares a mode, so every repository without the key keeps its block byte
for byte. In `rnd` it says that commit and push run no test gate, that a
pull request's CI only verifies the push gate's attestation and posts
`greensummit/push-gate`, and that main runs the full suite. The paragraph
reads the declared line, trusted or not, so the block does not differ
between a machine that trusts the file and one that does not.

**The JS templates** (`templates/ci/{github,forgejo}/js.yaml`). One job, as
today, with `permissions: {contents: read, statuses: write}` (the status post fails the job on a non-2xx reply). Its first steps check out the pull request's head (not a merge
preview: the push gate signed the head tree) and read the mode with one
anchored snippet, copied verbatim into both templates and the skill:
`greengate.conf` (`amont.conf` only where it is absent) holds exactly one
`set mode` line and, trimmed and case-folded, it is `set mode rnd`; anything
else is `maintenance`. A greengate test runs the snippet over the strict
parser's fixtures. **On a pull request the mode is `rnd` only when the base
commit and the head both read `rnd`**, so a pull request that adds the line
is judged in `maintenance` and the first `rnd` pull request is the one
after the switch. The steps run under bash with `set -euo pipefail`; JSON
for a status is built with `node`. Then:

- `rnd`, pull request: the audit job does not run (audit-js ran at push);
  a second greensummit verify with `platform: any`; the
  job posts the commit status `greensummit/push-gate` on the head sha,
  `success` when the verify covered at least one gate, else `failure` with the description `no push-gate attestation for this tree: run greengate land, then push again`, and
  fails with it. It writes to the run summary the steps it defers to main
  (`ci.a-deferred-job-says-so`). No install, build or test step runs.
- `rnd`, push to main: every step runs, no attestation skip. The test step
  writes vitest's JSON report; an `always()` step turns it into failing test
  ids, restores the previous main run's list from the actions cache
  (`rnd-main-failures-<sha>`, restore key `rnd-main-failures-`), labels each
  failing id `new since <prev sha>` or `still failing since <sha>` in the
  log and the run summary (with no cached baseline, a first run or an
  eviction, every id reads `new (no baseline)`, never `still failing`),
  saves the new list, and posts the status
  `greensummit/main-tests` on the commit (only when the test step succeeded and the report exists does it post `success`; a missing report or an earlier failed step posts `failure` `no report (<step> failed)` and skips the cache save): `success` `main green`, or
  `failure` `red main since <short sha>: <new ids, else the still-failing
  ids>` (cut to 140 characters, `+N more`).
- `maintenance`, or a tag: the job as today.

**`merge-when-green`.** A new step reads the mode with the same snippet,
from the PR's base and head; `rnd` only when both read `rnd`. In `rnd`: green is the
`greensummit/push-gate` status `success` on the head sha; a missing status
waits as a PR with no checks does, printing `waiting for greensummit/push-gate on <short sha>` at each poll and stopping with that same name after a stated timeout; other checks do not decide. Before the
merge it reads main's latest `greensummit/main-tests` status; on `failure`
it appends the status description, which already reads
`red main since <sha>: <new ids>`, to the repository's inbox as one line
(control characters stripped, one `>>` write, skipped when the inbox already
holds a line for that sha), and still merges, printing one line `filed red main in inbox: <description>`. `maintenance` is unchanged.

## Phases

- [x] Phase 1 — `set mode` and the `rnd` drop:
  `crates/greengate-runtime/src/manifest.rs`,
  `crates/greengate-runtime/src/project_mode.rs`,
  `crates/greengate-runtime/src/lib.rs`,
  `crates/greengate-runtime/src/dispatch.rs`,
  `crates/greengate-runtime/src/agents_md.rs`,
  `crates/greengate-runtime/src/run_stamp.rs`,
  `crates/greengate-runtime/src/hooks/run_tests.rs`,
  `crates/greengate-runtime/src/config.rs` (the drop is computed inside
  `configured_skips`, matching declared short names; tests: untrusted → maintenance,
  declared `pre-commit cargo-test` dropped, `default_gates` does not owe a dropped gate,
  AGENTS.md block byte-identical with no key),
  `crates/greengate/tests/it/json_contract.rs`,
  `crates/greengate/tests/it/agents_md.rs`,
  `docs/custom-checks.md`
- [x] Phase 2 — JS CI templates: `templates/ci/github/js.yaml`,
  `templates/ci/forgejo/js.yaml`, `crates/greengate/tests/it/ci_templates.rs`,
  `docs/ci.md`, and the release note
  fragment under `changes/` (`amont changelog new`)
- [x] Phase 3 — `merge-when-green` R&D branch (skills repository):
  `parts/gate/skills/merge-when-green/SKILL.md`
- [ ] Phase 4 — release greengate 6.5.0 (`tag-release`): `Cargo.toml`,
  `CHANGELOG.md`. The templates and the skill only read the key, so they
  merge with Phase 1; what waits for this release is ticket-vision's switch
  commit, which an older greengate refuses (`UnsettableKey`).

## Decision log

- 2026-12-02 — The `rnd` drop is a skip source beside `hook.skip` and
  policy `skip`, because every site that decides what runs and what is owed
  already reads `configured_skips`; one more source keeps them in step.
- 2026-12-02 — No greensummit change, because its `gates` output already
  says whether a signed note verified on the tree; the status post is four
  lines of shell in the template.
- 2026-12-02 — Only the JS templates now, because ticket-vision is the
  pilot and each stack needs its own failure-id extraction.
- 2026-12-02 — Implemented directly, not through relais: one design across
  greengate, two templates and a skill, with the release ordering of t09.
- 2026-12-02 — A pull request is `rnd` only when base and head both are,
  because a pull request that switches its own mode would otherwise merge
  on the reduced green it introduces (`ci.mode-switch-is-a-plan`). Stricter
  than ADR-0094's "the checked-out commit", never weaker.
- 2026-12-02 — Rollback: remove `set mode` in a plan; greengate older than
  6.5.0 refuses a repository that keeps the line.
- 2026-12-03 — CI's clippy (`--all-targets -D warnings`) refused
  `print_json`'s eighth argument, which the local clippy gate let through.
  First moved the read into `print_json`; the architect profile held that a
  printer should read nothing, so `list_checks` resolves the declared mode
  once and hands `print_json` a `ListHeader` (stage filter, pushed,
  conventions, declared mode). The full suite failed on four timing tests under a
  load of 20–50 (`busy_defers`, `cluster_gates::interrupted`, `tree_gates`,
  `flows::declared`), none touched by this branch; each passed alone.
- 2026-12-03 — t13 (journal repo field) shipped first as greengate 6.4.0
  (PR 592, release PR 594), so this work releases as 6.5.0.

## Verification

- Phase 1: a scratch repository with `set mode rnd` trusted → `greengate
  list --json` shows `"mode":"rnd"` and `pre-push-run-tests-js` skipped via
  mode; `greengate run pre-push` runs no test gate and says so; with
  `set mode banana` → a broken line; with the key removed → the tests run.
  → scratch repository, the branch's binary: untrusted, `list` printed
  `mode  maintenance  (greengate.conf declares rnd, not trusted, so not applied — …)`;
  trusted, `mode  rnd  (greengate.conf)`, `--json` `"mode":"rnd"`,
  `"mode_declared":"rnd"`, `pre-push-run-tests-js` `skipped via mode rnd`;
  `set mode banana` → `"mode":"maintenance"` and `run pre-commit` printed
  the broken line `set mode: the value is … not "banana"`. The stage
  behaviour (a scratch repository has no upstream for pre-push) is the
  integration tests': the declared failing `cargo-test` passed the hook in
  `rnd` with `1 check skipped by mode rnd`, blocked without the key, and an
  untrusted `rnd` was announced at the stage and not applied
  (`tests/it/project_mode.rs`, 7 tests).
- Phase 1: amont's own AGENTS.md is unchanged by `greengate agents-md`
  (no key). → `greengate agents-md` with the branch's binary left
  `AGENTS.md` and `CLAUDE.md` unchanged (git status clean).
- Phase 1: unit and integration tests named in the phase, each seen to fail
  with the drop reverted. → `cargo test -p greengate --test it --
  project_mode ci_templates agents_md`: 23 passed; with `drops()` reverted,
  3 of the project-mode tests failed. The first land's full suite (2,754 s
  under load): 866 passed, 4 failed: the JSON contract test (the new
  envelope fields were missing from `docs/checks.md`, fixed in fe447ed4) and
  three timing tests (two `busy_defers`, `tree_lint_lines_fit_eighty_columns`)
  that touch no changed code and passed on a rerun (29 passed).
- Phase 2: `actionlint` on both templates; the mode snippet and the
  labelling script run locally over fixtures: three main runs (one failing
  test, the same, fixed) give `new (no baseline)`, `still failing since`,
  `main green`; a broken install gives `failure` `no report`. → actionlint
  clean on the GitHub template (the Forgejo one reports only its `https://`
  action URLs and `runs-on: docker`); `ci_templates.rs` ran the snippet on
  15 fixtures (never `rnd` where the parser is not) and the labelling script
  through `new (no baseline)`, `still failing since`, `main green` and
  `no report (test step skipped)`, and kept a 40-failure description to 140
  characters.
- Phase 2, end to end: on ticket-vision's first `rnd` PR (next plan), the
  job posts `greensummit/push-gate` and runs nothing else; on its merge,
  main runs the full set and posts `greensummit/main-tests`. → recorded there
- Phase 4: the released `greengate` accepts `set mode rnd` in a scratch
  repository. → <observed>
- Phase 3: the skill text read against `ci.mode-decides-green` and
  `ci.red-rnd-main-is-fixed-forward`. → green is the `greensummit/push-gate`
  status alone and a timeout never merges (the "Green" and "Missing"
  bullets); a red main is filed and the PR still merges ("Before the merge,
  read main"). The inbox recipe in a scratch repository: failure A filed,
  "A C" in the same streak filed, A again skipped, an empty description
  filed nothing, and a description holding `$(touch pwned)` and backticks
  was filed verbatim with no file created. The snippet matches the
  template's line for line (indentation aside).

## Implementation review

- implementation-review (amont): round 1 approve-with-changes (96k, 148 s). Fixed: phases ticked, Verification observed, the untrusted mode line in the stage banner (with a hook test), the `run --stamp` assertion (exit 0 or 4 only), `d`/`m` renamed. Deliberate: the push-gate body is built with `printf` from constant strings and the run URL, not `node`; the pack refresh is its own commit (df3e850b); `mode_declared` is documented in `docs/ci.md` as an additive `greengate-list-v1` field.
- Deltas: implementation-review approve-with-changes (one blocking: the untrusted-mode banner line on stdout → stderr, fe6a37bf; the `concurrency` ceiling named in a `holds-until:` comment and `docs/ci.md`), then approve on the pushed tree; architect, backend, lang:rust, unix approve; platform approve-with-changes (the non-test-step rewrite fires only on an explicit `job.status` failure, e8ce03dd), then approve.
- architect: approve-with-changes (44k, 329 s). Fixed: the declared-mode reader moved into `manifest.rs` (no `manifest`↔`project_mode` cycle), the banner reads the repository root, `skips_by_source` says the mode is announced apart, `TEST_GATES` names `HEAVY` as its sibling. Deliberate: the skill's copy of the snippet is checked by hand (another repository; lines identical, indentation differs).
- backend: approve-with-changes (64k, 111 s). Fixed (with the ticket-vision plan panel's platform seat: `greensummit/main-tests` turns `failure` when tests passed but another step failed, via `job.status`): `greensummit/main-tests` is posted on every `rnd` main run, `failure` `no status computed (label step …)` when labelling failed; the `rnd` test step runs on main only, so a tag runs as today; a `concurrency` group per ref.
- lang:rust: approve-with-changes (44k, 31 s). Fixed: the stamp assertion, the CI-only tool requirement in `ci_templates.rs`, `mode_paragraph` returns `&'static str`. Deliberate: `KEY`, `TEST_GATES` stay `pub`: the module is the Maintenance build's (t12) extension point; `machine_skips` read twice per listing.
- platform: approve-with-changes (39k, 40 s). Fixed: `!cancelled()` on the `rnd` test step, the token through curl's config on stdin, a comment on why one verified gate means the push gate ran, the fork-PR and cache-eviction notes in `docs/ci.md`. Deliberate: the vitest line is marked to adapt, not generalised.
- unix: approve-with-changes (44k, 71 s). Fixed: a failed status post's body goes to stderr. Deliberate: the mode and skip lines stay on stdout like the existing `hook.skip` line (a later cleanup of the whole `say` family).
- implementation-review (skills): approve-with-changes (25k, 35 s), the CI description now read from the API instead of pasted into a quoted string (98a0adb); deltas approve-with-changes, skill shippable after: the inbox deduped by the whole description, not the streak's `since` sha, which skipped a new failure in a red streak (191f431, found by Codex on the ticket-vision plan), an empty description files nothing (964552b), and no ADR number in published text (24b61d7, the repository's CI check). Deliberate: the skill prints `waiting for greensummit/push-gate` once and again on a state change, not at each poll as Behaviour says: same information over a 30-minute wait, less noise.

## Outcome

<!-- panel: repos=amont,skills adds=contract reviewers=architect,backend,lang:rust,platform,po,tui,unix body-sha=6ab41b6d8341 -->
