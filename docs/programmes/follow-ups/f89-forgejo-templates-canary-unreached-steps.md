+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Run the rest of the host-mode Forgejo canary: sign and evidence

## Question

f84 (greengate#823) found the host-mode Forgejo templates red: the Node install step cannot write `/usr/local` for a non-root job, and each test job lacks its toolchain (go, pip, rustup/cargo). Its `sign` and `evidence` jobs never ran, so they are unexercised. Do they run green on this Forgejo's `ubuntu-latest` once the toolchains are in place in user space and the Node step is removed in the scratch copy?

## Look at

- f84's Resolution: the failing steps, the probe's host toolchains, and "Not exercised".
- f75 and f79: why the canary is host-mode and the scratch repository must be in the `fredericrous` organisation.
- `forgejo-recipes` for the API and for reading a job log.

## Answer looks like

One run in a private scratch repository under `fredericrous`, with the copies of the three templates from f84 and a throwaway `ATTEST_SIGNING_KEY` with its `allowed_signers` line. Install go, python 3.12 and rust in user space on the runner first, and record that each install succeeded. Push a `v*` tag so `evidence` runs. Record each job's conclusion, the first failing step if any, and whether `sign` and `evidence` reached their steps. Delete the scratch repository afterwards. The published templates are not changed.

## Resolution

gist: host-mode, with go, python 3.12 and rust installed in user space, every test, audit, `sign` and `evidence` job of the three Forgejo templates runs green; the runner has no `cc`, so the rust jobs were given a zig `cc` wrapper.

Run 2026-12-22 on git.daddyshome.fr in the private scratch repository `fredericrous/f89-host-mode-canary` (deleted afterwards: 204, then 404). Copies of `templates/ci/forgejo/{go,python,rust}.yaml` had `runs-on: ubuntu-latest`, no `container:` block (go kept `GOTOOLCHAIN: auto` as a job `env`) and no "Install Node 24 for the actions" step. It held a throwaway `ATTEST_SIGNING_KEY` and its `allowed_signers` line. One push to `main`, then the tag `v0.0.1` on the same commit.

Toolchain installs, a step added to each test and audit job; every one succeeded, on both pushes where the job ran:

- **go:** go1.27.5 from go.dev, checksum verified, into `$HOME`.
- **python:** CPython 3.12.12 by the runner's `uv` (with `UV_PYTHON_DOWNLOADS=manual`, over the image's `never`), in a venv seeded with pip 26.3.1.
- **rust:** rustc and cargo 1.100.1 by `rustup-init`, checksum verified, minimal profile. The runner has **no `cc`**, which f84 did not list; the step added a zig 0.14.1 `cc`/`ar` wrapper. Rust was not tried without it. go's install step asserts `gofmt` is executable, so the `gofmt -l` step really checked (on f84's bare host it passed without `gofmt`).

`sign` and `evidence` got no install step and ran on the bare host.

| workflow | job | `main` push | `v0.0.1` push | first failing step |
|---|---|---|---|---|
| go, python, rust | test job | success | skipped (tag) | none |
| go, python, rust | `audit` | success | success | none |
| go, python, rust | `sign` | success | skipped (tag) | none |
| go, python, rust | `evidence` | skipped (not a tag) | success | none |

- **`sign`** reached all its steps: `ci-main-go`, `ci-main-python` and `ci-main-rust` each reported `pushed`, and origin then held `refs/notes/greensummit`.
- **`evidence`** reached all its steps: each workflow verified its own `ci@main` note and printed `release reuses main's evidence for tree a7cfd68`.
- **`audit`** is `continue-on-error` on `main`; the runner's per-step status shows each audit command itself succeeded, and on the tag, where the job blocks, all three passed.
- **rust `audit` time:** `cargo install cargo-audit` built from source, and the job took about 6 of its 15-minute timeout on `main`.
- **Not exercised:** `evidence`'s wait for a late note (the tag was pushed after every `sign` had finished) and its refusal paths; skipping a test because a `pre-push-*` note covers it; the Node install step; the published container images.

The published templates are unchanged.
