---
status: done
branch: prog/follow-ups/fast-ocean-tag-line-failed-lookup-is-unreadable
repos: [greengate]
ticket: greengate:follow-ups/fast-ocean-tag-line-failed-lookup-is-unreadable
plan-id: p-01MAGQVMQDSPP5PESABQJ6VG58
---
# A failed tag-line lookup refuses as Unreadable

## Review panel

👉 **Decide:** none — approve if a lookup git does not answer should refuse a tag.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6), codex.
**Changed by review:** git-shim tests that fail without the change; a retry command; `unix` profile.
**Verdicts:** round 2: 3 approve, 1 approve-with-changes; codex approve-with-changes; 3 carried; words 473 → 617 (×1.30, fixes to unverifiable checks).

## Picture

```
land --tag v<x>
  rev-parse -q <remote>/<line>
    exit 0       -> read history -> On | Off | Unreadable
    exit 1       -> default line: pass
                    releaseBranch: refused, not a known ref
    other, hang  -> Unreadable: refused   (was: pass)
```

Only the last row changes what is refused: a lookup with no answer.

## Goal

`greengate land --tag v<x>` refuses when the lookup of the release line's ref fails (error or timeout), instead of passing the tag unchecked. A missing remote ref still passes on the default line. A test reaches the `TagLine::Unreadable` refusal.

## Non-goals

- The other reads in `refuse_off_line` (`greengate.releaseBranch`, the tag's `^{commit}`).
- The base lookup of a branch land: `find_base` answers as before there.
- A ref git itself reports as missing (exit 1), a broken loose ref included: it stays "no such ref".

## Code review

- greengate: backend, lang:rust, unix (tui left out: the only output changed is one refusal)

## Phases

- [x] Phase 1 — the lookup says why it found nothing: `crates/greengate-runtime/src/land_base.rs`, `crates/greengate-runtime/src/land.rs`, `crates/greengate/tests/it/land_detach.rs`, `docs/configuration.md`, `changes/fast-ocean-tag-line-lookup.md`.
   1. `land_base.rs`: a three-way answer for `rev-parse --verify -q <ref>` from `Ran`: `Exited(0)` found, `Exited(1)` missing, anything else (another code, `TimedOut`, `Failed`) unanswered.
   2. `find_base` becomes a wrapper over `search_base(remote, deadline) -> (Option<Base>, Option<&'static str>)`, the second value being the name of the first candidate ref whose lookup (`rev-parse`, or `symbolic-ref` on `HEAD` exiting other than 0 or 1) went unanswered. It keeps trying later candidates, so a branch land behaves as before.
   3. `tag_line` calls `tag_line_until(remote, branch, commit, deadline)`. An unanswered candidate gives `(remote/<name>, Unreadable)`, also when a later candidate exists, since the default line is then unknown. A missing ref gives `None`.
   4. `land.rs` `refuse_off_line`: drop the separate `releaseBranch` pre-check. `None` with a configured branch refuses "not a known ref" (same words), `None` without one passes. The Unreadable refusal reads "could not read {line} to place {name} (git failed or did not answer in 10s)"; its next commands are `git log --first-parent {line}` (shows git's error) then `greengate land --tag {name}` (retry).
   5. Tests, every new one with `tag_line` in its name. Unit (`land_base.rs`): `Exited(0)` found, `Exited(1)` missing, `Exited(128)`, `TimedOut` and `Failed` unanswered; `tag_line_until` with an expired deadline returns `Unreadable` for the default line and for a named branch. Integration (`land_detach.rs`), two cases. The change itself (unix): a `git` shim on `PATH` (as `parking_shim`) exits 128 for `rev-parse --verify -q refs/remotes/origin/*` and execs the real git otherwise; `--tag` on an off-line tag exits 1 with "could not read origin/HEAD to place v1.2.3" and both next commands, and the remote has no such tag (the unchanged code pushes it). Coverage of the history read: `refs/remotes/origin/main` holding an absent object id exits 1 with "could not read origin/main to place v1.2.3" (refused before the change too).
   6. `docs/configuration.md`: a lookup that errors or times out is refused. A `changes/` fragment says the same.

## Verification

| Check | Expected | Observed |
| --- | --- | --- |
| `cargo test -p greengate-runtime tag_line` | the new unit tests run and pass | the 4 new tests pass (5 match the filter), exit 0 |
| `cargo test -p greengate --test it land_detach` | the two new cases and the existing tag tests pass | 26 passed, 0 failed; five new cases, not two |
| the shim case with the phase's source change reverted | fails: the tag is pushed | not run as a test: the same shim scenario on a binary built from `origin/main` pushes the tag, exit 0 |
| `cargo clippy --all-targets` | clean | exit 0 on `greengate-runtime` and `greengate`, all targets and features; the commit gate then ran the workspace clippy, passed |
| built binary `land --tag` in a scratch clone, the failing `git` shim first on `PATH` | exit 1, "could not read", no tag on the remote | exit 1, "could not read origin/HEAD to place v1.2.3 (git failed or did not answer in 10s)", no tag on the remote; `--json` prints only the object; with no remote ref the tag lands, exit 0 |

## Decision log

- Review: one fixed cause text rather than carrying the exit code into `Unreadable` (decided-by: agent, ADR-0080).
- Implementation: three more integration cases than planned (only the `HEAD` lookup fails, only `symbolic-ref` fails, a `releaseBranch` lookup fails), from the panel's carried findings.

## Implementation review

- implementation-review: approve-with-changes (95k, 46 s); Delta approve-with-changes (40k, 21 s): plan closed here, window comment fixed.
- lang:rust: approve-with-changes (53k, 32 s), one window constant and a plain candidate name; Delta approve (13k, 6 s).
- backend: approve (64k, 55 s). unix: approve (51k, 44 s).
- After the comment fix (21k, 17 s) and after a rebase that left the branch patch unchanged (70k, 21 s): every seat approve.

## Full reviews (reference)

📄 [Full reviews](2026-12-23-tag-line-failed-lookup-unreadable.reviews.md)

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=2ef749641e68 -->
