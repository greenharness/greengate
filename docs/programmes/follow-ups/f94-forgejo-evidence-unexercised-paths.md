+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Exercise the Forgejo templates' evidence paths the f89 canary skipped

## Question

f89 (greengate#830) ran the host-mode canary of the go, python and rust Forgejo templates green, `sign` and `evidence` included. Its tag was pushed after every `sign` had finished, and every note was present and signed, so three `evidence` paths never ran: waiting for a note that lands late, refusing a missing note or one not signed by `ci@main`, and skipping a test that a `pre-push-*` note already covers. Does each behave as the templates intend on this Forgejo's `ubuntu-latest`?

## Look at

- f89's Resolution: the scratch setup (user-space toolchains, the zig `cc` wrapper for rust, the throwaway `ATTEST_SIGNING_KEY` and `allowed_signers` line) and "Not exercised".
- f75 and f79: why the canary is host-mode and the scratch repository is under `fredericrous`.
- The `evidence` job and the `sign evidence` snippet in `templates/ci/forgejo/{go,python,rust}.yaml`.
- `forgejo-recipes` for the API and for reading a job log.

## Answer looks like

Runs in a private scratch repository under `fredericrous`, set up as in f89, one per path: a `v*` tag pushed while `sign` is still running (the evidence job waits, then passes); a tag whose tree has no `ci@main` note, and one whose note is signed by a key outside `allowed_signers` (the evidence job refuses, naming the cause); a tree carrying a signed `pre-push-*` note for a test (that test is skipped). Record each job's conclusion and the log line showing the path taken. Delete the scratch repository afterwards. The published templates are not changed unless a path misbehaves, and then the defect is the finding.

## Done when

Each of the three paths has a recorded run with its conclusion and log evidence, or a recorded reason it cannot run on this fleet.

## Handoff

held: the Forgejo client certificate `~/.config/mtls/daddyshome-client.crt` expired on 2026-12-22 16:22:40 GMT, so no scratch repository can be created; renewing it needs the person's Authelia login (homelab follow-ups t182-renew-daddyshome-client-certificate, `hitl`). Once its Step 4 probe answers 200, from the greengate checkout: `relais programme relaunch follow-ups f94-forgejo-evidence-unexercised-paths`.

2026-12-23, held before any run: the Forgejo client certificate (`~/.config/mtls/daddyshome-client.crt`) expired on 2026-12-22 16:22:40 GMT, and every API call now ends in `HTTP 000`, "certificate expired". Creating the scratch repository, setting its `ATTEST_SIGNING_KEY` secret and deleting it all need that API. The renewal is homelab's `follow-ups/t182-renew-daddyshome-client-certificate` (its Steps 1 to 4 hold the exact commands); the download is behind the person's Authelia login. The internal listener that asks for no certificate was not used: the standing rule is certificate and token both.

Nothing was created on Forgejo, and none of the three paths has run. Relaunch once t182's Step 4 probe answers 200.

Design for the run, from reading the templates, greensummit's pinned `action.yml` and the `forgejo-runner-standard` configuration; none of it has been tried:

- **Setup** as in f89, without the `audit` jobs. `allowed_signers` holds the throwaway `ci@main` key and a second throwaway key for a `dev@` principal.
- **Late note:** in the scratch copy, `sign` gets a `sleep 90` step first (the evidence poll is 30 s); push the tag once `sign` is running. Do one template at a time: the runner class has at most 3 pods, shared with other repositories, so three waiting `evidence` jobs could keep every `sign` from starting.
- **Missing note:** tag a commit that is not on `main`. The template waits 2700 s before it refuses; shorten that argument in the scratch copy and say so in the Resolution. The runner's own `timeout` is 3 h, above the job's 50 minutes.
- **Outside signer:** on another tree off `main`, push a note naming the three `ci-main-*` gates, signed by a key absent from `allowed_signers`. The wait should end at once (it does not verify), and the verify step should cover nothing. The same with the `dev@` key checks that `principal: ci@main` is enforced.
- **`pre-push-*` skip:** push a `dev@` note naming `pre-push-go-test`, `pre-push-pytest` and `pre-push-cargo-test` before pushing its tree to `main`. The verify step takes the runner's own platform by default, so the note must say `x86_64-linux`, or whatever the runner reports. Give that tree one failing test per language: the job is then green only if the test step was skipped.
