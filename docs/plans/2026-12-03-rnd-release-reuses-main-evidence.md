---
status: active
branch: prog/project-modes/t15-rnd-release-reuse
repos: [greengate, ticket-vision]
adrs: [ADR-0041, ADR-0094]
ticket: decisions:project-modes/t15-rnd-release-reuse
plan-id: p-01M8YBMX6GXR2M8D61VMKNM86M
---
# An rnd release reuses main's evidence

## Review panel

👉 **Decide:** none — approve if main's `greensummit/main-tests` status is trusted as a release's evidence for its tree.
📍 greengate, ticket-vision · 4 phases · 2 releases · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix, architect, po (sonnet).
**Changed by review:** candidates are main's first-parent commits only, `[skip ci]` and absent trees refuse at once; HTTP 401/403/404 refuse at once, per-poll lines, exit codes; template job wiring asserted in tests.
**Verdicts:** 7 approve-with-changes in round 1, 4 approve and 1 approve-with-changes in round 2, backend bound to the final body; 9 carried; words 1107 → 1536 (×1.39, high and blocking fixes); remove 0, merge 0.
📄 Full reviews: [2026-12-03-rnd-release-reuses-main-evidence.reviews.md](2026-12-03-rnd-release-reuses-main-evidence.reviews.md)

## Picture

```
 today (rnd tag)                    after this plan (rnd tag)
 ---------------                    -------------------------
 tag --> full test job --> build    tag --> evidence --success--> build
         (main already ran it)                 |
                                               +--none, 30 min--> refused
                                               +--failure-------> refused
```

A release tag used to re-run the full test job that main had already run
on the same tree; after this plan its evidence job reads main's
`greensummit/main-tests` status for that tree and skips the test job, or
refuses.

## Goal

In project mode `rnd`, a release tag re-runs no test job: it finds main's
`greensummit/main-tests` status of `success` for the exact tree it ships
and goes straight to the steps that produce what ships (build, audit,
publish). Without that evidence it waits a bounded time, then refuses and
names what is missing (`release.prerequisite-evidence`, ADR-0041;
`ci.project-mode`, ADR-0094). The change lands in greengate's two JS CI
templates (released) and in ticket-vision's `release.yaml`, proven by one
ticket-vision release.

## Non-goals

- No signed CI evidence. The evidence is the `greensummit/main-tests`
  commit status that rnd main already posts. It carries the trust
  `greensummit/push-gate` carries under `work.landing`: anyone holding the
  repository's write token could post it. A CI-signed note needs a signing
  key in the runner's secrets, which is a step for the person: a
  follow-up, not this plan.
- No change for `maintenance`: its tag still runs the full job, and
  greengate's own Rust release guard (`scripts/ci-release-gates.sh`) is
  untouched.
