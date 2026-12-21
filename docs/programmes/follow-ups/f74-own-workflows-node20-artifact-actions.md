+++
type = "task"
mode = "afk"
status = "open"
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
