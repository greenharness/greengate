---
status: done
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

- Each of the 12 jobs has the install step first. Input: the three files, split per job. Expected: 12 of 12. Actual: 12 of 12 (4 per file), install step before `checkout`.
- The step's shell against the real nodejs.org files, unpacked into a scratch directory on the macOS host. Input: `latest-v24.x/SHASUMS256.txt` and the x64 tarball. Expected: tarball found, checksum ok. Actual: `node-v24.24.0-linux-x64.tar.gz: OK`. Not covered: running the Linux binary and writing `/usr/local` (no docker daemon here; a runner run is f79).
- The images' layers, `skopeo copy` then `tar -tzf`. Input: `golang:latest`, `python:3.12`, `rust:latest` (linux/amd64). Expected: curl, tar, sha256sum, CA bundle. Actual: `usr/bin/curl`, `usr/bin/tar`, `usr/bin/sha256sum`, `etc/ssl/certs/ca-certificates.crt` in all three.

## Code review

Declared code review for greengate: none — YAML templates, no code.

## Non-goals

No change to `js.yaml`; no runner run (f79); no signature check of `SHASUMS256.txt`.

## Implementation review

- Delta approve-with-changes, all four resolved. Round 1 approve-with-changes: results recorded (1); empty-tarball guard added and comment narrowed to checkout and cache (3); the Linux binary check is named not covered (2); `deliberate: same-host SHASUMS256.txt, no signature check, for a copy-in template` (4).
