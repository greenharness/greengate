---
status: done
branch: feat/test-selected
repos: [amont]
adrs: [ADR-0094, ADR-0009, ADR-0010, ADR-0087]
ticket: decisions:project-modes/t12-build-maintenance
plan-id: p-01M8W6YDZH79W54JHEX06BV4ZN
---
# Build the Maintenance project mode

## Review panel

👉 **Decide:** none — approve if a declared `test-selected` gate, not the mode alone, is what narrows a repository's tests.
📍 amont · 3 phases, then the switch plan · 1 release · next: Phase 1. Panel: architect, backend, rust, po, tui, unix (sonnet).
**Changed by review:** exit codes 0–4 with 3 for "answer needed"; request capped, escapes copy-pasteable; answer read from the source worktree, tested.
**Verdicts:** round 1: 6 approve-with-changes; round 2: 5 approve-with-changes, backend approve on the final body; 4 carried; words 2376 → 2830 (×1.19); remove 1, merge 0.
📄 Full reviews: [2026-12-02-build-the-maintenance-project-mode.reviews.md](2026-12-02-build-the-maintenance-project-mode.reviews.md)

## Picture

```
 git commit (pre-commit); git push (twin, unstamped commits only)
        |
        v
 test-selected (declared, heavy, block)
        |  inputs: GREENGATE_FILES; index (commit) or
        |  GREENGATE_PUSHED_COMMIT (push); GREENGATE_WORKTREE
        v
 selector: rust = cargo metadata -> nextest filters
           vitest = vitest related
        |
        +-- root build file changed --> full suite (the `--` command)
        +-- every change mapped ------> run the selection
        +-- something unmapped
              |
              v
   .greengate/test-selection.md, line 1 `tree <gated tree sha>`?
      no or stale --> refuse with the markdown request (exit 3)
      yes ----------> run selection + answer ids (add-only)
        |
        v
 pass, stamped `test-selected` (own name, own identity);
 full test gates dropped as a skip, never paired: CI's full
 PR suite still runs (ci.subset-signs-its-own-name)
```

The picture shows one gate run: where its inputs come from, the three
outcomes of the selector, and the answer file that unblocks a change the
selector cannot map.

## Goal

ADR-0094's Maintenance half, in greengate: a `greengate test-selected`
gate that runs only the tests covering a change, with a code-based selector
for Rust (module path, nextest) and vitest (related files), and asks the
pushing agent back in text when it cannot map a change. In `maintenance` a
repository that declares the gate stops running its full test gate locally;
CI still runs the full suite on every pull request. amont's own switch is a
separate plan once this is released.

## Non-goals

- The `set mode` key, its parser and the `rnd` drop: t09 owns them
  (`feat/set-mode-rnd`). Phase 2 builds on t09's `ProjectMode` and its
  "mode" skip source after t09 merges, and adds no second skip source.
- Python and Go selectors. They have none (t02); a Maintenance repository of
  those stacks keeps its full test gate. `test-selected` refuses any stack
  but `rust` and `vitest`.
- A per-test coverage map (rejected in t02), and selecting the unit tests of
  reverse dependencies: a crate's change selects its own unit tests by module
  path only, as t02 decided.
- CI templates: Maintenance CI is today's CI (full suite on every PR).
- amont's switch: its own plan after Phase 3, as the ticket asks.
- `host_slots.rs` and the slot journal (t13): the gate is made Heavy by the
  `heavy` marker of its declaration, not by the HEAVY list.

## Code review

- amont: backend, lang:rust, unix, architect (tui left out: no interactive screen; the request is plain text checked under Verification)

## Behaviour

**The declaration.** Nothing narrows until a repository declares the gate in
its trusted manifest, for example amont's switch:

```
pre-commit  test-selected  <scope>  block  heavy greengate test-selected rust -- cargo test --locked
pre-push    test-selected  <scope>  block  heavy greengate test-selected rust -- cargo test --locked
```

