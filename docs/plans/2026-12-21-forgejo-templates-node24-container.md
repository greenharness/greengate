---
status: active
branch: prog/follow-ups/f82-forgejo-templates-node24-in-container
repos: [greengate]
ticket: greengate:follow-ups/f82-forgejo-templates-node24-in-container
adrs: [ADR-0080]
---
# Forgejo go, python and rust jobs get Node 24

## Goal

The 12 jobs in `templates/ci/forgejo/{go,python,rust}.yaml` run in images with no Node, so `actions/checkout` and `actions/cache` fail with `node: not found` (f78). Each job gets a Node 24 before its first `uses:` action.

## Decisions (decided-by: agent, ADR-0080)

- Option B, `run:` steps: option A needs a custom image built and published, which these templates cannot own. A first step installs the official Node 24 tarball from nodejs.org into `/usr/local`, checked against `SHASUMS256.txt`.
- Needs `curl`, `tar`, `sha256sum`, `ca-certificates`: read in the layers of `golang:latest`, `python:3.12`, `rust:latest` with skopeo; all four are present in each.
- `runs-on: docker` and `container:` stay (f79).

## Verification

- Each of the 12 jobs has the install step first (parse, count).
- The step's shell runs against the real `SHASUMS256.txt` and tarball in a scratch directory.
- The three images' layers hold the four tools.

## Code review

Declared code review for greengate: none — YAML templates, no code.

## Non-goals

No change to `js.yaml`; no runner run (f79).