- No Rust, Go or Python rnd template (t09's follow-up; t11 needs them).
- No change to the release audit: `audit` still runs, blocking, on a `v*`
  tag.
- No version-bump-before-tag step in ticket-vision: its Chart bump lands
  after the tag as `[skip ci]`.

## Code review

- greengate: backend, lang:rust, platform, unix (tui left out: no greengate command output changes)
- ticket-vision: backend, platform

## Behaviour

**The evidence.** The job checks out the tag commit `T` (tree `t`), then
runs `git fetch --depth=50 origin refs/heads/main`, since a tag checkout
is shallow. The candidates are the commits on main's first-parent line
among those 50 whose tree is `t`: the commits main's CI ran on. A tag on
a pull request's head finds its merge commit (they share one tree); the
head itself never gets a main status, so it is not a candidate. A
candidate whose message carries `[skip ci]` or `[ci skip]` counts as
terminal (`skipped`): main's CI will never run on it. For each, it reads the combined status
(`GET <api>/repos/<repo>/commits/<sha>/status`, `curl --max-time 20`,
the token on stdin, never in argv) and takes the `greensummit/main-tests`
context, as `state` (GitHub) or `status` (Forgejo, where `state` is
null). Only an rnd main run posts it, and it is `success` only when the
tests passed and no other step failed (lint, build, smoke).

The snippet is a bash function `gg_release_evidence <wait-s> <poll-s>`
(the templates pass 1800 and 30; the tests pass small values). Results:

- **Reuse, exit 0.** Some candidate is `success` (any one wins). It prints
  the full sha on stdout; the step prints, to the log and the step
  summary, `release reuses main's evidence for tree <tree7>` and
  `  greensummit/main-tests success on <full sha>; no test job runs`.
- **Refusal, exit 1**, to stderr: `no greensummit/main-tests success for
  tree <tree7> after <n>s` and one `<sha7>=<state>` line per candidate,
  then one hint:
  - no candidate (at once): `this tree is not on main's first-parent line
    within 50 commits: tag a main merge commit`;
  - every candidate terminal (`failure`, `error`, `skipped`; at once):
    `main's CI failed or never runs on this tree: fix main, then tag the
    new merge commit`;
  - the wait ran out: `main's CI has not passed this tree within main's last
    50 commits: re-run this release once it has, or tag a later merge commit`.
- **API refusal, exit 1, at once:** HTTP 401, 403 or 404 prints the code
  and the endpoint path (no token), since waiting cannot fix a token scope.
- **Usage, exit 2:** no `TOKEN`, `GG_API` or `GITHUB_REPOSITORY`.
- **Waiting:** no status, `pending`, a 5xx or a network error. One stderr
  line per poll: `waiting for main's CI on tree <tree7>: <sha7>=<state>
  (<n>s of <wait>s)`. The deadline is read from the clock.

**Version bump.** A bump committed to main before the tag is a
candidate with no status yet: the release waits for main's CI on it, up
to the 30 min (t03). A tag whose tree is not on main's first-parent line
at all has no candidate and refuses at once. ticket-vision's Chart bump commit is `[skip ci]`, so a tag
on it is refused at once: tag a later merge commit instead. Main's
`concurrency` can also replace a queued run, leaving its commit without a
status: the same refusal and hint.

**greengate templates** (`templates/ci/{github,forgejo}/js.yaml`): a new
job `evidence`, needing `mode`, runs only when `mode == rnd` and the ref
is a `refs/tags/` ref, with `timeout-minutes: 35`, `statuses: read`
(a 20-min `js` run plus queue fits in the 30-min wait; slack covers the
last poll). The
`js` job gains `&& !(needs.mode.outputs.mode == 'rnd' && startsWith(github.ref, 'refs/tags/'))`,
so it is skipped on an rnd tag. `full` keeps its meaning and `audit`
still runs on the tag. The snippet sits between
`# >>> greengate release evidence` and `# <<< greengate release evidence`
markers, identical in both templates and in ticket-vision. The header
comment and `docs/ci.md` ("A tag runs the job as in `maintenance`") say
what a tag does now.

**ticket-vision** (`.forgejo/workflows/release.yaml`): the `ci` job, which
called `ci.yaml` through `workflow_call`, is replaced by a standalone
`evidence` job on the `ticket-vision` runner (a KEDA ScaledJob, one pod
per job, so the wait holds no slot main's CI needs). It reads the mode of
the tag commit with the `greengate project mode` snippet and refuses when
it is not `rnd` ("release.yaml reuses main's evidence only in rnd: in
.forgejo/workflows/release.yaml restore the `ci` job, and the
`workflow_call` trigger in ci.yaml"), then runs the evidence snippet. `build` needs `evidence`.
`ci.yaml` drops its `workflow_call` trigger and the comment that named
release runs. The image build, the release and the Chart bump are
unchanged.

## Phases

- [x] Phase 1 — greengate templates and tests: `templates/ci/github/js.yaml`, `templates/ci/forgejo/js.yaml`, `crates/greengate/tests/it/ci_templates.rs`, `docs/ci.md`, `changes/rnd-release-reuse.md`
- [ ] Phase 2 — greengate release, minor bump (tag-release skill): `CHANGELOG.md`, `Cargo.toml`, `Cargo.lock`
- [ ] Phase 3 — ticket-vision: `.forgejo/workflows/release.yaml`, `.forgejo/workflows/ci.yaml`, `docs/plans/2026-12-03-rnd-release-reuses-main-evidence.md` (pointer); merged after the greengate release
- [ ] Phase 4 — one real ticket-vision patch release (image push, Chart bump on main, the helm-chart dispatch Flux rolls out; the programme's approval covers it) from the merge commit of Phase 3, once its main run posted `greensummit/main-tests` `success` (the release job bumps `chart/ticket-vision/Chart.yaml`); its `evidence` log line and the absence of any test job are recorded in the pointer `docs/plans/2026-12-03-rnd-release-reuses-main-evidence.md` and the ticket's Resolution

## Decision log

- 2026-12-03 — A standalone `evidence` job in ticket-vision instead of
  reading the evidence inside the `workflow_call` of `ci.yaml`, because no
  release has run that path since the switch to rnd, and what
  `github.ref` and the token resolve to inside a Forgejo `workflow_call`
  is unverified; a standalone job removes that unknown.
- 2026-12-03 — A separate job in the templates, not a step of `mode`,
  because `mode` has `timeout-minutes: 5` and flipping `full` on a tag
  would also drop the blocking `audit` job.
- 2026-12-03 — Tree match over main's last 50 commits, because the
  evidence is for the content shipped (ADR-0041), and a merge commit and
  its pull request's head share one tree.
- 2026-12-03 — The branch also carries `chore(adr): refresh the fleet
  pack` (`.adr/packs/decisions.pack`, `adr/HEADS.md`), worktree-task's
  Start step, in its own commit: the pack was behind decisions 2598855.
- 2026-12-03 — Kept deliberate after code review: the deadline is checked
  after each pass over the candidates (one or two, each curl bounded by
  20 s, the 35-min job timeout as backstop); the temp body file is not
  trapped on SIGTERM (ephemeral runners); the API-outage hint line has no
  test of its own (advisory).

## Verification

- Phase 1: `ci_templates.rs` runs the evidence snippet in a shallow clone
  of a scratch repository, with a stub `curl` first on PATH (built with
  `join_paths`; `tool_absent` on bash, git and node) that serves canned
  statuses and records each URL and argv → exit 0 with success on the tag
  commit; with a real `git merge --no-ff`, exit 0 for a tag on the pull
  request's head when the merge commit has success, and exit 1 at once
  with the failure hint when it has failure; exit 1 at once on a
  `[skip ci]` commit and on a tree absent from main; exit 1 after the wait on no status; exit
  1 at once on HTTP 403; Forgejo `status` and GitHub `state` both read;
  the URL is `<api>/repos/<repo>/commits/<sha>/status`; diagnostics on
  stderr only; the token never in the recorded argv →
  `an_rnd_release_reuses_main_evidence_for_its_tree_or_refuses` passes
  its nine cases: tag on M with `state` success → exit 0, stdout M, URL
  `https://api.test/api/v1/repos/o/r/commits/<M>/status?per_page=100`
  recorded, `sekret-token` absent from argv; tag on P with Forgejo
  `status` success on M → exit 0, stdout M; failure on M, tag on P →
  exit 1 in under 10 s with `<M7>=failure` and the failure hint; tag on
  the `[skip ci]` S → exit 1 at once, `<S7>=skipped`; tag on X (off main)
  → exit 1, "not on main's first-parent line"; no status, wait 5 s →
  exit 1 with a `waiting for main's CI` line and the timeout hint, stdout
  empty; 502 then success → exit 0 with `<M7>=http-502` logged; 403 →
  exit 1 in under 10 s, "HTTP 403"; no TOKEN → exit 2, "TOKEN is unset".
  Mutation: dropping `--first-parent` failed the test (the PR head kept
  the wait open 30 s). Piloted against the real Forgejo API from a
  checkout of ticket-vision main 44629f3 (a wrapper adding the mTLS
  client certificate) → exit 0, stdout 44629f3f149e…
- Phase 1: `ci_templates.rs` asserts, in both templates, the `js` skip
  clause, the `evidence` job's `needs`, `if`, `statuses: read`,
  `timeout-minutes: 35` and `gg_release_evidence 1800 30`, and that
  `audit` keeps `if: needs.mode.outputs.full == 'true'` → pass; reverting
  the `js` clause fails it → `an_rnd_tag_runs_evidence_and_audit_not_the_tests`
  passes on both templates; it asserts the clause's exact text, so a
  reverted clause fails it
- Phase 1: `greengate release evidence` joins the name array of
  `every_copy_of_the_snippets_is_identical` → pass → passes with the
  three names
- Phase 1: `actionlint` (when installed) on both templates → exit 0, no
  findings → actionlint 1.7 installed: `github/js.yaml` exit 0, no
  findings; `forgejo/js.yaml` exit 1 with only the findings main's copy
  already has (`runs-on: docker` label, `https://` action URLs), none in
  the new lines
- Phase 3: the ticket-vision copy of the snippet, extracted between the
  markers, equals greengate's (`diff` empty) → <result>
- Phase 4: the release run's `evidence` log shows the reuse line with the
  merge commit's sha, the run has no test job; the tag-to-evidence wait
  and the run's duration are recorded beside v0.9.0's release run → under
  2 min of evidence when main was green, shorter than v0.9.0's → <result>

## Implementation review

- greengate: approve-with-changes, then approve-with-changes on two deltas; fixed: unix-only test helpers gated, `Option` token, names, `d` closure, plan records; opus.
- greengate profiles (sonnet): backend, lang:rust, platform, unix approve-with-changes → approve on the delta; fixed: retry test, curl/fetch stderr kept, outage hint, runner-slot note; three lows deliberate (Decision log).
- ticket-vision: implementation-review, backend, platform approve-with-changes → approve on two deltas; the snippet copy stays byte-identical to greengate's.

## Outcome

<!-- panel: repos=greengate,ticket-vision adds=contract reviewers=backend,lang:rust,platform,tui,unix,architect,po body-sha=80d5306e7ffc -->
