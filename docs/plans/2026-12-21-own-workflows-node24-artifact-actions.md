---
status: done
branch: prog/follow-ups/f74-own-workflows-node20-artifact-actions
repos: [greengate]
ticket: greengate:follow-ups/f74-own-workflows-node20-artifact-actions
adrs: [ADR-0080]
plan-id: p-01MABJX2F6D92BD4DHMVJ00QA3
---
# Own workflows use Node 24 artifact and pages actions

## Review panel

👉 **Decide:** none — approve if the Node 24 artifact and pages majors run on the PR's CI.
📍 greengate · 1 phase · 1 PR · next: Phase 1. Panel: backend, platform (sonnet-5-5).
**Changed by review:** Verification rewritten as commands with expected outputs; attest-content, release dry-run and sha-peel checks added.
**Verdicts:** backend approve-with-changes, platform approve (round 2); 2 carried (docs deploy post-merge check; which dry-run steps are skipped); words 192 → 298.

## Picture

```
13 uses: lines in ci/docs/release.yaml
  v3/v4 (node20)  ->  sha-pinned node24 majors
```

The picture shows the 13 action lines moving from Node 20 majors to sha-pinned Node 24 majors.

## Goal

greengate's own `.github/workflows` still run `upload-artifact`, `download-artifact`, `upload-pages-artifact`, `deploy-pages` and `attest-build-provenance` on Node 20 majors, which keeps the release run's Node 20 warning. Move the five to Node 24 majors, sha-pinned with the tag as a comment.

## Decisions (decided-by: agent, ADR-0080)

- Majors read from each `action.yml` on 2026-12-21: `upload-artifact` v7.0.2 (`node24`), `download-artifact` v8.0.2 (`node24`; the pair is v7/v8), `deploy-pages` v5.0.1 (`node24`). `upload-pages-artifact` v5.0.1 and `attest-build-provenance` v4.2.2 are composite: they wrap `upload-artifact` v7.0.1 and `attest` v4.2.1 (`node24`), so they carry no Node 20 step.
- Each is pinned by its tag's commit sha with `# vX.Y.Z`.

## Phases

- [x] Phase 1 — `.github/workflows/ci.yaml`, `.github/workflows/docs.yaml`, `.github/workflows/release.yaml`: 13 `uses:` lines.

## Verification

- `grep -rnE 'uses: actions/(upload|download)-artifact|upload-pages-artifact|deploy-pages|attest-build-provenance' .github/workflows`: 13 lines, each `@<40 hex> # v<x.y.z>`, none `@v3`/`@v4`.
- Each sha equals `git ls-remote <repo> <tag>^{}` (the tag ref when lightweight).
- No upload step relies on hidden files (`.coverage` and the like) without `include-hidden-files`; each download's `name`/`pattern`/`path` inputs exist in v8, and `pattern` without `merge-multiple` still gives one directory per artifact, as `scripts/ci-attest-sign-plan.sh` requires.
- The CI attest job downloads with `continue-on-error`, so it is checked by content: the PR run's `attest-result-*` directories equal the gate count, not only a green job.
- `release.yaml` does not run on the PR: a `workflow_dispatch` with `dry_run=true` on the branch passes (download, attest-build-provenance, upload), and ticket f76 reads the next release run's annotations.

Observed before the push (2026-12-21):

- grep: 13 lines, 13 match `@<40 hex> # v<x.y.z>`; 0 `@v3`/`@v4` left on the five actions.
- `git ls-remote <repo> <tag>^{}` equals each pin (upload-artifact v7.0.2, download-artifact v8.0.2, upload-pages-artifact v5.0.1, deploy-pages v5.0.1, attest-build-provenance v4.2.2); the three directly-run actions read `using: node24`, the two composites wrap `upload-artifact` v7.0.1 and `attest` v4.2.1 (`node24`).
- No `include-hidden-files` or dotfile upload in the workflows. The CI attest download uses `pattern` with no `merge-multiple`; the release download uses `merge-multiple: true` as before.
- `release.yaml`'s `attest-build-provenance` step is skipped when `dry_run` is true (line 428), so a dispatch dry run covers download and upload only; the attest step is checked by the next real release run (ticket f76), remedy a revert of this PR. The first main run of `docs.yaml` covers the pages pair after merge.

## Code review

- greengate: none — (version pins in workflow files; no runtime code; release.yaml is covered by the dry run above)

<!-- panel: repos=greengate reviewers=backend,platform body-sha=c08d1f48edb6 -->
