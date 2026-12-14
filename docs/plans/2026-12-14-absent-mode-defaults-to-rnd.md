---
status: active
plan-id: p-01M9SQ4MC8H2YEN8ZGPVVJ5JFB
canonical: https://github.com/fredericrous/decisions/blob/main/docs/plans/2026-12-14-absent-mode-defaults-to-rnd.md
canonical-plan-id: p-01M9SQ4MC8H2YEN8ZGPVVJ5JFB
branch: prog/follow-ups/rnd-default-mode
phases: [2]
repos: [greengate]
adrs: [ADR-0111]
---
# An absent mode is rnd (pointer)

The plan lives in the decisions repository, which owns ADR-0111
(`ci.project-mode`). This repository carries **Phase 2**: the greengate
runtime and CI snippets (`crates/greengate-runtime/src/project_mode.rs`,
`manifest.rs`, `dispatch.rs`, `templates/ci-snippets/`). The release waits
for Phase 3 (consumers) and Phase 4b (every repository declares a mode).

## Code review

- greengate: backend, lang:rust, unix, tui, architect
