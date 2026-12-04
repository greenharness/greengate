---
status: done
branch: prog/follow-ups/f24-rustdoc-private-links
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f24-rustdoc-private-links
plan-id: p-01M90R2ZG7HCXK2SBX79F2GZQH
---
# f24: greenharness-slots docs build clean, gated in CI

## Review panel
👉 **Decide:** none — approve if fixing the 3 links and gating the two shared crates' rustdoc in CI and `make lint` closes f24.
📍 greengate · 3 phases · next: Phase 1. Panel: architect, backend, lang:rust, po, tui, unix (sonnet), codex.
**Changed by review:** the stale comment is in `ci.yaml`, not `Makefile`; exact Make line with a header; gate scope and follow-up done condition.
**Verdicts:** round 1 6 approve-with-changes; round 2 3 approve, 3 approve-with-changes; codex approve-with-changes; 5 carried into implementation; words 463 → 590 (×1.27, mostly a wrong-statement fix); remove 0, merge 1.
📄 Full reviews: [reviews](2026-12-04-rustdoc-private-links.reviews.md)

## Picture

```
 cargo doc -D warnings -p greenharness-slots -p greenharness-quiet
        |                                  |
   CI rust job step                    make lint
        |                                  |
        +---- red on a private or broken intra-doc link
```

The picture shows the one gate added: the same doc build in CI and in
`make lint`, failing on a link rustdoc cannot resolve publicly.

## Context

Ticket `docs/programmes/follow-ups/f24-rustdoc-private-links.md`: `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots` fails, so no plan can gate on it. On origin/main at cd64c6d9 it fails with 3 errors, not the 29 the ticket counted on 2026-11-28 (the crate's docs moved since; `greengate-runtime` alone now shows 28):

- `src/marker.rs:74`, `Refusal::Bare` links the private `LEASE_WRITER_SINCE`;
- `src/lib.rs:1480`, `record_wait_named` links the private `occupancy`;
- `src/lib.rs:1545`, `journal_path` links the private `journal_path_in`.

`greenharness-quiet` already documents clean under `-D warnings`.

## Goal

The two shared crates document clean under `-D warnings`, and CI keeps them so. The gate covers only these two crates; `greengate-runtime` and `greengate` join it once the follow-up makes them clean. All three phases land in one PR, Phase 3 committed last.

## Phases

### Phase 1: the links

Files: `crates/greenharness-slots/src/marker.rs`, `crates/greenharness-slots/src/lib.rs`.

Each target is private and has no public equivalent, so the brackets go and the backticks stay (the name still reads as code, rustdoc links nothing).

### Phase 2: the gate

Files: `.github/workflows/ci.yaml`, `Makefile`.

Gate it right after clippy in both files. CI's `rust` job gets a step named `rustdoc (shared crates)`, `cargo doc --no-deps -p greenharness-slots -p greenharness-quiet` with `RUSTDOCFLAGS: -D warnings` in that step's own `env:`. `make lint` gets `@echo "rustdoc -D warnings: slots, quiet"` then `@RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots -p greenharness-quiet`. The `ci.yaml:282-288` comment stops saying "EXACTLY these three" and says `make lint` mirrors the job's steps, the doc step included; the `Makefile:75` "same order, same flags" claim stays true, and both comments say the crate list must match. The PR's `rust` job runs: ci-rust's declared inputs include `crates`, `Makefile` and `.github`.

### Phase 3: the ticket

Files: `docs/programmes/follow-ups/f24-rustdoc-private-links.md`.

Close the ticket in `docs/programmes/follow-ups/f24-rustdoc-private-links.md`: Resolution, `status = "closed"`, `gist:` line. File one inbox follow-up: `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greengate-runtime -p greengate` fails, 28 and 2 errors (private links, `[0]`-style unresolved links, unclosed HTML tags); done when `cargo doc --no-deps --workspace` passes under `-D warnings` and the CI step widens to the workspace.

## Non-goals

- `greengate-runtime` and the `greengate` binary crate: many sibling tickets in this drive edit runtime files, and a doc diff over ~17 of them would collide; a follow-up ticket takes them.
- `--document-private-items`: these crates publish their public API; a private item is not part of it.
- A release: docs and CI only.

## Verification

| Check | Input | Expected |
|---|---|---|
| slots clean | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots -p greenharness-quiet` | exit 0, no warning |
| make lint carries it | `make lint` | exit 0, and its `rustdoc -D warnings: slots, quiet` header shows |
| regression shows | a bracketed private link put back in `marker.rs` temporarily, the same command with `2>/dev/null` | exit non-zero, empty stdout; on stderr `links to private item` naming `marker.rs:<line>`; then reverted; command, exit and error line recorded in the PR body |
| CI | the PR's `rust` job | the job ran (not skipped by `rust_covered`) and `rustdoc (shared crates)` is green |

## Verification record (2026-12-04, before the push)

| Check | Input | Expected | Actual |
|---|---|---|---|
| slots clean | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p greenharness-slots -p greenharness-quiet` | exit 0 | exit 0, no warning (3 errors on main) |
| make lint carries it | `make lint` | exit 0, header shows | exit 0; line 8 of output `rustdoc -D warnings: slots, quiet` |
| regression shows | `[`LEASE_WRITER_SINCE`]` put back in `marker.rs`, `>out 2>err` | non-zero, empty stdout, stderr names it | exit 101; stdout 0 bytes; stderr `public documentation for `Bare` links to private item `LEASE_WRITER_SINCE`` at `marker.rs:75:70`; reverted |
| follow-up measured | `cargo doc --no-deps -p greengate-fleet` with `-D warnings` | a count | 1 error (runtime 28, greengate 2); inbox line filed |

Carried from review: the regression run captured stderr to a file (backend, rust, tui round 2); `Refusal::Bare` and `journal_path` read without their private targets (codex); the follow-up names `greengate-fleet` (codex).

## Implementation review

- implementation-review (opus): round 1 approve-with-changes, 2 low; fixed: CI comment names greengate-fleet; deliberate: Phase 1 prose superseded by codex's carried finding. Delta approve (52k+14k, 37+8 s).
- lang:rust (sonnet): round 1 approve-with-changes, 2 low; fixed: `Bare` says 0.96 like the constant; deliberate: released versions never move, public doc cannot link the private one. Delta approve (30k+12k, 11+4 s).

## Code review

- greengate: lang:rust (backend, unix, tui, architect left out: doc comments and one CI step; no behaviour, output or contract change)

<!-- panel: repos=greengate adds= reviewers=architect,backend,lang:rust,po,tui,unix,codex body-sha=36ed4472ae44 -->
