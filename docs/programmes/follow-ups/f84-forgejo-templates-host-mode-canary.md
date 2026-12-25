+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: host-mode, the Forgejo templates do not run green: the Node install step cannot write `/usr/local`; with it removed, checkout passes and each test and audit job fails on a missing toolchain (go, pip, rustup/cargo); a separate probe shows cache save and restore work.

Run 2026-12-22 on git.daddyshome.fr, one push to a private scratch repository (since deleted). Copies of `templates/ci/forgejo/{go,python,rust}.yaml` had `runs-on: ubuntu-latest` and no `container:` block (go kept `GOTOOLCHAIN: auto` as a job `env`). Two sets ran: **A**, the copies as above, and **B**, the same with the "Install Node 24 for the actions" step also removed, to reach the steps behind it. The repository held a throwaway `ATTEST_SIGNING_KEY` and its `allowed_signers` line.

The repository has to be in the `fredericrous` organisation: the runners register there only, and a first attempt under a personal account got no task in over 15 minutes.

| job | A: conclusion | B: conclusion | B: checkout | B: first failing step |
|---|---|---|---|---|
| go `go` | failure | failure | success | `go vet ./...` (`go: command not found`) |
| go `audit` | failure | failure | success | `go install …govulncheck` |
| python `python` | failure | failure | success | `pip install …` (`pip: command not found`) |
| python `audit` | failure | failure | success | `pip install pip-audit` |
| rust `rust` | failure | failure | success | `rustup component add …` (`rustup: command not found`) |
| rust `audit` | failure | failure | success | `cargo install cargo-audit` |
| `sign` (all three) | skipped | skipped | not run | test job failed |
| `evidence` (all three) | skipped | skipped | not run | not a `v*` tag |

- **A, every job:** "Install Node 24 for the actions" failed (`tar: … Permission denied` unpacking into `/usr/local`; the job is not root), so checkout and every later step were skipped.
- **B:** the greensummit verify step's status was success in the three test jobs. The action is fail-open and the scratch repository had no signed note, so verifying a real note was not exercised. go's `test -z "$(gofmt -l .)"` reported success although `gofmt` is missing (the empty substitution passes `test -z`): a false green on a host without Go.
- **Cache:** the three templates have no cache step. A separate probe job ran `actions/checkout` v7.0.1, then `actions/cache` save and restore v6.1.0: all succeeded, `cache-hit=true`, within one job's pod.
- **Host toolchains** (probe job): go and gofmt missing; `rustup`, `cargo`, `rustc` missing; `python3.12` missing (`python3` is 3.13.5; no `python`, `pip` or `pip3`). Present: node v22.23.2, curl 8.14.1.
- **Not exercised:** the `sign` and `evidence` jobs, every step after the first failing one, and the published container images.

The published templates are unchanged.
