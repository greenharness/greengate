---
status: done
branch: prog/follow-ups/f538-greengate-dispatch-audit-bypasses-reuse
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f538-greengate-dispatch-audit-bypasses-reuse
plan-id: p-01MB7T1BAA9YSVAMMREM0K5DQP
---
# A dispatch audit runs every leg of a main commit

## Review panel
👉 **Decide:** none — approve if a dispatch that covers and signs nothing is the replay the ticket asks for.
**Changed by review:** scripts come from the audited commit; sha checked before and after checkout; Phase 2 audits a non-tip commit and a refused one.
📍 greengate · 2 phases · 861 words · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet-5-6), codex.
**Verdicts:** 5 approve-with-changes; 1 carried; words 659 → 861 (×1.31); growth past ×1.25 is mostly corrected statements (exempt), rest kept, decided-by: agent (ADR-0080). codex (gpt): approve-with-changes, 1 carried; 7 round-2 lows carried.

## Picture

```
gh workflow run ci.yaml --ref main -f sha=<main commit>
        |
     verify --- sha is 40 hex and on origin/main? no -> fail, legs skipped
        |       signature steps, reuse steps: skipped (push / PR only)
        |       plan: workflow_dispatch -> nothing covered, nothing reused
        v
  deps rust msrv windows hooks (ubuntu, macos) load (ubuntu, macos)
  (every checkout: ref = inputs.sha)
        |
      sign: skipped (push or same-repo PR only) -> no signature
```

A dispatch runs every leg on the chosen commit and signs nothing.

## Goal

Today a push run on `main` skips a gate that a signature (ADR-0024) or a
reused pull-request leg (decisions ADR-0110) covers, so a reused verdict can
never be replayed. Add a `workflow_dispatch` trigger to greengate's
`.github/workflows/ci.yaml` with one required input, `sha`, a commit on
`main`. The run checks that commit out in every job, runs every gate with no
signature and no reuse, and signs nothing. `docs/ci.md` says when to use it.

## Non-goals

- The GitHub and Forgejo CI templates (`templates/ci/`): they reuse through
  the suite job, and an audit there is a change to every consumer. Left to a
  follow-up ticket.
- Changing what a push, a pull request or the weekly `schedule` run does.
- Skipping the legs' `reuse` `mode: record` notices on a dispatch: a notice
  is a true statement about the tree checked out, and `reuse` only reads the
  merged pull request's run, never a dispatch run.

## Code review
- greengate: backend, lang:rust, platform, unix (tui left out: no command output changes)

## Behaviour