plus the root files the built-in's `RUST_PATHS` names (`Cargo.toml`,
`Cargo.lock`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, …),
listed in the scope column: the switch plan writes the exact column. The
scope is at least the dropped built-in's `RUST_PATHS`, so the switch never
narrows what triggers tests, and it reaches every file inside a member, so
the "inside a member, not a module" rule below can fire. The scope grammar
has no `crates/**` (a directory token needs an extension, `is_dir_token`),
so the column lists the extensions tracked under `crates/` (`.rs`, `.toml`,
`.txt`, `.json`, `.md`, `.sha256`, `.1`) beside the root names.
The pre-push line is the commit line's twin: it defers to the commit stamps
(`pair_verdict`, as `cargo-test` does today) and runs only for a commit that
has none (`--no-verify`, a deferral).

**`greengate test-selected <rust|vitest> [--full] [-- <full-suite command>]`.**

- *Inputs.* The change set is `$GREENGATE_FILES`. The gated tree is
  derived by the subcommand itself, so no other declared gate pays a spawn
  (`tests/it/spawn_budget.rs`): at pre-commit `git write-tree` on the
  `$GREENGATE_INDEX_FILE` greengate already sets, at pre-push
  `<$GREENGATE_PUSHED_COMMIT>^{tree}`. The answer is read under
  `$GREENGATE_WORKTREE`. `External::execute` sets these two new variables
  from values it already holds, no spawn: the pushed tip's oid at pre-push,
  and the rehearsal's source worktree inside a snapshot, else the repository
  root. A path containing a newline is cannot-map under a hook; files reach
  vitest as argv entries, never through a shell. Run by hand
  outside a hook, the change set is the staged files against `HEAD` (read with `-z`), the tree
  `git write-tree`, the worktree the repository root. Under a hook, an empty
  or unset `$GREENGATE_FILES` (it is emptied past 100 KB) is cannot-map,
  never "nothing changed", and the refusal says why (change list over
  100 KB or unset) and gives the full-suite command.
- *Rust selector*, from `cargo metadata --no-deps --format-version 1`, per
  changed path:
  - `Cargo.lock`, the root `Cargo.toml`, `rust-toolchain(.toml)`,
    `.cargo/config(.toml)`, any `build.rs`, any member's `Cargo.toml`, any
    file of a proc-macro crate: **full suite**, no ask-back;
  - `<member>/src/a/b.rs` or `src/a/b/mod.rs`: the member's unit tests under
    `a::b::`, as `package(=<pkg>) and (kind(lib) or kind(bin)) and test(/^a::b::/)`;
    `src/lib.rs`, `src/main.rs` and `src/bin/**`: all the member's unit tests;
  - `<member>/tests/<t>.rs` or `tests/<t>/**`: that integration test binary
    whole (`binary_id(=<pkg>::<t>)`): a test file selects itself;
  - **cannot map**: a `src/` change in a member that has integration tests,
    or that a member with integration tests depends on (path dependencies,
    transitively): "integration tests in `<member>/tests` may reach it"; any
    other file inside a member (benches, fixtures, `include_str!` data, a
    non-`.rs` file under `src/`); any file outside every member, except
    `*.md`, which is ignored.
- *vitest selector*: `vitest related --run --reporter=json` over the changed
  JS/TS files (`node_modules/.bin/vitest`, else `npx vitest`).
  `package.json`, a lockfile, `vitest.config.*`, `vite.config.*` and
  `tsconfig*.json` force the full suite. A run that ran no test file while a
  JS/TS file changed is cannot-map (t02: vitest's silent empty selection).
  Known gap, recorded: a change of two files where only one maps is not
  detected per file.
- *The answer*, `.greengate/test-selection.md` under the worktree, never
  committed (greengate writes `.greengate/.gitignore` with `*` the first time
  it writes the request). Both files are written to a temporary file in
  `.greengate/` and renamed, so an interrupted gate leaves no half request. First line `tree <full sha>`; it must equal the
  gated tree, else it is stale and ignored; the request then says "answer is for tree X,
  gated tree is Y", and an unknown id names `cargo nextest list`. Then one id per line (a leading
  `- ` and backticks are stripped; blank lines, `#` headings and `<!-- -->`
  are skipped), or the single word `none` for "nothing to add". Rust ids are
  what `cargo nextest list` prints: `<binary-id>` (a whole binary),
  `<binary-id> <test>` (one test), `<binary-id> <module>::` (a module).
  vitest ids are test file paths. Each id must match at least one test (a
  workspace `cargo nextest list`, matched in-process; for vitest, a file
  that exists), else the
  gate refuses naming it. The filter is built from the matched `cargo nextest list` entries, escaped, never from the raw answer text. An answer with the right tree but no id and no
  `none` refuses: half-written is not an answer.
