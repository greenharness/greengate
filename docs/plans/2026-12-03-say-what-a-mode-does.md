---
status: active
branch: prog/project-modes/t17-mode-wording
repos: [greengate]
adrs: [ADR-0094, ADR-0009]
ticket: decisions:project-modes/t17-mode-wording
plan-id: p-01M8YGQA2TR547FSSCVWY15Q0E
---
# Say what a mode does, once and correctly

## Review panel

👉 **Decide:** none — approve if a mode's AGENTS.md paragraph may correct the generic block instead of editing it.
📍 greengate · 4 phases · 1 release · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet), codex.
**Changed by review:** owed-gate land measured (two framed lines); git's fetch error kept on the log; maintenance and rnd wording matched to `PairVerdict` and the five dropped names.
**Verdicts:** 5 approve-with-changes in round 1, 5 approve in round 2, backend and lang:rust re-bound after Codex; 6 carried; words 1080 → 1368 (×1.27, wrong-statement fixes); remove 0, merge 0.
📄 Full reviews: [2026-12-03-say-what-a-mode-does.reviews.md](2026-12-03-say-what-a-mode-does.reviews.md)

## Picture

```
 today (rnd, one push)                 after this plan
 ---------------------                 ---------------
 land ----> "4 skipped by mode rnd"    land ----> (asks quietly)
   |                                     |
   v                                     v
 pre-push -> "4 skipped by mode rnd"   pre-push -> "4 skipped by mode rnd"
         -> "4 skipped by mode rnd"            (its run says it once)
```

A push in `rnd` used to print the mode's skip line once for every question
asked about the stage; after this plan only the stage run prints it.

## Goal

Three outputs misstate a project mode (ADR-0094) on the pilots, found by
t09 and t12. After this plan an agent reading them knows what ran: the
generated AGENTS.md paragraph says what each mode runs at commit, at push
and in CI; a stage prints `checks skipped by mode rnd` once, not two to
four times; and the rnd CI template says when it could not fetch a pull
request's base branch, instead of claiming the base does not declare
`rnd`. Each is pinned by a test, and the change ships in a greengate
release.

## Non-goals

- No behaviour change to any gate, mode or template decision: what runs
  stays exactly as it is, only what is said about it changes. A base that
  cannot be fetched is still judged in `maintenance`.
- No change to the AGENTS.md block of a repository that declares no mode:
  a mode still adds one paragraph and changes nothing else, so the generic
  sentence "pre-push gates include the test suite" stays, and the `rnd`
  paragraph says that suite does not run there unless it is declared
  under another name.
- No mode in `greenbelay board`, the status line or a PR body (the map's
  Not yet specified).
- No change to the `gg_mode` snippet, which the merge-when-green skill
  copies verbatim.
- Workflows already rendered in the pilots keep the old wording until
  they adopt the new template; only the templates change here.
- ticket-vision's AGENTS.md is not regenerated here: it drifts once it
  installs the release. A follow-up in its inbox names the regeneration.

## Code review

- greengate: backend, lang:rust, platform, unix, tui

## Behaviour

**1. One skip line per stage run.** `select` in `dispatch.rs` gains an
`announce` flag. The stage run (`selected_during`, called by the
pre-commit and pre-push runs and `greengate run`) announces the
`hook.skip`, mode, `replaced by test-selected`, `paused during` and
`held back` lines as today. The questions asked about a stage beside its
run (`scoped_push_gates`: the stamps a push owes, called twice by
`pre_push` and once each by `land`'s prestage and the rehearsal plan;
`owed_audits`) go through `selected_quietly` and print none of them.
Measured before the change on a scratch `rnd` repository: the pre-push
hook printed the line twice for one ref (more with audits opted in), and
`greengate land` printed it from its own process as well, which ran no
stage. After: one line from each stage run, so `land` with the real
pre-push hook prints exactly one (the hook's). A land that owes gates
rehearses them first; that rehearsal is a stage run of its own and says
its line too, inside the `rehearsing <gate>` .. `rehearsal of <sha>
passed` lines that frame it, so the two are not read as a repeat
(measured: two lines). The line keeps its one form, on stdout like every
stage line: `! N checks skipped by mode rnd: <id>, <id>`, with the full
check ids, which the tests assert.

**2. The AGENTS.md paragraph per mode** (`agents_md.rs`, `mode_paragraph`):

- `rnd`: "the test gates (cargo-test, run-tests-js, go-test, pytest,
  test-selected) run at neither commit nor push, so the test suite named
  above does not run before the push unless it is declared under another
  name; every other gate runs as declared, clippy, go-vet and pyright
  included. Each stage names the gates it drops once, in a `skipped by
  mode rnd` line." The CI sentences stay. The mode drops those five names
  only (`project_mode.rs`), so a suite declared under another name still
  runs, and the paragraph says so.
- `maintenance`: "each gate runs at the stage this repository declares
  it, which `greengate list --json` reports. A gate declared at both
  commit and push, blocking at commit, is not repeated at push when every
  pushed commit, or the pushed tip, passed it at commit; it runs when any
  did not, and a commit-time run a busy host deferred to CI is deferred to
  CI again. CI runs the full suite on every pull request." This replaces "every gate runs at commit and push", which was
  false wherever a gate is declared at one stage and for the push twin of
  a commit-time `test-selected` (`ci.test-gate-stage`, ADR-0009). Each
  clause follows `PairVerdict` in `hooks/run_tests.rs`: `Gated` skips
  (every commit stamped, or a tip that passed), `Deferred` defers to CI,
  `Unstamped` and `NotPaired` (a warn pair, or a scope that missed a file)
  run.