- `on:` gains `workflow_dispatch` with input `sha` (required, string).
- `run-name: ${{ inputs.sha && format('audit {0}', inputs.sha) || '' }}`, so
  the run list names the audited commit (empty keeps GitHub's default title).
  The run's checks still attach to main's tip; `docs/ci.md` says so.
- Every `actions/checkout` step gets `ref: ${{ inputs.sha }}`. On any other
  event `inputs.sha` is empty and checkout keeps its default.
- `verify` gains two dispatch-only steps, reading the input through `env:`.
  Before checkout: `sha` must be 40 lower-case hex, else
  `::error::sha '<value>' is not a full commit SHA; rerun: gh workflow run ci.yaml --ref main -f sha="$(git rev-parse <commit>)"`.
  After checkout: `git merge-base --is-ancestor "$SHA" origin/main`
  (`fetch-depth: 0` already fetches `origin/main`), else
  `::error::<sha> is not on main; pick one from: git log origin/main`.
  Either exits 1 and every leg that needs `verify` is skipped; `excerpt-fixtures`,
  `adr`, `audit` and `syntax` do not need it and still start.
- `verify`'s signature steps and its eight `reuse` steps keep their `if`s,
  which already exclude the event.
- `scripts/ci-attest-verify-plan.sh`: `workflow_dispatch` covers nothing,
  like `schedule`, and each gate says
  `<gate>: running, an audit run covers nothing (signatures and reuse ignored)`.
  `reused` already answers only for a push.
- `sign`'s `if` already allows only `push` and same-repository pull
  requests, so a dispatch skips it; a comment says so.
- `concurrency.group` gains `-audit-<sha>` on a dispatch, so an audit never
  queues behind, or replaces, the push run of main's tip.
- Only the workflow YAML is main's tip; scripts, Makefile and tests come from
  the chosen commit. A commit older than this change runs its own verify-plan
  script (it covers nothing, since the signature steps are skipped, but says
  `no valid signature`). A commit lacking something the tip YAML calls fails;
  `docs/ci.md` says so.
- `docs/ci.md`, under "Stopping it": when to run an audit (after a red main
  on a reused gate, or to confirm a reused or signed verdict), the command
  (`gh workflow run ci.yaml --ref main -f sha="$(git rev-parse <commit>)"`),
  how to find the run (`gh run list --workflow ci.yaml --event workflow_dispatch`),
  and what it does not do (sign, record a signature, count for a release).

## Phases

- [x] Phase 1 — `.github/workflows/ci.yaml`,
  `scripts/ci-attest-verify-plan.sh`, `docs/ci.md`, and tests in `crates/greengate/tests/it/ci_attest_scripts.rs`:
  `the_audit_guard_refuses_a_commit_not_on_main` (the two guard steps'
  `run:` blocks, read from `ci.yaml`, run in a temp repo: a main commit passes; a side-branch
  commit, a branch name and a short sha fail),
  `a_dispatch_audit_covers_and_reuses_nothing` (every gate signed and
  reused as input, still every `*_covered=false`, the matrices hold both
  legs, the line above is said) and
  `every_checkout_checks_out_the_audited_commit` (each `actions/checkout`
  step in `ci.yaml` carries `ref: ${{ inputs.sha }}`, and `sign`'s `if`
  still limits `github.event_name` to `push` and `pull_request`).
- [x] Phase 2 — `.github/workflows/ci.yaml` run after merge: `gh workflow run ci.yaml --ref main -f
  sha=<a main commit older than the tip>`; each leg's checkout log shows that
  commit as `HEAD`; the run's `attestations` summary says `running` for
  all eight gates, every leg ran, `sign` is skipped. The run id goes in the
  ticket's Resolution.

## Verification

- `cargo test -p greengate --test it ci_attest_scripts` exits 0, the two new
  tests among the passed.
- `actionlint .github/workflows/ci.yaml` exits 0 when installed.
- Phase 2's run: `gh run view <id> --json jobs` lists `deps`, `rust`, `msrv`,
  `windows`, `hooks (ubuntu-latest)`, `hooks (macos-15-intel)`,
  `load (ubuntu-latest)`, `load (macos-15-intel)` with conclusion
  `success` (or a real failure, reported) and `sign attestations` skipped.
- A second dispatch with a 40-hex commit that exists but is not on `main`:
  `attestations` fails with the `::error::` reason and `deps`, `rust`, `msrv`,
  `windows`, `hooks` and `load` are skipped.

## Result

- Phase 1 by relais run `run-663fb27ce6980-fcba` (accepted, 1 attempt, default profile: fmt, clippy, the suite, `test_bump_tap.py`, `check-no-deps.sh`).
- `cargo test -p greengate --test it ci_attest_scripts`: exit 0, the three new tests among the passed; the guard test asserts each `::error::` line, the literal `$(git rev-parse <commit>)` included (carried round-2 lows).
- `a_dispatch_audit_covers_and_reuses_nothing` asserts `windows_test_run=true` (codex, carried).
- `actionlint .github/workflows/ci.yaml`: exit 0.
- After the review fixes (6bb5fa58a): `cargo test -p greengate --test it ci_` exit 0, `cargo clippy -p greengate --tests` exit 0, `actionlint` exit 0.
- After the guard job (the final tree): `cargo test -p greengate --test it ci_attest_scripts` exit 0, `cargo clippy -p greengate --tests` exit 0, `actionlint` exit 0. The skip propagation below is GitHub behaviour no local test can run; the pull request body records the job-by-job check of its own CI run.

- Merged as greengate#915 (`495c192c4`), PR CI on head `3fe03d7`: `audit input` and every leg SUCCESS, none skipped through `needs`.
- Phase 2, audit run [53106969061](https://github.com/greenharness/greengate/actions/runs/53106969061), `audit 847f78187490e16b1e772b023c3c7c80e2503ee1` (main's commit before the merge, older than the tip `495c192c4`): conclusion success. All 14 checkouts logged `HEAD is now at 847f781`. The commit's own plan script (older than this change) said `running, no valid signature` for all eight gates. `deps`, `rust`, `msrv`, `windows`, `hooks (ubuntu-latest)`, `hooks (macos-15-intel)`, `load (ubuntu-latest)`, `load (macos-15-intel)` ran and passed, and `sign attestations` was skipped. The Windows `cargo test -- --show-output` step ran: 17 `test result: ok` lines (541, 163, 1090 passed …). Its two `FAILED` lines are the failing fixture crate `--bin t` that a test drives.
- Refused audit run [53106985571](https://github.com/greenharness/greengate/actions/runs/53106985571), `sha=b932bd1d79dedf4d595ceeb9e4147a070318e906` (branch `docs/file-admission-ticket`, not on main): `audit input` failed at `an audit's commit is on main` with `::error::b932bd1… is not on main; pick one from: git log origin/main`. The 12 other jobs were skipped, `sign attestations` included.

## Implementation review

- implementation-review: approve-with-changes, 3 low. Phase 2 must show the Windows `cargo test` step ran: Phase 2's check will include it (the `windows` job's `cargo test` step ran, not skipped). "two new tests" in Verification: three ran (see Result). Docs now say `excerpt-fixtures` and `audit` judge against today.
- backend: approve-with-changes, 2 low. The `excerpt-fixtures` note, fixed as above. An audit dispatched from another ref would attach to that ref's head: the first guard now refuses a `GITHUB_REF` other than `refs/heads/main`, and the guard test covers it.
- lang:rust: approve-with-changes, 1 low. `bash()` was a second copy: moved to `tests/common/mod.rs`, with its exit assert, used by both files.
- platform: approve, 1 low. A top-level `permissions: contents: read` is hardening outside this ticket: left as a follow-up.
- unix: approve-with-changes, 1 low. `git rev-parse` of an annotated tag gives the tag object: the command is now `git rev-parse --verify <commit>^{commit}`, in the docs, the error line and the test.
- Round with the rule briefs (tree 791df75b17b1): lang:rust, platform, unix approve. backend approve-with-changes: [medium] `excerpt-fixtures`, `adr`, `audit` and `syntax` still check out a refused sha, and `audit` can save a cache in main's scope. Fixed: the two guard steps moved from `verify` into their own job, `audit-guard` (`audit input`); those four jobs and `verify` now `needs: audit-guard`. This departs from the Behaviour section, which put the guards in `verify` and let the four jobs start; the round-1 reason for rejecting unix#2 (it would serialise every run) does not hold for a job that is skipped at once. A refused dispatch now fails `audit input`, not `attestations`. [low] the concurrency suffix is untested: now asserted, and keyed on `github.event_name` so an empty `sha` cannot join the tip's group (unix, by hand). unix (by hand): `"<commit>^{commit}"` is quoted for zsh's `EXTENDED_GLOB`.
- Next round (tree 504cad87890c): all five found the same blocker. A job-level `if` that skips `audit-guard` outside a dispatch carries the skip down the `needs` chain, so `deps`, `rust`, `msrv`, `windows`, `test` and `load` would be skipped on every push and pull request, and the run would pass with no tests. Fixed as platform and backend proposed: `audit-guard` runs on every event and gates only its steps (its checkout included) on `workflow_dispatch`, and the five jobs take a plain `needs: audit-guard`. The guard test asserts the job has no job-level `if`, that every other job waits for the guard or for `verify`, and that none reads `needs.audit-guard.result`. It also fixes the banner comment and the stale `expect` text. A refused dispatch fails `audit input`, and every other job is skipped. The Verification bullet on the second dispatch, and the Behaviour bullets that put the guards in `verify` and let the four jobs start, are superseded (the body stays as the panel reviewed it): a refused dispatch fails `audit input`, and every other job, `attestations` included, is skipped.

## Full reviews (reference)

- backend: approve-with-changes, then approve-with-changes (low). Scripts come from the audited commit; a bad sha still starts four jobs and fails at checkout; Phase 2 must prove a non-tip checkout and a refusal; the run attaches to main's tip. Round 2: say three tests. 50k, 44 s + 57k, 13 s.
- lang:rust: approve-with-changes, then approve-with-changes (low). Same provenance and guard placement; a test must run the guard; assert sign's events positively. Round 2: assert the literal `$(git rev-parse <commit>)` text; three tests. 46k, 45 s + 54k, 13 s.
- platform: approve-with-changes, then approve-with-changes (low). Same three. Round 2: three tests. 46k, 41 s + 50k, 11 s.
- tui: approve-with-changes, then approve-with-changes (low). Short sha fails at checkout, run-name, documented commands. Round 2: literal error text; three tests. 31k, 33 s + 36k, 11 s.
- unix: approve-with-changes, then approve-with-changes (low). Same, plus gate the four non-verify jobs (rejected: read-only checks, would serialise every run). Round 2: three tests. 38k, 59 s + 45k, 8 s.
- codex: approve-with-changes. [medium] assert `windows_test_run=true` and that the Windows `cargo test` step ran in Phase 2; carried into implementation.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,platform,tui,unix body-sha=5f6c6122f5c5 -->
