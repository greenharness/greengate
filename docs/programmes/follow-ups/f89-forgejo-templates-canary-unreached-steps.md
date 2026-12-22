+++
type = "task"
mode = "afk"
status = "open"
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
