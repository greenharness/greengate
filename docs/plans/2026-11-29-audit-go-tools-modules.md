---
status: active
branch: prog/follow-ups/f140-greengate-env-skips-tests
repos: [amont]
adrs: [ADR-0024]
plan-id: p-01M8JWGTQJGTD45JHF4ZAS7DQD
---
# audit-go audits tools modules

## Review panel

👉 **Decide:** none — approve if tools-only modules are audited with `govulncheck tool` and their findings stay dev-only.
📍 amont · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (all opus).
**Changed by review:** tool detection spelled out (never `toolchain`); tools-only findings dev-only, never blocking a tag; warning at the `if:` line with a next step.
**Verdicts:** round 1 4 approve-with-changes; round 2 3 approve, 1 approve-with-changes; 4 carried; words 730 → 936 (×1.28, fixes to wrong statements); remove 0, merge 0.
📄 Full reviews: [2026-11-29-audit-go-tools-modules.reviews.md](2026-11-29-audit-go-tools-modules.reviews.md)

## Picture

```
 go.sum dir   a package?   a tool in go.mod?   runs
 ----------   ----------   -----------------   ------------------------
 .            yes          -                   govulncheck ./...
 tools/       no           yes                 govulncheck tool  (new)
 other/       no           no                  govulncheck ./... (as now)
```

Each `go.sum` directory picks its govulncheck pattern; only the middle row changes.

## Goal

Ticket f140 (follow-ups programme). In the four operators and
cluster-vision, `pre-push-audit-go` ends "could not complete — the
dependency tree was NOT checked": each repository has a `tools/` module (a
`go.mod` whose only content is a `tool` directive and its requirements), and
`govulncheck ./...` there answers "no packages matched the provided
patterns". govulncheck audits such a module with the `tool` package
pattern (Go 1.24+): measured 2026-11-29, `govulncheck tool` in each of the
five `tools/` directories exits 0 with an answer. After this plan the gate
audits the tool packages there and completes.

The same ticket's other half, the drift warning "`pre-push-go-test` is
skipped in a job that inherits `env:` or `defaults:`", is a true positive:
every flagged step runs another command than the local gate (`-race`,
coverage, `make test-unit` / `test-integration` under envtest, `npm run
test:run`), so CI skips those steps on a laptop `go test ./...` signature
(ADR-0024's known exception, now visible). greengate keeps warning; the
warning's wording misled the t25 driver into reading that greengate skips
tests, so it now names who skips (the step's `if:`), what the step inherits
and from which line, at the step's own line.

## Non-goals

- Accepting an inherited `env:` or a `defaults: run: working-directory:` for
  a built-in test gate: an ADR-0024 design call, and no flagged step would
  pass anyway.
- Changing the six repositories' workflows (drop the `!contains(…)` `if:`
  on steps that run another command, or make them run the gate's command):
  a follow-up ticket, outside `repos = ["amont"]`.
- The blocking tree-gate check (`check_texts`): untouched.
- A module with neither a package nor a `tool` directive: unchanged (still
  `./...`, still reported as not checked).
- A module with both packages and a `tool` directive: still `./...` only,
  so its tools go unaudited (one run cannot tell shipped findings from tool
  findings); none of the five repositories has one.
- A release: f129 (greengate#566) is merged unreleased and must not ship
  before relais counts exit 4 as a pass (f167). A release is owed.

## Code review

- amont: backend, lang:rust, unix (tui left out: one reworded warning line, no new flag, no new output stream)

## Behaviour

- `pre-push-audit-go`, in each `go.sum` directory: when the module holds a
  package `./...` matches, it runs `govulncheck ./...` (unchanged). When it
  holds none but its `go.mod` declares a tool (a line whose first token,
  after leading blanks, is exactly `tool` followed by a blank or `(`:
  `tool <path>`, `tool (`, `tool(`; never `toolchain`, never `// tool`),
  it runs `govulncheck tool`. Otherwise unchanged.
- Tools do not ship, so a finding in a tools-only module is dev-only
  (ADR-0055): it warns and never blocks, on a branch or a `v*` tag, on one
  line naming the directory and the command,
  `audit-go: dev-only, … — not blocking: tools (govulncheck tool): GO-…`.
- The package walk is the one `go vet` / `go test` already use
  (`go_tools::has_go_package`, made `pub(super)`), shared, not copied.
- The #288 drift warning for an inherited `env:`/`defaults:` reads, at the
  gated step's `if:` line, naming the key the line holds (`env:` or
  `defaults:`):
  `` `pre-push-go-test` is skipped by this step's `if:`, but the step
  inherits `env:` from line 7 (move it onto the steps that need it, or drop
  the `if:`) — CI skips this step on a signature of a different command ``.
  Two flagged steps in one job give two lines at two `if:` lines, no longer
  two identical lines at the `env:` line.

## Phases

- [ ] Phase 1 — audit-go picks `tool` for a tools module; the inherited
  drift warning names the step's `if:` and the inherited key:
  `crates/greengate-runtime/src/hooks/audit.rs`,
  `crates/greengate-runtime/src/hooks/go_tools.rs`,
  `crates/greengate-runtime/src/hooks/tree_parity.rs`,
  `crates/greengate/tests/it/audit.rs`, `CHANGELOG.md`

## Decision log

- 2026-11-29 — audit tool packages with `govulncheck tool` rather than skip
  the directory, because it answers (measured in all five repositories) and
  a skip would leave the tools' dependencies unaudited.
- 2026-11-29 — a tools-only module's findings are dev-only and never block
  a `v*` tag, because tools do not ship and `go_run` audits what ships
  (ADR-0055: dev-only findings warn).
- 2026-11-29 — keep the env-inheritance warning, because each flagged step
  really runs another command (ADR-0024); only its wording changes.

## Verification

- Regression test: a repository with a root module holding a `.go` file and
  a `tools/` module with only a `tool` directive, govulncheck shimmed to
  fail on `./...` in `tools` and answer on `tool` → the gate completes, and
  the shim saw `tool` in `tools` and `./...` at the root → <result>
- Regression test: a shimmed finding in `tools` on a `v*` tag → exit 0, one
  dev-only line naming `tools (govulncheck tool)` → <result>
- Unit test: tool detection: `toolchain go1.x` only, `// tool x` → false;
  `tool x`, a `tool (` block, `tool(` → true → <result>
- Unit test: one job inheriting `env:` with two gated steps → two warnings,
  one at each step's `if:` line, naming `env:` and line 4; the same with a
  job-level `defaults:` naming `defaults:` → <result>
- Piloted run: the branch binary (`target/debug/greengate`, never
  installed) runs `pre-push-audit-go` in the five repositories → no
  "could not complete" (5 → 0); `govulncheck tool` took 2–4 s by hand
  there, far under `greengate.timeout` → <result>
- Piloted run: the branch binary's pre-commit warning in cluster-vision
  prints two lines at two `if:` lines → <result>

## Outcome

<!-- panel: repos=amont reviewers=backend,lang:rust,tui,unix body-sha=84e0590eaad1 -->
