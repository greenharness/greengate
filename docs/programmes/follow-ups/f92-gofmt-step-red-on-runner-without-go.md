+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# The go format step goes red with 127 on a runner without Go

## Question

f88 (greengate#829) made `out=$(gofmt -l .) && test -z "$out"` keep `gofmt`'s exit status in `templates/ci/forgejo/go.yaml` and `templates/ci/github/go.yaml`. Its test runs each template's line under a shell with `gofmt` off `PATH` and records 127. Does the step go red with 127 on a real Forgejo runner that has no Go installed, the way the test says?

## Look at

- f88's Resolution: the four cases run and the exit codes recorded.
- `templates/ci/forgejo/go.yaml`, its format step.
- f84 and f89: the host-mode canary on this fleet (`ubuntu-latest`, no `container:` block, scratch repository under `fredericrous`), and the `forgejo-recipes` skill for the API and for reading a job log.

## Answer looks like

One run in a private scratch repository under `fredericrous`, holding a copy of the Forgejo go template's format step and a Go-free host runner (no `go` or `gofmt` on `PATH`). The job's conclusion and the step's exit code are recorded: the step fails with 127. The scratch repository is deleted afterwards. The published templates are not changed.

## Handoff

2026-12-22: held, nothing ran on Forgejo. The mTLS client certificate
`~/.config/mtls/daddyshome-client.crt` expired on 2026-12-22 16:22:40 GMT, and
git.daddyshome.fr refuses every API call and push with
`sslv3 alert certificate expired` (curl reports `HTTP 000`). Renewing it needs
the person's Authelia login: homelab follow-ups t182 holds the exact commands.
No scratch repository was created, so there is nothing to delete.

Once t182's probe answers 200, relaunch this ticket. It needs no plan (no code
or config change). Next, in order:

1. `POST /api/v1/orgs/fredericrous/repos`: private `f92-go-free-canary`.
   Runners serve that organisation only.
2. Push one commit to `main` with a `go.mod`, a formatted `main.go` and
   `.forgejo/workflows/go.yaml`: the `go` job of
   `templates/ci/forgejo/go.yaml` alone, with `runs-on: ubuntu-latest`, no
   `container:` block, no "Install Node 24 for the actions" step, and the
   format step byte for byte. Before the format step, add one that prints
   `command -v go gofmt || echo "no go, no gofmt"`, to show the runner is
   Go-free. Install no toolchain.
3. Record the job's conclusion and the format step's exit code, read from the
   job log (the `forgejo-recipes` skill). Expected: failure, 127.
4. Delete the scratch repository (204, then 404), write the Resolution and
   close the ticket.