- *The run.* The union of the selection and the answer:
  `cargo nextest run --locked --no-tests=pass -E '<f1> or <f2> …'`, or
  `vitest related --run <files>` then `vitest run <answer files>`. Nothing
  selected and nothing unmapped (only `*.md`): pass, saying "no test covers
  this change". The exit code decides. Every run prints one stderr line: `test-selected: <mode> selected=<n> answered=<m> unmapped=<k> <secs>s`, the production signal of the ask-back and full-fallback rate.
- *The request* when an answer is needed and missing or stale: exit 3, on
  stderr and written to `.greengate/test-selection-request.md`, every line at
  most 80 columns, in the dispatch.rs refusal shape:

  ```
  greengate: test-selected: the selector could not map 1 file on <short>.
  # Test selection needed
  tree <full sha>
  ## Changed (N files)
  crates/greengate-runtime/src/dispatch.rs   +12 -3
  ## Selected by the tool
  greengate-runtime: unit tests under dispatch::
  ## Could not map
  crates/greengate-runtime/src/dispatch.rs: integration tests in
    crates/greengate/tests may reach it
  ## Answer
  Write .greengate/test-selection.md: first line `tree <full sha>`, then
  one test id per line as `cargo nextest list` prints it, or `none`.
  greengate runs the tool's tests plus yours; an answer never removes one.
  Or run the whole suite: GREENGATE_SELECTION=full git commit ...
  (git push ... at pre-push), or git config greengate.selection full
  (undo: git config --unset greengate.selection).
  ```

  `## Changed` lists at most 20 files, then "... and N more, see
  .greengate/test-selection-request.md"; `## Answer` stays last.
  The +/- column is filled at pre-commit (`git diff --cached --numstat`
  against `HEAD` on the committed index); at pre-push the files are listed
  alone.
- *Precedence, stated once:* `--full` beats `GREENGATE_SELECTION`, which beats
  `git config greengate.selection`, which beats the default (select). Only
  `full` is recognised; any other non-empty value is a usage error (exit 2),
  and a full escape with no `--` command is exit 2.
- *`--full`*, `GREENGATE_SELECTION=full`, or `git config greengate.selection
  full` runs the full-suite command after `--` instead, with no selection and
  no ask-back; without a `--` command `--full` is a usage error (exit 2).
  `amont land` reaches the gate through `rehearse`: the git config key is the
  escape that survives it, and Verification proves both escapes. A full run
  chosen by git config says so on every run (`test-selected: full suite,
  greengate.selection is full`): the key is sticky, and a silent full suite
  would hide that selection is off.
- *Exit codes*, documented in `docs/custom-checks.md` and tested: 0 pass,
  1 selected tests failed, 2 usage, 3 an answer is needed (request written,
  or the answer is stale, empty or names an unknown id), 4 a tool is missing.
  Every greengate line goes to stderr, stdout carries only the test
  runner's; a closed pipe is not a panic. stdin is never read and the child
  gets `Stdio::null()`.
- *Missing tool.* No `cargo-nextest` (or no vitest): exit 4 naming the
  exact install command (`cargo install cargo-nextest --locked`; for vitest
  `npm i -D vitest`) and the `full` escape. No silent fallback.

**The stamp.** A pass is the declaration's own pass: stamped and attested as
`test-selected` (its id and identity, ADR-0010), never as `cargo-test`.

