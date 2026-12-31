---
status: done
branch: prog/follow-ups/f457-greengate-all-files-mode-lists-cwd-only
repos: [greengate]
adrs: []
ticket: decisions:follow-ups/f457-greengate-all-files-mode-lists-cwd-only
plan-id: p-01MB5Z2MSDQ97CTTGE8Y1WHB4J
---
# --all-files lists the whole repository

## Review panel

📍 greengate · 1 phase · 439 words · next: Phase 1, implement. Panel: backend, lang:rust, lang:typescript, tui, unix (sonnet-5-6).
**Verdicts:** 3 approve, 2 approve-with-changes; 5 carried; words 263 → 439 (×1.67).
👉 **Decide:** none — approve if `--all-files` should list the whole repository from any directory.
**Changed by review:** `tracked_files` and the `run-tests-js` list join the fix; `-z` goes after `ls-files` in a new helper; tests for the env variable and the stamp.

## Picture

```
amont run --all-files, cwd = pkg/
before: git ls-files            -> pkg/*            (a fraction of the tree)
after:  tracked_paths()         -> every tracked path, repo-relative
```

The picture shows that the file list no longer depends on the current directory.

## Goal

`amont run --all-files` run from a subdirectory checks the same files as from
the root. `dispatch::enter_all_files_mode` runs a bare `git ls-files`, which
lists only the current directory's files; `tracked_paths` (greengate#786) lists
the whole repository with `git ls-files --full-name -- :/`.

## Decision (decided-by: agent, ADR-0080)

Yes: `enter_all_files_mode` uses `crate::tracked_paths()`. It is the one
definition of "every tracked path, repo-relative, `-z`"; a second spelling is
how the cwd-only bug survived. No new ADR: this restores the documented
meaning of `--all-files`.

## Non-goals

- Other `ls-files` callers (except `tracked_files` and the `run-tests-js` package list), the staged mode, any flag or output change.
- A failed `ls-files` yielding an empty set without a warning (pre-existing): filed as a follow-up.

## Code review

- greengate: backend, lang:rust, unix (tui left out: no output change)

## Phases

- [x] Phase 1 — `crates/greengate-runtime/src/dispatch.rs`: `enter_all_files_mode` calls `tracked_paths()`; `tracked_paths` calls a new `Option`-returning helper in `crates/greengate-runtime/src/git.rs` that runs `git --no-literal-pathspecs ls-files -z --full-name -- :/` (not through `stdout_paths`, which would put `-z` before `ls-files`), so an inherited `GIT_LITERAL_PATHSPECS=1` cannot empty the list; `crates/greengate-runtime/src/hooks/common.rs`: `tracked_files()` (opt-in scopes) calls the same helper, still `None` when git fails; `crates/greengate-runtime/src/hooks/run_tests.rs`: the `run-tests-js` package list calls the same helper, still `Unavailable` when git fails; remove the stale passage in `tracked_paths`'s doc in `lib.rs` (from "Cosmetic here" to the end); a test in `crates/greengate/tests/it/run_mode.rs` that commits a broken `tsconfig.json` at the root plus a good `pkg/jsconfig.json` (JSONC, parsed without `node`), runs `amont run --all-files` from `pkg/` and expects it to fail naming `tsconfig.json` and not `jsconfig.json` (without the change only `jsconfig.json` is listed and is reported invalid, looked up at the root); a test that a check gated on a root marker still runs from `pkg/`; the `tsconfig.json` test repeated with `GIT_LITERAL_PATHSPECS=1` set on the `amont` command, with the same expected failure (the root `tsconfig.json` must be invalid JSONC, e.g. `{ "a": }`); a `changes/` fragment.

## Verification

- The new test fails on the old `dispatch.rs` and passes on the new one
  (`cargo test -p greengate --test it run_mode`).
- `all_files_sees_what_is_not_staged` and the audit subdirectory test still pass.

- A root-marker-gated check runs from `pkg/` under `--all-files`.
- A blocking pre-commit gate whose only matching file is a broken one at the root: `amont run --stamp` from `pkg/` exits non-zero and writes no stamp.

## Implementation review

- implementation-review: round 1 rework (outcome count, stamp test, no piloted run, status) fixed; the Delta approve-with-changes asked to rename `r` to `repo` in four new functions: done. Confirming Delta: approve-with-changes, one comment still says `r` for the renamed parameter (`deliberate: wording, after the Delta`).
- backend: approve-with-changes, run-tests-js and stamp tests added; Delta approve. lang:rust: approve-with-changes (`pub(crate)`, marker test) fixed; Delta approve. unix: approve.

## Outcome

Observed before the push, on the final tree:

- Piloted: a repository with a broken root `tsconfig.json` and a good `pkg/jsconfig.json`; `greengate run --all-files` from `pkg/` printed `Invalid JSONC: tsconfig.json` and exited 1.
- `cargo test -p greengate --test it -- run_mode run_tests_js a_tag_audit_run_from_a_subdirectory` passes. With `hooks/common.rs` and `hooks/run_tests.rs` reverted to a bare `ls-files`, `a_root_marker_gate_runs_from_a_subdirectory` and `the_gate_finds_the_root_package_from_a_subdirectory` fail. With all of `greengate-runtime/src` reverted, the two `all_files_from_a_subdirectory_*` tests also fail.
- `cargo test -p greengate-runtime` passes.
- `--stamp` from `pkg/` with a failing root-marker gate exits 1 and names the gate (a failing gate writes no stamp: `a_failing_gate_is_not_stamped`).

## 🧑 Your steps

Your steps: none.

## Full reviews (reference)

Round 1: backend, lang:rust, tui, unix approve-with-changes (second cwd-only list in `tracked_files`, wrong baseline claim, `GIT_LITERAL_PATHSPECS`, stale doc). Round 2 and the final delta: backend, lang:rust approve-with-changes; lang:typescript, tui, unix approve. Carried into implementation: a test for the `run-tests-js` list and for `--stamp` from a subdirectory, and rewording the `stdout_paths` sentence in the doc. codex: not installed.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,lang:typescript,tui,unix body-sha=2457ceb6ab6a -->
