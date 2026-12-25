+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Give the Forgejo go, python and rust jobs a Node 24 in the container

## Question

f78 (greengate#802) found that none of `golang:latest`, `python:3.12` and `rust:latest` carries Node, so `actions/checkout` v7.0.1 and `actions/cache` v6.1.0 fail with `node: not found` in those job containers. This affects the 12 jobs in `templates/ci/forgejo/{go,python,rust}.yaml`, 4 per file. The `js.yaml` jobs use `node:26` and are fine. Change those templates so that each job using a node action has a Node 24 in its container before the action runs.

f79 (greengate#808) chose host-mode on `ubuntu-latest` for this fleet's canary, where the runner supplies Node. That does not make this change moot: the published templates keep `runs-on: docker` and `container:` for users with a docker runner, and f79 names this change as still the template owner's.

## Look at

- f78's Resolution: the digests read, and the options. A `setup-node` step cannot come first, because it is itself a node action.
- Option A: an image that carries both the language toolchain and Node 24.
- Option B: `run:` steps that install Node 24 before `checkout`. These steps also need `curl` and `ca-certificates` in the image.
- f79's Resolution: why the container path stays unexercised on this fleet.

## Answer looks like

A merged change to the three templates. Check it without a runner by scanning the chosen image's layers for a Node 24 binary (`skopeo copy` then `tar -tzf`, as f78 did). For install steps, check that the job's base image has `curl` and `ca-certificates`.

## Resolution

gist: the 12 go, python and rust jobs install Node 24 from nodejs.org (checksum-verified, into `/usr/local`) in a first step before `checkout`.

Option B, `run:` steps, each job's first step. `curl`, `tar`, `sha256sum` and the CA bundle are present in all three images (layers scanned with `skopeo copy` and `tar -tzf`, linux/amd64, 2026-12-21). The sha256 check runs against the real `SHASUMS256.txt` and x64 tarball (`node-v24.24.0-linux-x64.tar.gz: OK`); the Linux binary itself was not run (no docker daemon here, and the runner run is f79). Option A (a published image) was not taken: the templates cannot own an image. decided-by: agent (ADR-0080).
