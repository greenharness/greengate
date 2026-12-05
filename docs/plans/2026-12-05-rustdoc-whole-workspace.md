---
status: done
branch: prog/follow-ups/f45-rustdoc-whole-workspace
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f45-rustdoc-whole-workspace
plan-id: p-01M92R4FVD4Q09TRNNHY0SRE7A
---
# f45: cargo doc -D warnings passes on the whole workspace

## Review panel
👉 **Decide:** none — approve if widening rustdoc's `-D warnings` gate to the workspace closes f45.
📍 greengate · 3 phases · next: Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet).
**Changed by review:** Phase 1 file list, same-PR rule, Windows-cfg non-goal, a gate-bites check.
**Verdicts:** round 1 4 approve-with-changes, 1 approve; round 2 backend approve-with-changes; 3 carried (exact check commands, merge Phase 3 into the PR, code-review omissions); words 320 → 412 (×1.29, verification fixes); remove 0, merge 1.

## Picture

```
 cargo doc --no-deps --workspace  (RUSTDOCFLAGS=-D warnings)
        |                         |
   CI rust job step           make lint
        +--- red on any broken or private doc link, any crate
```

The one gate, now over every crate instead of two.

## Context

Ticket `docs/programmes/follow-ups/f45-rustdoc-whole-workspace.md`. f24 gated rustdoc on slots and quiet only. `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --keep-going` on origin/main at 74b55293 reports errors in `greengate-runtime` (private links, `[0]`-style unresolved links, unclosed HTML tags), `greengate` (two `argv[..]` links) and `greengate-fleet` (`line` is both a function and a macro; unresolved `finish`).

## Goal

The whole workspace documents clean under `-D warnings`, and CI's `rust` job and `make lint` gate it.

## Phases

- Phase 1, doc comments: `crates/greengate-runtime/src/cluster.rs`, `crates/greengate-runtime/src/gate_stamp.rs`, `crates/greengate-runtime/src/manifest.rs`, `crates/greengate-runtime/src/proctree.rs`, `crates/greengate/src/main.rs`, `crates/greengate-fleet/src/progress.rs` and every other file in `git diff --stat` under `crates/`. Comment text only: a link to a private item loses its brackets and keeps its backticks; `[0]`, `[19]` and `argv[0]` index text is escaped or put in a code span; pseudo-HTML (`<path>`) goes in a code span; `[`line`]` becomes `[`line()`]`; `[`bin!`]` links `crate::bin!`.
- Phase 2, the gate (same PR as Phase 1, never before it, or `main` goes red): `.github/workflows/ci.yaml`, `Makefile`. The CI step becomes `rustdoc (workspace)` running `cargo doc --no-deps --workspace` with `RUSTDOCFLAGS: -D warnings`; `make lint` runs the same line under the header `rustdoc -D warnings: workspace`; the stale "not clean yet" comment goes.
- Phase 3, the ticket: `docs/programmes/follow-ups/f45-rustdoc-whole-workspace.md` is closed with Resolution, `status = "closed"` and a `gist:` line.

## Non-goals

- `--document-private-items`.
- Windows-only cfg: the gate runs on ubuntu-latest, so docs under `#[cfg(windows)]` are not checked.
- Any code change; a release.

## Verification

| Check | Input | Expected |
|---|---|---|
| clean | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace` | exit 0 |
| lint | `make lint` | exit 0, header `rustdoc -D warnings: workspace` shows |
| CI | the PR's `rust` job | green with `rustdoc (workspace)` |
| gate bites | a broken `[`nope`]` link put in a doc comment in `crates/greengate-runtime/src/cluster.rs`, then `make lint`; reverted | non-zero exit |
| comment-only | `git diff -U0 -- crates`, minus `//!` and `///` lines | nothing left |

Each check runs unpiped and its exit status is read directly. The gate sets `RUSTDOCFLAGS` itself, replacing any caller value, in CI and in `make lint`.

## Code review

- greengate: backend, lang:rust, platform, unix, tui


Your steps: none.

## Verification record (2026-12-05, before the push)

- clean: `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace` → exit 0, no collision warning.
- gate bites: `[`nope`]` added at `cluster.rs:19` → `cargo doc` exit 101; `make lint` exit 2, `rustdoc -D warnings: workspace` header shown, rustdoc error printed; reverted.
- comment-only: `git diff -U0 -- crates`, minus `//!` and `///` lines → no output.
- lint, full green: its other steps (fmt, clippy) passed in the commit gate; CI's `rust` job is the remaining check, read from the PR.

## Implementation review

- implementation-review: approve-with-changes; 2 findings fixed (`finish` link kept, Resolution states `make lint` exit); delta approve (both fixed).
- backend, lang:rust, platform, unix, tui: approve; findings low, none needed (Windows cfg is a Non-goal).

<!-- panel: repos=greengate reviewers=backend,lang:rust,platform,tui,unix body-sha=6da1192f7b22 -->
