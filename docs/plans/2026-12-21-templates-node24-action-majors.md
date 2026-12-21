---
status: active
branch: prog/follow-ups/f311-greengate-templates-node24-action-majors
repos: [greengate]
ticket: decisions:follow-ups/f311-greengate-templates-node24-action-majors
adrs: [ADR-0080]
---
# The CI templates use the Node 24 action majors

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
- The pin test's own sample lines (`# v4.4.0`) are fixtures of the format check,
  not pins; they stay.

## Verification

- `git ls-remote --tags` for each new tag on both hosts: shas as above.
- `grep` over `templates/`: no `11d5960a`, `0057852b` or `49933ea5` left.
- `cargo test -p greengate --test it ci_templates`: green.
- CI on the PR (GitHub) green. A run on Forgejo's runner is not available from
  this session; the Forgejo risk (its runner must provide Node 24 for the JS
  actions) is named in the PR.

## Code review

- greengate: none — (version pins in workflow templates; no runtime code, flag, exit code or output change)
