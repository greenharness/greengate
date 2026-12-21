+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: the Forgejo templates cannot run on this Forgejo: its runners serve only `:host` labels, none named `docker`, so a `runs-on: docker` job waits forever.

Tried 2026-12-21: a private scratch repository on git.daddyshome.fr with one job per image (`golang:latest`, `python:3.12`, `rust:latest`, plus `node:26`), each with `runs-on: docker`, the f311 checkout pin (v7.0.1) and the `actions/cache` save and restore pins (v6.1.0). The run stayed `waiting` for 12 minutes and no job started, so there is no conclusion and no checkout or cache step result for any image. The scratch repository is deleted.

Why it cannot start (read from homelab `kubernetes/homelab/apps/forgejo-runners/config-*.yaml` and `scaledjob-standard.yaml`):

- Every runner class registers `<label>:host` labels only (`ubuntu-latest`, `homelab`, `homelab-ci`, `live-eval`, per-repository names). No class serves `docker`, which the four templates use.
- `scaledjob-standard.yaml` says "No docker daemon, no DinD, no job container": a job runs in the runner pod, so a `container:` image is not used on this fleet.

So the question needs a runner with a docker backend, which this Forgejo does not have. Not checked: whether the three images carry Node 24. Local `podman run` failed on this machine (overlay mount `input/output error`) and docker has no daemon. The images are Debian-based and, from their published contents, carry no Node, in which case `checkout` v7.0.1 would fail on `node: not found` in all three; that is unverified.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f75-forgejo-templates-canary-run.md
