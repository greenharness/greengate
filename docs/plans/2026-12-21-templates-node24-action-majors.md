---
status: active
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
moves to the current major, still pinned by sha with its tag as a comment.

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

## Phases

- [ ] Phase 1 — `templates/ci/github/js.yaml`, `templates/ci/github/go.yaml`, `templates/ci/github/rust.yaml`, `templates/ci/github/python.yaml`, `templates/ci/forgejo/js.yaml`, `templates/ci/forgejo/go.yaml`, `templates/ci/forgejo/rust.yaml`, `templates/ci/forgejo/python.yaml`

## Verification

- `git ls-remote --tags` for each new tag on both hosts: shas as above.
- `grep` over `templates/`: no `11d5960a`, `0057852b` or `49933ea5` left, and each new sha (`3d3c42e5`, `55cc8345`, `8fccf151`) present once per `uses:` line of its action.
- After merge, the next release run shows no "Node.js 20 actions are deprecated" annotation.
- `cargo test -p greengate --test it ci_templates`: green.
- CI on the PR (GitHub) green. A run on Forgejo's runner is not available from
  this session; the Forgejo risk (its runner must provide Node 24 for the JS
  actions) is named in the PR and filed as a follow-up (a canary run on the real runner, in `golang:latest` and `python:3.12`). Rollback: `git revert` of the template commit; the Forgejo and GitHub templates can be reverted apart. The first cache run after the bump may be cold.

## Code review

- greengate: none — (version pins in workflow templates; no runtime code, flag, exit code or output change)

<!-- panel: repos=greengate reviewers=backend,platform body-sha=ab4078221379 -->