**Phase 2, in `maintenance`** (the key absent or `set mode maintenance`,
t09's `ProjectMode`): when the trusted manifest declares a `test-selected`
line that blocks and is not skipped (judged from `hook.skip` and the
policy skips directly, never through `configured_skips`, which the drop
feeds; the predicate lives in `project_mode.rs` beside the test-gate list, one function shared with t09's rnd drop), the full test gates of its stack are
dropped through t09's "mode" skip source: `rust` drops `cargo-test` (the
built-in `pre-push-cargo-test` and a declared `cargo-test` at either
stage), `vitest` drops `run-tests-js`. The stage says once
`ui::warning_sign()` then `N checks replaced by test-selected: <ids>`. Dropped as a skip, never
paired: a skip leaves them out of `passed`, so the attestation never names
`cargo-test` and CI's full PR suite never skips (`ci.attested-skip`).
`test-selected` joins ProjectMode's test-gate list, so `rnd` drops it too.
The generated AGENTS.md block gains one paragraph when the gate is declared:
a commit or push may be refused with a test-selection request, and how to
answer it. Without the declaration, `maintenance` runs the full suite as
today.

## Phases

- [x] Phase 1 — the `test-selected` command and its inputs, inert until
  declared, the same PR as Phase 2: `crates/greengate-runtime/src/test_select.rs`,
  `crates/greengate-runtime/src/test_select/rust.rs`,
  `crates/greengate-runtime/src/test_select/vitest.rs`,
  `crates/greengate-runtime/src/test_select/answer.rs`,
  `crates/greengate-runtime/src/lib.rs`,
  `crates/greengate-runtime/src/manifest.rs` (`GREENGATE_PUSHED_COMMIT`,
  `GREENGATE_WORKTREE` in `External::execute`),
  `crates/greengate/src/main.rs` (the subcommand),
  `crates/greengate/tests/it/test_selected.rs`,
  `crates/greengate/tests/it/main.rs`, `docs/custom-checks.md`,
  `changes/test-selected.md`
- [x] Phase 2 — after t09's `set mode` merges, rebased onto it: the
  Maintenance drop and the AGENTS.md paragraph (the same PR as Phase 1, see
  the Decision log):
  `crates/greengate-runtime/src/project_mode.rs`,
  `crates/greengate-runtime/src/policy.rs` (the trusted declarations),
  `crates/greengate-runtime/src/lib.rs` and `dispatch.rs` (the three
  readers of the drop),
  `crates/greengate-runtime/src/agents_md.rs`,
  `crates/greengate/tests/it/test_selected.rs`, `docs/custom-checks.md`,
  `changes/maintenance-drops-full-suite.md`
- [x] Phase 3 — release greengate, the minor after t09's (`tag-release`):
  `Cargo.toml`, `CHANGELOG.md`; then `brew upgrade greengate` on this
  machine, so the hooks run the release
- Follow-up, not a phase of this plan, touching `greengate.conf` and `AGENTS.md`: amont's switch (`set mode maintenance`, the two
  declarations above in place of `pre-commit cargo-test`, `greengate trust`,
  the ask-back demo), written and reviewed after Phase 3. The ticket asks
  for one push where the ask-back ran end to end. amont's gate is at
  pre-commit and the push twin defers to its stamps, so a normal push never
  asks back. The demo is a `--no-verify` commit of a `src/` change pushed with
  `amont land`. The push twin then runs `test-selected` for the unstamped
  commit, refuses with the request, and the answer lets the land through.
  The commit-stage ask-back of the switch PR itself is recorded beside it.

## Decision log

- 2026-12-02 — Narrowing needs an explicit, trusted, blocking `test-selected`
  declaration; the mode alone narrows nothing. ADR-0094 makes an absent key
  `maintenance`, so a mode-only narrowing would switch every repository at
  release, with no plan and without nextest installed. This is the fog made
  precise: `maintenance` without the declaration is today's full suite,
  which never weakens a gate.
