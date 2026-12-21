+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Move greengate's own workflows off the Node 20 artifact and pages actions

## Question

f311 (greengate#796) moved checkout, cache and setup-node in greengate's own `.github/workflows` to Node 24 majors. `upload-artifact`, `download-artifact`, `upload-pages-artifact`, `deploy-pages` and `attest-build-provenance` stay on Node 20 majors and still trigger the release run's Node 20 warning. Which current majors read `using: node24` (the artifact pair is paired: upload v7, download v8), and do the workflows pass on them?

## Look at

- greengate `.github/workflows/*.yaml`: every `uses:` of the five actions.
- Each action's `action.yml` at its current major tag.
- f311's Resolution.

## Answer looks like

The five actions are at Node 24 majors, sha-pinned with the tag as a comment, the upload and download majors paired, and the PR checks green.

## Resolution

gist: the five actions in greengate's own workflows are on Node 24 majors, sha-pinned with the tag as a comment.

`actions/upload-artifact` v7.0.2 and `download-artifact` v8.0.2 (the pair), `deploy-pages` v5.0.1 (`using: node24`), `upload-pages-artifact` v5.0.1 and `attest-build-provenance` v4.2.2 (composite, wrapping `upload-artifact` v7.0.1 and `attest` v4.2.1, both `node24`). 13 `uses:` lines in `ci.yaml`, `docs.yaml` and `release.yaml`. Plan: `docs/plans/2026-12-21-own-workflows-node24-artifact-actions.md`. The next release run's annotations stay with f76.
