---
status: done
branch: prog/follow-ups/f88-gofmt-check-passes-without-go
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f88-gofmt-check-passes-without-go
plan-id: p-01MAF3QWWWKZJB543GPN4MJE8Z
---
# Gofmt check fails without gofmt

## Review panel

👉 **Decide:** none — approve if keeping `gofmt`'s exit status is enough.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet), codex.
**Changed by review:** exact exit codes; `cfg(unix)` test; changelog carries the new line and a fixture warning.
**Verdicts:** 5 approve-with-changes, then 5 approve and codex approve; 0 carried; words 381 → 490 (×1.29, wrong-statement fixes).
📄 Full reviews: [reviews](2026-12-22-gofmt-check-fails-without-gofmt.reviews.md)

## Picture

```
run: line            gofmt missing   gofmt exit 2   lists files   clean
test -z "$(...)"     PASS (false)    PASS (false)   fail          pass
out=$(...) && test   fail            fail           fail          pass
```

Only the new line turns a missing or failing `gofmt` into a failed step.

## Goal

The go CI templates' format step fails when `gofmt` cannot run, on both forges.
Today a missing `gofmt` prints nothing on stdout, so `test -z "$(gofmt -l .)"` passes.

## Non-goals

- The `gate` step's evidence line (`line=ci-main-go=gofmt -l . && …`): it names the gate for reuse.
- `go vet` and `go test`: a missing `go` already fails them with 127.
- Installing Go on a runner, and printing the unformatted file names.

## Code review
- greengate: backend, lang:rust, platform, unix (tui left out: no command-line output change)

## Behaviour

Both templates carry the same line:

```yaml
- run: out=$(gofmt -l .) && test -z "$out" # pre-commit-gofmt
```

The assignment keeps `gofmt`'s exit status. A missing `gofmt` exits 127; a file
it cannot parse exits 2 with empty stdout; both now fail the step. A listed file
fails on `test -z`; a clean tree passes. The `# pre-commit-gofmt` marker and the
GitHub template's `if:` line are unchanged. A repository that copied the old
line keeps it until it updates its copy. The changelog fragment warns that an
unparsable `.go` file, including a fixture under `testdata/`, now fails the step.

## Phases

- [x] Phase 1: the line in `templates/ci/forgejo/go.yaml` and `templates/ci/github/go.yaml`; in `crates/greengate/tests/it/ci_templates.rs`, the string mapping of the reuse test and one new test; the table row in `docs/ci.md`; the fragment `changes/f88-gofmt-check.md`, which tells a repository that copied a go template to replace its gofmt step's command with `out=$(gofmt -l .) && test -z "$out"`; the ticket `docs/programmes/follow-ups/f88-gofmt-check-passes-without-go.md` closed.

## Verification

| check | expected |
|---|---|
| new test on the old line | red |
| new test on the new line: the template's own `run:` line under `bash -e`, `gofmt` missing (exit 127), lists a file, exits 2, clean | exit 127, 1, 2 and 0 respectively |
| `cargo test -p greengate --test it ci_templates` | green |
| the extracted line with the host's real `gofmt`: formatted, unformatted, unparsable tree, and `gofmt` off `PATH` | 0, non-zero, non-zero, 127 |

The new test, `#[cfg(unix)]` (CI runs `cargo test` on Windows), takes from each template the one `- run: ` line marked `# pre-commit-gofmt` (none or two fails), stubs `gofmt` as a shell
function (a freshly written stub can be busy under a parallel fork), and for
the missing case defines no function and sets `PATH=/nonexistent` inside the script. The other stubs return 64 unless their arguments are `-l .`. Exact exit codes, with forge and case in each message: missing 127; exit 2 (stub prints nothing) 2; lists a file (stub prints a name, returns 0) 1; clean 0.

## Outcome

| check | observed |
|---|---|
| new test on the old line | red: forgejo, `gofmt` missing, exit 0 |
| new test on the new line | both forges: missing 127, cannot parse 2, lists a file 1, clean 0 |
| `cargo test -p greengate --test it ci_templates` | 23 passed, 0 failed |
| host `gofmt`, `bash -e` and `sh -e` | formatted 0, unformatted 1, unparsable 2; off `PATH` 127 (`bash` and `sh`) |

## Implementation review

- implementation-review: approve-with-changes; Outcome rows, status and `sh` run fixed here; 84k, 40 s.
- backend, platform, unix, lang:rust: approve, no findings; 65k, 57k, 46k, 42k; 81 s at most.

<!-- panel: repos=greengate reviewers=backend,lang:rust,platform,tui,unix body-sha=8717719e1bf8 -->