- 2026-12-02 — The full test gates drop as a skip, never by pairing with
  `test-selected` stamps: a paired gate comes back `Gated`, enters `passed`
  and the signed attestation, and CI would skip its full suite
  (`ci.subset-signs-its-own-name`, `ci.attested-skip`).
- 2026-12-02 — A changed integration test file selects its own test binary.
  t02's "never mapped" is about a `src/` change reaching integration tests;
  a test file changing selects itself without ambiguity.
- 2026-12-02 — A member's `Cargo.toml` forces the full suite, not its
  package: a dependency change reaches every reverse dependency.
- 2026-12-02 — `none` is the explicit empty answer, so a half-written file is
  told apart from a deliberate "nothing to add".
- 2026-12-02 — Python and Go keep the full suite (t02 allows "ask back or
  full suite"; asking back on every change would be the full ceremony with
  none of the saving).
- 2026-12-02 — Expected ask-back rate in amont: every `src/` change. Its
  crate graph (`cargo metadata`): `greengate` (bin + `tests/it`) and
  `greengate-fleet` (bin + tests) depend on `greengate-runtime`, which
  depends on `greenharness-quiet` and `greenharness-slots`. So every
  member's `src/` is reachable from an integration test binary. Only a
  `tests/` change or a `*.md` change outside a crate maps without asking (a
  `*.md` inside a crate is cannot-map); a build file runs
  the full suite. This is t02's decided granularity (module path plus
  ask-back), not a defect for t10 to count as one; the saving is the suite
  narrowed to the unit module plus the binaries the answer names.
- 2026-12-02 — One PR for Phases 1 and 2, not two: t09 merged before the
  code was ready to push, so Phase 2 rebased onto it and the two halves are
  one reviewed diff, release 6.5.0's successor. The Phase 2 file list above
  is what the diff touches (`config.rs` was not needed: the drop reads the
  policy, not a new setting).
- 2026-12-02 — The drop is computed once, in `project_mode::replaced_by_selection`,
  from the trusted `Policy.selections` (parsed beside the policy lines, the
  stack read by `test_select::Stack::of_command`, the same reader the
  subcommand parses with). `configured_skips`, `announce_skips` and
  `gather_checks` read it rather than re-deriving it; a declaration whose
  stack the selector does not serve leaves the full gate in place and says
  so as a policy note.
- 2026-12-02 — Implementation review (rework) and four profile reviews
  accepted: `*.md` inside a crate is cannot-map (the plan said so; the code
  ignored it), a tool the selector cannot reach is exit 4 and never 1, a
  signalled runner exits 128+signal, an unreadable answer is not "no
  answer", a newline path is cannot-map at commit (read from the index with
  `-z`; at pre-push the list arrives split and the limit stands), `fit` no
  longer underflows at 80 columns. Declined, with reasons: typed exit and
  error enums (the exit codes are the documented CLI contract, one place),
  one shared drop-result type for the three readers (the drop is computed once
  in `replaced_by_selection`; t09's own mode drops are read the same three
  ways).
- 2026-12-03 — CI on #596 failed in three places and was fixed before merge:
  `Ran::Signalled` is `#[cfg(unix)]` (the cross-target lint saw it dead);
  the unreadable-answer test reads a non-UTF-8 file (Windows does not report
  a directory as unreadable); the metadata fixture builds every path with
  `join` and escapes it for JSON. Named deliberate: the fixture's directories
  are made through the raw temp path while the root is canonical, because
  `workspace_from_metadata` canonicalizes every path it reads (`rel`), so
  the mix is what a real checkout under a symlinked temp dir looks like. A
  macOS `git::probe_tests` failure and a Windows `staged_only` flake in the
  same run touch no file of this branch; main was green on the same base.
- 2026-12-03 — Delta re-review of 7056cb6b: the blocking weak names (`ctx`,
  `f`, `(a, d, p)`, the shadowed `s`) renamed; `parse_args` and
  `Stack::of_command` read the stack word the same way (its double
  `Stack::parse` lookup kept: pure, and named low); a test for the "names no stack" note. Named deliberate, not
  changed: the vitest silent-empty ask-back and its "answered file does not
  exist" twin both print `unmapped=<picks>` (both name the same files, low);
  `agents_md::selector_beside` repeats the policy's declaration scan (both
  call `Stack::of_command`, so they agree on the stack; a shared accessor is a
  later cleanup); the exit-4 branch for a failed staged listing has no test
  (three lines, reached only when git itself fails).
