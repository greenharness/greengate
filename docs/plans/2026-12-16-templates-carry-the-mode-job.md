---
status: done
branch: prog/rnd-ci-rollout/t02-templates-carry-mode-job
repos: [greengate]
adrs: [ADR-0094, ADR-0111]
ticket: decisions:rnd-ci-rollout/t02-templates-carry-mode-job
plan-id: p-01M9ZQGQH703VWV25F59T8KB7N
---
# The Rust, Go and Python templates carry the mode job

## Review panel

👉 **Decide:** none — approve if one shared sh/awk labeller fed by per-language extractors may replace the JS node labeller in the templates.
📍 greengate · 2 phases · 1 release · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix, architect, po (sonnet), codex.
**Changed by review:** JS `sign`/`evidence` keep their conditions and test jobs keep `contents: read` (Codex); `mkdir -p .ci` and `tee`; labeller under `LC_ALL=C`, atomic writes.
**Verdicts:** round 1 five approve-with-changes; round 2 seven approve-with-changes; Codex approve-with-changes; final backend approve-with-changes; 25 carried; words 1414 → 1790 (×1.27); remove 0 of 1, merge 0.
📄 Full reviews: [2026-12-16-templates-carry-the-mode-job.reviews.md](2026-12-16-templates-carry-the-mode-job.reviews.md)

## Picture

```
pull request, rnd         push to main, rnd
  mode: push-gate           mode: full=true
  nothing else runs         <lang> job: lint, test step
                              -> .ci/<raw output>
                            label step:
                              failing tests <lang>
                                -> .ci/failing.txt
                              main-tests labels
                                -> status.json, baseline
                            POST greensummit/main-tests
```

An rnd pull request runs only `mode`; main runs the language's suite, whose
raw output one extractor per language turns into failing ids that one
shared labeller judges.

## Goal

A new Rust, Go or Python repository that copies greengate's CI template
starts with the project-mode wiring the JS templates already have (decisions
ADR-0094, programme rnd-ci-rollout G3): in `rnd` a pull request runs only the
`mode` job, which posts `greensummit/push-gate`, and each push to main runs
the full set, labels each failing test new or still failing, and posts
`greensummit/main-tests`. The migration tickets t03 to t06 then copy a
tested job into each repository's own CI.

## Non-goals

- No `sign` or `evidence` job for Rust, Go or Python (t01 follow-up 5). A
  `v*` tag in those templates keeps running the whole suite: their test job
  does not carry the JS job's tag exclusion, since nothing else would test
  the tagged tree.
- No matrix `main-tests` job: the templates are single-leg; the matrix
  shape belongs to the Rust migration (t03).
- No change to the `project mode` and `pull-request mode` snippets, so the
  copies in grh, ticket-vision and the `merge-when-green` skill stay valid.
- No repository's CI changes here; no mode changes (N1).
- nextest is not adopted: `cargo test` keeps the suite the repositories run.

## Code review

- greengate: backend, lang:rust, unix, platform (tui left out: the only output change is the name list in `ci-snippets --help`; architect left out: no new module, crate or dependency)

## Behaviour

### Every template (github and forgejo; rust, go, python, js)

- A `mode` job, copied from `js.yaml`: the two mode snippets verbatim, the
  head checkout, the `push-gate` greensummit verify (`platform: any`) and
  the POST of `greensummit/push-gate`, outputs `mode` and `full`, a
  `DEFERRED_TO_MAIN` sentence naming that template's deferred jobs.
- Every language test job and audit job depends on `mode` and has
  `if: needs.mode.outputs.full == 'true'`; the JS test job keeps its extra
  tag clause. Preserve the JS `sign` and `evidence` jobs' existing dependencies
  and conditions verbatim: `sign` requires successful `js` on rnd main;
  `evidence` runs only on rnd tags. An rnd pull request runs only `mode`;
  maintenance pull requests, main pushes and tags retain their applicable
  test, audit, signing and evidence jobs.
- The test job gets `concurrency: <job>-${{ github.ref }}` with
  `cancel-in-progress: false` and an explicit permissions mapping containing
  both `contents: read` and `statuses: write`. Template tests assert both
  permissions for every test job.
- The usual test step skips on rnd main (`!(rnd && main)` joined to its
  attestation skip); on rnd main a `test` step runs the suite once with a
  machine-readable output, `!cancelled()`, so a failing lint step still
  leaves the red tests named:
  - Rust: `mkdir -p .ci && CARGO_TERM_COLOR=never cargo test --workspace --all-features --no-fail-fast 2>&1 | tee .ci/test.log`, under `shell: bash` with `set -o pipefail`;
  - Go: `mkdir -p .ci && go test -json ./... | tee .ci/go-test.json`, under `shell: bash` with `set -o pipefail`, so the log shows the run;
  - Python: `mkdir -p .ci && pytest --color=no --junitxml=.ci/junit.xml`, no pipe;
  - JS: unchanged (`vitest` JSON report at `.ci/test-report.json`).
