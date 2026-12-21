+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Run a canary of the Forgejo templates on the real Forgejo runner

## Question

f311 (greengate#796) pinned the templates to `actions/checkout` v7.0.1 and `actions/cache` v6.1.0, which need Node 24 in the job container. Only GitHub PR checks ran; no Forgejo run did. Do the Forgejo templates run green on the real Forgejo runner in `golang:latest`, `python:3.12` and `rust:latest`?

## Look at

- greengate `templates/ci/forgejo/*.yaml`.
- f311's Resolution; f197's Resolution for the earlier Forgejo check.
- `forgejo-recipes` for reading a Forgejo job log.

## Answer looks like

One run per container image on the Forgejo runner with its conclusion and the checkout and cache step results, or a ticket naming the image that lacks Node 24 and the change to make.
