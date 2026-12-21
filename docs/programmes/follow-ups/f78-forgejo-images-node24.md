+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: none of `golang:latest`, `python:3.12` and `rust:latest` carries Node, so `actions/checkout` v7.0.1 would fail with `node: not found`; the templates need a Node step or image (a ticket is filed by the fold).

Read 2026-12-21 with `skopeo inspect` and `skopeo copy --override-os linux --override-arch amd64 docker://docker.io/library/<image> dir:<d>`, then `tar -tzf` over every layer, looking for `node`, `nodejs` and `npm` (amd64, `docker.io/library`):

| image | digest | `node --version` | evidence |
|---|---|---|---|
| `golang:latest` (Go 1.27.5) | `sha256:3e9fdd83…f6d1a` | none | 7 layers (~31k entries) hold no `node`; the only `npm` match is Go's vendored `golang.org/x/telemetry/npm` source directory. `PATH=/go/bin:/usr/local/go/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin` |
| `python:3.12` (3.12.16) | `sha256:6a5147c1…4d31` | none | 7 layers (~27k entries), no match |
| `rust:latest` (1.100.1) | `sha256:d8efef41…932f` | none | 5 layers (~25k entries), no match |

The digests are the manifest-list resolution for linux/amd64 at read time (`latest` and `3.12` move). The layers are all `application/vnd.oci.image.layer.v1.tar+gzip`, so the scan read every file. `js.yaml` uses `node:26`, which carries Node by construction, and was not in the question. The finding covers the 12 jobs on the three images (4 each); the other 5 jobs use `node:26`.

Change the templates need (for the template owner, greengate `templates/ci/forgejo/{go,python,rust}.yaml`): give each job that uses a `uses:` node action (`checkout`, `cache`) a Node 24 in the container before it. Options: a `setup-node` step cannot come first, since it is itself a node action; so a different image that carries both toolchains (for example a job image built from the language image plus Node 24), or `run:` steps that install Node 24 before `checkout` (which then also needs `curl` and `ca-certificates` in the image). Whether the fleet's runner supplies its own node for actions is the runner's side and belongs to f79.
