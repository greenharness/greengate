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
