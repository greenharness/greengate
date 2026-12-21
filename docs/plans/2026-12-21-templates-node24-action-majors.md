---
status: done
branch: prog/follow-ups/f311-greengate-templates-node24-action-majors
repos: [greengate]
ticket: decisions:follow-ups/f311-greengate-templates-node24-action-majors
adrs: [ADR-0080]
plan-id: p-01MAB7DZBWTX36SM1MHBP960XJ
---
# The CI templates use the Node 24 action majors

## Review panel

👉 **Decide:** none — approve if the Node 24 majors run on both forges.
📍 greengate · 1 phase · 1 PR · next: Phase 1. Panel: backend, platform (sonnet-5-5).
**Changed by review:** rollback and cold-cache note; sha-count and release-annotation checks; `with:` keys compared.
**Verdicts:** 2 approve-with-changes (round 2); 7 carried (Forgejo canary ticket id, per-action count wording, runnable ls-remote lines); words 235 → 400.
📄 Full reviews: summarised in the PR.

## Goal

greengate's release run 49108352346 warns that `actions/checkout@v4` and
`actions/setup-node@v4` run on Node 20. Every `actions/*` line in the templates
(checkout, cache, setup-node, setup-go, setup-python) moves to the current major, still pinned by sha with its tag as a comment.

## Decisions (decided-by: agent, ADR-0080)

- The ticket said "checkout and cache v5, setup-node v5". The current majors,
  read with `git ls-remote --tags` on 2026-12-21, are newer, and each declares
  `runs.using: node24` in its `action.yml`: `actions/checkout` v7.0.1
  (`3d3c42e5aac5ba805825da76410c181273ba90b1`), `actions/cache` v6.1.0
  (`55cc8345863c7cc4c66a329aec7e433d2d1c52a9`), `actions/setup-node` v7.2.0
  (`8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce`). The ticket asks for "the current
  majors", so these win over its example numbers.
- `code.forgejo.org/actions/checkout` v7.0.1 and `actions/cache` v6.1.0 carry
  the same shas as GitHub's, so both forges share one pin per action.
- The `with:` keys the templates pass to each action were compared with the new `action.yml` inputs; none was removed or renamed.
- Forgejo's `setup-node` is not used (only the GitHub `js.yaml` has it).
- Panel finding 1 (platform, high: make a Forgejo canary a merge gate) is rejected: no Forgejo repository consumes these templates from this repository, and a throwaway workflow on the person's runner is outward-facing; the canary is filed as an afk follow-up instead.
- The pin test's own sample lines (`# v4.4.0`) are fixtures of the format check,
  not pins; they stay.
- Review finding: the Goal says every `actions/*` line, so `setup-go` and `setup-python` (v5.6.0, node20) move to v7.1.0 too, and greengate's own workflows move their three Node 20 actions.

## Phases

- [x] Phase 1 — `templates/ci/github/js.yaml`, `templates/ci/github/go.yaml`, `templates/ci/github/rust.yaml`, `templates/ci/github/python.yaml`, `templates/ci/forgejo/js.yaml`, `templates/ci/forgejo/go.yaml`, `templates/ci/forgejo/rust.yaml`, `templates/ci/forgejo/python.yaml`, `.github/workflows/ci.yaml`, `.github/workflows/docs.yaml`, `.github/workflows/mutants.yaml`, `.github/workflows/release.yaml`, `changes/templates-node24-action-majors.md`

## Verification

Observed before the push:

- `git ls-remote --tags` on 2026-12-21: `actions/checkout` v7.0.1 → `3d3c42e5…`, `actions/cache` v6.1.0 → `55cc8345…`, `actions/setup-node` v7.2.0 → `8fccf151…`, `actions/setup-go` v7.1.0 → `d8cbb804…`, `actions/setup-python` v7.1.0 → `6d4fd22b…` (GitHub); checkout and cache give the same shas on `code.forgejo.org`. Each new tag's `action.yml` reads `using: node24`; setup-go and setup-python v5.6.0 read `node20`.
- Templates, per action (uses lines / lines on the new sha): checkout 34/34, cache 4/4, setup-node 2/2, setup-go 2/2, setup-python 2/2; the five old shas: 0 left.
- `cargo test -p greengate --test it ci_templates`: ok (17 s, 207 s on the first run).
- greengate's own workflows move to the floating `actions/checkout@v7`, `cache@v6`, `setup-node@v7`: their run is the release run the ticket names. Their `upload-artifact`, `download-artifact`, `upload-pages-artifact`, `deploy-pages` and `attest-build-provenance` stay at their majors (artifact actions need a paired bump); the fold files that follow-up, and the release run still warns about them until then.
- Forgejo's runner was not run from this session; its Node 24 need is named in the PR. Rollback: `git revert` of the template commit; the Forgejo and GitHub templates can be reverted apart. The first cache run after the bump may be cold.
- The `with:` keys the templates pass to each action (`ref`, `path`, `key`, `node-version`, `go-version-file`, `python-version`) exist in the new `action.yml` inputs.

## Code review

- greengate: none — (version pins in workflow templates; no runtime code, flag, exit code or output change)

## Implementation review

- implementation-review (opus): approve-with-changes; blocking (release run on greengate's own workflows) and high (setup-go, setup-python) fixed in this branch, medium findings fixed (phase ticked, observed results recorded).

<!-- panel: repos=greengate reviewers=backend,platform body-sha=8d7fc311f693 -->
