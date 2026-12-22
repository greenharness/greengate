+++
type = "task"
mode = "afk"
status = "open"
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