- Every line stays within 80 columns; the selector paragraph is unchanged.
- greengate's own `AGENTS.md` (it declares `maintenance`) is regenerated
  with the worktree's binary.

**3. The rnd template's base fetch** (`templates/ci/{github,forgejo}/js.yaml`).
The mode job's pull-request decision moves between
`# >>> greengate pull-request mode (keep every copy identical)` and
`# <<< greengate pull-request mode` markers, identical in both templates;
the test extracts by the `# >>> greengate pull-request mode` prefix, with
the `greengate project mode` block that defines `gg_mode`. When `git
fetch` of `refs/heads/$BASE_REF` fails, the summary reads
`mode: maintenance (base branch <ref> could not be fetched)`, and git's
own error stays on the step log (the `2>/dev/null` goes). The wording
names no cause: a missing branch, a token or a network failure read the
same, and no retry is added, since the fallback runs the full suite. When
the fetch succeeds and the base is not `rnd`, it keeps
`mode: maintenance (base does not declare rnd yet)`. The outputs `mode`
and `full` are unchanged in every case.

## Phases

- [x] Phase 1 — one skip line per stage run: `crates/greengate-runtime/src/dispatch.rs`, `crates/greengate/tests/it/project_mode.rs`
- [x] Phase 2 — the AGENTS.md paragraph per mode: `crates/greengate-runtime/src/agents_md.rs`, `AGENTS.md`
- [x] Phase 3 — the template names a base it could not fetch: `templates/ci/github/js.yaml`, `templates/ci/forgejo/js.yaml`, `crates/greengate/tests/it/ci_templates.rs`
- [ ] Phase 4 — release note and release: `changes/mode-wording.md`, then the `tag-release` skill's release PR (`Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`). t15 also releases; whichever tags second takes the next version, and no tag is moved. t15 edits the same templates and `ci_templates.rs` (other hunks; t17's test sits apart from the file's end and from the `every_copy…` list): the second PR to merge rebases on main, re-runs the Phase 1–3 tests and `greengate agents-md --check`, and takes the next version for its release PR.

## Decision log

- 2026-12-03 — Quiet selection over a per-process dedup, because a dedup
  would still print a pre-push line from a land process that runs no
  stage, and the questions about a stage are not its run.
- 2026-12-03 — The mode paragraph corrects the generic block rather than
  editing it, because a repository without a mode keeps its block byte for
  byte (the existing test pins this).

## Verification

- Phase 1: `rnd_says_its_drop_once_per_stage` drives the pre-push hook
  with a ref line, then `greengate land` (owing no gate) with the real
  pre-push hook shim against a bare remote → exactly one `skipped by mode
  rnd` line in each, stdout and stderr merged, no TTY, in the form above
  → observed: pre-push 1, land (no gate owed) 1, form `4 checks skipped by
  mode rnd: pre-push-run-tests-js, pre-push-cargo-test, pre-push-go-test,
  pre-push-pytest`; pass. A land that owes a declared heavy gate → two, the first
  inside the rehearsal's frame → observed: 2, first inside the frame; pass. `rnd_drops_a_declared_commit_time_suite` counts one at
  pre-commit → one line, pinned; pass.
- Phase 2: `the_mode_paragraph_appears_only_for_a_declared_mode` checks
  both paragraphs' wording, 80 columns, and the byte-for-byte invariant →
  → observed: pass (17 agents_md unit tests); `greengate agents-md --check`
  with the worktree's binary → up to date; pass.
- Phase 3: `a_base_that_cannot_be_fetched_says_so` runs the extracted
  project-mode and pull-request blocks under `set -euo pipefail`
  (`EVENT=pull_request`, `BASE_REF` set) against a local origin, exit 0
  in every case: rnd base → `rnd`, maintenance base
  → `base does not declare rnd yet`, missing branch → `base branch
  release could not be fetched`, and the two templates' blocks are
  identical → observed: rnd → `mode=rnd`, `full=false`; maintenance →
  `mode=maintenance`, `full=true`, `base does not declare rnd yet`; missing
  branch → `mode=maintenance`, `full=true`, `base branch release could not
  be fetched`, git's error on stderr; pass (14 ci_templates tests).
- Phase 4: the release's tag run concludes `success` and the installed
  binary reports the new version → not yet run; after the merge.

## Implementation review

- implementation-review (opus, round 1): approve-with-changes, 2 high (ticks
  and observed results, now filled), 2 low. Fixed: `announce: bool` became
  an `Announce` enum; a weak binding was renamed; the test assertions are
  order- and wrap-insensitive; `pr_mode` cleans up before it asserts;
  `base_why` is initialised. Kept, with reasons: the two-value switch on
  `select` stays private behind the two named wrappers.
- code-review backend, lang:rust, platform, unix, tui (sonnet, round 1):
  approve or approve-with-changes; every change above traces to one of them.
  Carried: the fork-PR and real-terminal checks listed below.
- Round 2 (delta) re-ran implementation-review on the renames and test
  tightening, see the closing commit.

Carried, to check after the merge: a real fork pull request whose base
cannot be fetched behaves as in the fixture; the Forgejo runner's log shows
git's error; `greengate pre-push` in a real terminal prints the one line.

## Decision log

- 2026-12-03 — The fleet pack re-vendored on this branch (`chore(adr)`),
  because `greentopo add --check` reported it one revision behind; the
  RULES line this review reads is its sha.

## Outcome

<!-- panel: repos=greengate reviewers=backend,lang:rust,platform,tui,unix,codex body-sha=c5aca6a73147 -->
