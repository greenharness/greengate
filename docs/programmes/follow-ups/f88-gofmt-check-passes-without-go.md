+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The go templates' gofmt check passes on a host without Go

## Question

f84 (greengate#823) ran the go template's steps on the Forgejo host, where `go` and `gofmt` are missing. The format check `test -z "$(gofmt -l .)"` reported success: a missing `gofmt` prints nothing to stdout, the empty substitution passes `test -z`, so the step is a false green. The same line is in `templates/ci/forgejo/go.yaml:61` and `templates/ci/github/go.yaml:118`. Make the check fail when `gofmt` is missing, in both templates, and show it: with `gofmt` absent the step must exit non-zero; with it present, unformatted files must still fail and clean trees must still pass.

## Look at

- f84's Resolution, bullet B: the false green on the host without Go.
- The two template lines named above; keep the rest of each step unchanged.

## Answer looks like

One change to both templates that makes a missing `gofmt` fail the step, with a test or a recorded run that shows the step failing with `gofmt` removed from `PATH` and passing on a formatted tree. The published templates change only on that line.
## Resolution

gist: both go templates keep `gofmt`'s exit status, so a missing or failing `gofmt` fails the format step.

The step is now `out=$(gofmt -l .) && test -z "$out"` in `templates/ci/forgejo/go.yaml`
and `templates/ci/github/go.yaml`. `the_go_format_step_fails_when_gofmt_cannot_run`
runs each template's own line: missing 127, cannot parse 2, lists a file 1,
clean 0. It was red on the old line (missing exited 0). With the host's real
`gofmt`, under `bash -e` and `sh -e`: formatted 0, unformatted 1, unparsable 2;
`gofmt` off `PATH` 127. `docs/ci.md` and the changelog fragment carry the new
line. Plan: `docs/plans/2026-12-22-gofmt-check-fails-without-gofmt.md`.