- Then, `always()` and rnd main: the baseline cache restore (key
  `rnd-main-failures-${{ github.sha }}`, restore-keys `rnd-main-failures-`,
  path `.ci/baseline`, the JS action pins), one `label` step that runs the
  language's extractor block then the shared labeller block, the cache save
  when the label step says `save=true`, and the `greensummit/main-tests`
  POST step copied from JS (its safeguards unchanged).

### Snippets (marked blocks, embedded in the binary)

- New `main-tests labels`: the language-neutral labeller in POSIX `sh` and
  `awk` (no node, no jq, nothing gawk-only), under `LC_ALL=C` so every length
  and cut counts bytes, in BSD awk and mawk alike (the JS script counted
  UTF-16 units: a deliberate change, tested with a multibyte id across byte
  140). Each output goes to a temp file renamed into place; `save=true` is
  written only after the last rename; exit 0 once the outputs are written,
  diagnostics on stderr. Input: `.ci/failing.txt`, one id
  per line; absent means no report. `TEST_OUTCOME`, `GITHUB_SHA`,
  `GITHUB_OUTPUT`, and `GITHUB_STEP_SUMMARY` when set. Baseline file
  `.ci/baseline/failing.tsv`: `sha<TAB><sha>`, `red_since<TAB><sha>|-`, then
  `<id><TAB><since-sha>` lines. Behaviour is the JS script's, id for id:
  - no `failing.txt`: failure, `no report (test step <outcome>); see the run summary`, no save;
  - empty and outcome success: success `main green`, saves an empty baseline;
  - empty otherwise: failure `no failing test id (test step <outcome>); see the run summary`, no save;
  - ids: each `still failing since <7>` when in the baseline (its since
    kept) or `new since <base 7>` / `new (no baseline)`; description
    `red main since <red_since or this sha, 7>:` then the new ids (else the
    still-failing ones) while they fit in 140 bytes, then ` +N more`;
    saves the baseline.
  - ids are cleaned (control characters to a space, trimmed, empty lines
    and duplicates dropped); the description is JSON-escaped (`\` and `"`)
    in `.ci/status.json`; a cut never ends inside a UTF-8 sequence (a
    trailing run of bytes ≥ 0x80 is dropped after the cut).
  - an old `failures.json` baseline is not read: the first run after the
    switch says `new (no baseline)` once, then the new file takes over; the
    save removes `failures.json`.
- New extractors, one per language, each removing `.ci/failing.txt` first, then writing it via a temp file and `mv` from its
  input (a parser failure exits non-zero and leaves no file), or leaving it removed when the input is absent:
  - `failing tests rust` (awk over `.ci/test.log`, CR stripped): an id is
    `<target>::<test>` for each line-anchored `^test <test> ... FAILED` line, where
    `<target>` comes from the nearest `Running … (<path>)` line (the binary's
    file name without its `-<hash>` and `.exe`) or `Doc-tests <crate>` line
    (`<crate> (doc)`);
  - `failing tests go` (awk over `.ci/go-test.json`; a package build failure
    is a JSON event from Go 1.24, the minimum `docs/ci.md` names; `\"` in a
    name is unescaped, and tested): `"Action":"fail"`
    events with a `Test` give `<Package>.<Test>`, dropping a test whose
    subtest (`<Test>/…`) also failed; a package `fail` with no failing test
    of its own (a build failure) gives `<Package>`;
  - `failing tests python` (`python3` over `.ci/junit.xml`; without `python3` it prints `python3 not found: needed to read .ci/junit.xml` and exits 1): each
    `testcase` with a `failure` or `error` child gives `<classname>::<name>`,
    or `<name>` when `classname` is empty (a collection error);
  - `failing tests js` (node over `.ci/test-report.json`): the JS template's
    current rule (`<file> > <fullName>`, or the file when it failed with no
    failed assertion).
- `red-main labels` (the node script) is retired from the templates but
  stays embedded, so an existing copy (ticket-vision's) still matches and
  is never rewritten into a labeller that reads a file nothing writes. Its
  consumers move to the new pair in their migration ticket (t05).
- `ci-snippets` therefore knows 11 names (`SNIPPETS` becomes `[Snippet; 11]`, kept alphabetical); `--help` and the unknown-name warning print them one per line, indented, so none wraps at 80 columns (a test checks no help line exceeds 80); `docs/ci.md` lists them.

### Docs

`docs/ci.md`: that `greensummit/push-gate` is the context a branch rule
requires in `rnd` (the skipped jobs are not), the marked-block list, "Project mode rnd" names every
template (the "Only the JS templates carry the mode" sentence goes), the
extractor inputs per language, the baseline file, that a Rust, Go or
Python tag still runs the suite, and that a superseded pending main run posts no `main-tests` status and an evicted cache gives one `new (no baseline)`. A `changes/` fragment.

## Phases

- [x] Phase 1 — templates, snippets, tests, docs (one PR): `templates/ci/github/rust.yaml`, `templates/ci/forgejo/rust.yaml`, `templates/ci/github/go.yaml`, `templates/ci/forgejo/go.yaml`, `templates/ci/github/python.yaml`, `templates/ci/forgejo/python.yaml`, `templates/ci/github/js.yaml`, `templates/ci/forgejo/js.yaml`, `crates/greengate-runtime/templates/ci-snippets/main-tests-labels.txt`, `crates/greengate-runtime/templates/ci-snippets/failing-tests-rust.txt`, `crates/greengate-runtime/templates/ci-snippets/failing-tests-go.txt`, `crates/greengate-runtime/templates/ci-snippets/failing-tests-python.txt`, `crates/greengate-runtime/templates/ci-snippets/failing-tests-js.txt`, `crates/greengate-runtime/src/ci_snippets.rs`, `crates/greengate/tests/it/ci_templates.rs`, `docs/ci.md`, `changes/templates-carry-mode-job.md`
- [x] Phase 2 — release: the greengate release PR (`Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `greenharness.toml`) and its tag through `tag-release`, named in the ticket's Resolution in decisions.

## Verification

`crates/greengate/tests/it/ci_templates.rs`, run with `cargo test -p greengate --test it ci_templates` (bash, awk, node and python3 present locally; CI requires them):

- every template marks exactly its expected names; each marked block equals
  its embedded snippet; each name's copies are identical across templates;
- every language test and audit job depends on `mode` and has the `full`
  guard; the Rust, Go and Python test jobs carry no tag exclusion;
  preserve and assert the JS `sign` and `evidence` dependencies and conditions,
  including that failed JS tests prevent signing; check job eligibility for
  PR, main and tag events in both modes;
- the mode step of each template, run on an rnd PR, gives `full=false`, and
  on a maintenance base `full=true` (the `pr_mode` fixture over each
  template's blocks);
- the labeller: red with no baseline → still failing → green; no report;
  no failing id; 40 ids within 140 bytes; an id holding `"` gives valid
  JSON; an old `failures.json` reads as no baseline;
- each extractor on a real-shaped fixture: a cargo log (unit, integration,
  doc-test failures, a compile error with no FAILED line), `go test -json`
  (a parent and its failing subtest, a package build failure), a pytest
  junit (failure, error, collection error), the vitest report;
- the pin check covers the new `uses:` lines;
- `red-main labels` stays a known embedded name that no template marks, and a copy built from its embedded body (ticket-vision's) is read by `inspect` as current.

Piloted: run the Rust extractor and labeller over a real
`cargo test --no-fail-fast` log of a scratch crate with one failing test,
and the Go one over a real `go test -json` run, when go is installed.

### Observed (Phase 1)

- Final tree 65bb608b8: `cargo test -p greengate --test it ci_` → all pass → 84 passed, 0 failed; `cargo test -p greengate-runtime ci_snippets` → pass → 9 passed; `greengate run pre-commit-clippy` → clean.

- `cargo test -p greengate --test it ci_` → all pass → 84 passed, 0 failed (applied candidate, 2026-12-16).
- `cargo test -p greengate-runtime ci_snippets` → pass → pass.
- Rust pilot: scratch crate with a failing unit test and a failing integration test, the template's exact `cargo test … | tee .ci/test.log` command, then `failing tests rust` and `main-tests labels` twice → ids `pilot::tests::breaks`, `it::integ_fails`, `new (no baseline)` then `still failing since aaaaaaa`, `save=true`, `failing.tsv` written → as expected.
- Go pilot (relais worker, Go 1.27.5): a failing subtest and a package build failure → `ex.com/p.TestA/s`, `ex.com/p/bad` → as expected.
- Full suite under relais verification: 1003 passed, 5 failed, the same five `ship::` netrc/forgejo tests that fail on the base tree on this host (985 passed, 5 failed) → no regression.

- After merging main (2026-12-25): `cargo test --locked -p greengate --test it ci_` → all pass → 105 passed, 0 failed; `cargo test --locked -p greengate-runtime ci_snippets` → pass → 9 passed; `actionlint` on the four GitHub templates → clean → exit 0.
- Pilot after the merge: the `test` and `label` steps read out of the merged Rust and Go templates, both forges, run on scratch projects with one red test, twice → non-zero test step, `new (no baseline)` then `still failing since aaaaaaa`, `save=true` → as expected (`pilot::breaks`, `ex.com/p.TestA/s`).
- Final tree 8294cb6aa (2026-12-25): `cargo test --locked -p greengate --test it ci_` → all pass → 106 passed, 0 failed, `a_cancelled_run_names_its_red_tests_and_keeps_the_baseline` among them (`save=false`, baseline unchanged); `ci_snippets` → 9 passed; `actionlint` → clean.

## Decision log

- 2026-12-16 — Rollback trigger: a main whose tests pass posting `main-tests` as failure with `no report` or `no failing test id` in any of the first 3 main runs of the first migration (t03 to t06); that ticket reports it. Rollback is a revert of the Phase 1 PR. The baseline cache written meanwhile (`failing.tsv`, with `failures.json` removed) is unread by the old JS labeller, so the first main run afterwards says `new (no baseline)` once; no data is lost.

- 2026-12-16 — The shared labeller takes a new name, `main-tests labels`,
  instead of replacing the `red-main labels` body as t01 put it, because
  ticket-vision carries that block and `ci-snippets` (or
  `pre-commit-ci-snippets` with `greengate.fix true`) would rewrite it into
  a labeller fed by a `failing.txt` nothing there writes: every main run
  would post a failure.
- 2026-12-16 — The extractors are marked snippets too, so the migrations'
  copies stay in step through `ci-snippets`.
- 2026-12-16 — The Python extractor uses `python3` (present wherever pytest
  runs) instead of parsing XML in awk.

- 2026-12-16 — Implementation went through relais run-662c2236cbe31-11606; it was cancelled at its wall time after hours in the host's verify queue, its only red check being the five base-red `ship::` tests. Its candidate (unchanged by the repair attempt) is salvaged as this commit and verified by hand above.

- 2026-12-25 — Merged main, where f295, f346 and ADR-0110 had meanwhile given the Rust, Go and Python templates `sign`, `evidence` and the pull-request-run reuse. The non-goal "no `sign` or `evidence` job" and "a `v*` tag runs the suite" are therefore overtaken: the test job carries the JS job's tag exclusion, `sign` and `evidence` stay as main has them, and the reuse steps read the mode from the `mode` job instead of a second reader in the test job, as `js.yaml` does. `ci-snippets` knows 13 names (main's `main note` and `main verified` added). The Verification bullet "the Rust, Go and Python test jobs carry no tag exclusion" is overtaken with them; the tests assert the exclusion. The decisions pack is refreshed in its own commit, as every branch does when it is behind. The new `uses:` lines take main's pins (checkout v7.0.1, cache v6.1.0) and the Forgejo `mode` job main's `node:26`.
- 2026-12-25 — A cancelled test step names the red tests it reached but never saves its partial list, so Behaviour's "saves the baseline" holds for a run that finished. Found in review; what a real forge reports as the outcome of a cancelled step is not observed yet.

- 2026-12-25 — Phase 2 ships as v6.26.0: a minor, since the templates and `ci-snippets` gain blocks and `ship` and `land --wait` gain behaviour. This release pull request closes the plan; the tag and its artifacts are recorded in the ticket's Resolution in decisions.

## Implementation review

- implementation-review (opus): after the merge with main, approve-with-changes, then Delta approve-with-changes; docs, pack and plan findings fixed; `branch:` deliberate: it names the pull request's head (164k+58k, 87+55 s).
- backend (sonnet): approve-with-changes, Delta approve; superseded run and cancelled baseline fixed, aborting binary documented (85k+25k).
- lang:rust (sonnet): approve-with-changes, Delta approve; job-key reader widened (85k+13k).
- unix (sonnet): approve-with-changes, Delta approve; cancelled baseline fixed (57k+19k).
- platform (sonnet): approve-with-changes, Delta approve; one template per repository documented (73k+19k). Earlier rounds: this file at e18fe0a00.
- Phase 2, release commit ab345dbfa: implementation-review (opus) and backend, lang:rust, unix, platform (sonnet) approve, round 1 (87k+48k+39k+48k+47k). Kept: the notes cite ADR-0114, deliberate: the source comments do too, and ADR-0119 only narrows it.

<!-- panel: repos=greengate adds=contract reviewers=backend,lang:rust,platform,tui,unix,architect,po,codex body-sha=c8423c59dcad -->
