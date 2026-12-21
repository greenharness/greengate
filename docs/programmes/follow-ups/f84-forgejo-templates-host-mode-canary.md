+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Run a host-mode canary of the Forgejo templates on this Forgejo

## Question

f79 (greengate#808) decided that the Forgejo templates are exercised on this fleet host-mode, on `ubuntu-latest`, with no `docker` runner added. Run that canary: do the steps of `templates/ci/forgejo/{go,python,rust}.yaml` run green on this Forgejo's `ubuntu-latest` runner when the `container:` block is removed?

## Look at

- f79's Resolution: why host-mode, and what the canary does not show (the published container images stay unexercised).
- f75's Resolution: the scratch-repository attempt that waited on `runs-on: docker`.
- `forgejo-recipes` for the API (mTLS certificate and token) and for reading a job log.

## Answer looks like

One run in a private scratch repository on git.daddyshome.fr, with copies of the three templates using `runs-on: ubuntu-latest` and no `container:` block. Record each job's conclusion and the results of its checkout and cache steps. Name each host toolchain that is missing (go, python 3.12, rust). Delete the scratch repository afterwards. The published templates are not changed.
