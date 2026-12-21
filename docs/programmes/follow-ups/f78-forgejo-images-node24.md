+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Check whether the Forgejo template images carry Node 24

## Question

f75 (greengate#800) could not run the Forgejo templates: the fleet has no `docker` label, so no job started. Its answer left one fact unverified: do `golang:latest`, `python:3.12` and `rust:latest` carry Node 24, which `actions/checkout` v7.0.1 and `actions/cache` v6.1.0 need in the job container? The f75 answer guesses no (no Node in the official images), so `checkout` would fail with `node: not found`. Verify it without a Forgejo runner.

## Look at

- greengate `templates/ci/forgejo/*.yaml`: the images and the f311 action pins.
- f75's Resolution: local `podman run` failed on an overlay mount error and docker has no daemon, so read the images from the registry instead of running them.
- The `node` binary and version in each image: the image config and layers, read with a registry client such as `skopeo inspect` or `crane`, or `podman` once its storage works.

## Answer looks like

For each of the three images, the `node --version` it carries (or `none`), with the image digest read and the command used. If none carries Node 24, name the change the templates need (for example a `setup-node` step, or a different image), as a ticket for the template owner. Do not run any template against the fleet here: the runner choice is ticket f79.