- 2026-12-03 — Implementation re-review (approve-with-changes) and the four
  profiles' deltas, accepted: a signalled runner's 128+signal reached no
  caller (now a typed `Ran`, tested with `kill -TERM`); `Stack` moved into
  `policy.rs`, which owns the declarations it is read from, and
  `Stack::of_command` reads the stack anywhere before `--`, as the
  subcommand does; a failed `git diff --cached -z` at commit is exit 4, not
  "no newline path"; names and same-line discard reasons per the rules.
  Declined, with reasons: SIGTERM forwarding (the child shares the process
  group, and the hook deadline kills the tree); a `tempfile` dependency for
  the two atomic writes (a pid-named leftover in `.greengate/`, ignored by
  its `*` .gitignore, is harmless); dropping the request-file pointer after a
  failed write (the failure is said on the line above it).
- 2026-12-02 — Implemented directly, not through relais: one design across
  the selector, the answer protocol and the gate wiring, with an ordering
  against t09's release.

## Verification

- Phase 1, unit: module-path mapping (`a/b.rs`, `a/b/mod.rs`, `lib.rs`,
  `bin/`), root build files → full, integration-test reach → cannot-map,
  answer parsing (stale tree, `none`, empty, prefixed ids), request lines ≤ 80
  columns; each test seen to fail with its rule reverted. → observed 2026-12-03: the unit tests pass (60 in the focused run of `test_select`, `project_mode`, `policy`, `agents_md`; the whole workspace, 879 in `greengate::it`, in the pre-commit hook of 2fa88636). The revert-each-rule check was not run: the person asked for no extra test runs; the review panel read each test against its rule instead.
- Phase 1, piloted on amont itself with the worktree's build first on the
  path (`PATH=$PWD/target/debug:$PATH`, `target/debug/greengate run
  test-selected` and `run pre-push`): brew's 6.2.0 has no subcommand, so the
  hooks of a real `git commit` or `amont land` run it only after Phase 3, and
  pilot stamps (identity through `PATH`) do not carry to the release. A
  change to `crates/greengate/tests/it/dispatchers.rs` → that binary runs
  with no ask-back; one to `crates/greengate-runtime/src/dispatch.rs` →
  refused with the request; an answer with the tree line and
  `greengate::it dispatchers::` →
  the union runs and passes; a stale tree line → the request again; an
  unknown id → refused naming it; `GREENGATE_SELECTION=full` and
  `git config greengate.selection full` → `cargo test --locked` runs, the
  git config one saying so; `GREENGATE_SELECTION=full` set on `amont land` → expected: the worker runs the full suite; if it does not reach the worker, record that and keep the git config key as the documented escape; a `Cargo.lock` change → full suite.
  → observed 2026-12-03 in a detached pilot worktree of 7291237f with the worktree's debug build: a `dispatchers.rs` change → `1 from the tool`, rc 0, but the tool's pick is the whole `greengate::it` binary (879 tests, 882 s), because amont's integration tests are one binary; a `dispatch.rs` change → rc 3, the request on stderr and in `.greengate/test-selection-request.md` (`.gitignore` `*` written), naming `unit tests under dispatch::` and `crates/greengate/tests, crates/greengate-fleet/tests may reach it`; the answer `tree <sha>` plus `greengate::it dispatchers::` → `select+answer selected=1 answered=1 unmapped=1`, 41 tests, rc 0, 20 s; a zero tree line → rc 3, "The answer ... is for tree ..."; `greengate::it no_such_module::` → rc 3, "1 answered id match no test (see `cargo nextest list`)"; `GREENGATE_SELECTION=full` and `git config greengate.selection full` → the `--` command ran, rc 0, the git-config one saying `full suite, git config greengate.selection is full`; a `Cargo.lock` change → `full suite, Cargo.lock changed`. `GREENGATE_SELECTION=full` on `amont land` was not exercised: the git config key stays the documented escape.
- Phase 1, integration (`tests/it/test_selected.rs`): a pre-push run in a
  checkout of the tip (`greengate.testPushedTree`) and one in a rehearsal
  snapshot read the answer from the source worktree, never the checkout,
  and bind it to the tip's tree. → observed 2026-12-03: `the_real_pre_push_hook_hands_the_tip_and_the_worktree` and the rehearsal-snapshot test pass in the full suite of the pre-commit hook.
- Phase 1, vitest, read-only on social-planner: a source file with related
  tests → those test files run; a file outside the graph → cannot-map
  request. → observed 2026-12-03 with `GREENGATE_FILES` and `GREENGATE_PUSHED_COMMIT` set by hand, the request written to a scratch worktree: `app/adapters/publishers/bluesky.ts` → 8 related test files ran (rc 1: 4 tests of `editorial.d.$distributionId.route.test.tsx` failed on this checkout, the exit code decided); `eslint.config.js` → rc 3, `vitest found no test that imports it`. The summary then said `select ... unmapped=0`; fixed to `ask ... unmapped=1`.
- Phase 2, automated in `tests/it/test_selected.rs`:
  `the_replaced_suite_is_skipped_not_paired` (a declared `cargo-test` that
  always fails blocks without the selector, and does not run with it: it is
  skipped, never paired, and the stage says `replaced by test-selected`; in
  `rnd` the mode drops both), `the_real_pre_push_hook_hands_the_tip_and_the_worktree`
  (the real hook with the gates inline runs the declared command with the
  pushed tip and the person's worktree), and the unit tests of
  `replaced_by_selection`; `a_maintenance_pass_stamps_the_selector_and_never_the_full_suite`
  (after `run --stamp`, `stamps` carries `test-selected` and not `cargo-test`:
  what tells a skip from a pairing); and `spawn_budget`'s
  `declaring_the_selector_adds_no_git_spawn` (the same git spawn count with
  the gate declared and trusted as with a `skip cargo-test` line beside one
  other kept gate): the policy read adds no process.
- Phase 2: a scratch repository with the declaration trusted → `greengate
  list` shows `pre-push-cargo-test` replaced by test-selected; `greengate run
  pre-push` runs no full suite and says so; with `set mode rnd` →
  `test-selected` dropped too; with the declaration removed → the full suite
  runs; the attestation after a pass names `test-selected` and not
  `cargo-test`; `greengate agents-md` writes the test-selection paragraph
  with the declaration and not without it. → observed 2026-12-03 through the automated tests rather than a hand-made scratch repository: `the_replaced_suite_is_skipped_not_paired` (replaced, and `rnd` drops both), `a_maintenance_pass_stamps_the_selector_and_never_the_full_suite` (stamps name `test-selected`, never `cargo-test`), `the_selector_paragraph_appears_only_for_a_declared_selector`.
- Numbers: on amont, time `cargo test --locked` against a selected run, and `cargo metadata` plus `cargo nextest list` alone; record the saving per commit. → observed 2026-12-03: `cargo metadata` 0.08 s, `cargo nextest list` 8.2 s warm; the answered `dispatch.rs` run 20 s against the whole `greengate::it` binary in 702-882 s. For amont the saving needs an answer: a `tests/it` change alone selects the whole binary.
- Phase 3: the released `greengate --version` and `greengate test-selected
  --help` from the brew install. → observed 2026-12-03: v6.6.0 released
  (release PR #598, after #597 kept the hook env out of test children). The
  Release run's `brew can install what was published` job was cancelled once
  with no step run; its rerun passed, and the run concluded `success`.
  `brew upgrade greengate` → `greengate 6.6.0`; `greengate test-selected`
  is in the installed help.

## Outcome

<!-- panel: repos=amont adds=contract reviewers=architect,backend,lang:rust,po,tui,unix body-sha=21a887532162 -->
