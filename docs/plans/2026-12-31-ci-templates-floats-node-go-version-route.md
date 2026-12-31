---
status: done
branch: prog/follow-ups/f495-greengate-forgejo-rust-and-runner-floats
repos: [greengate]
adrs: [ADR-0041, ADR-0094, ADR-0110]
ticket: decisions:follow-ups/f495-greengate-forgejo-rust-and-runner-floats
plan-id: p-01MB6PJ64Q8K9E0EVR6N9M0K3R
---
# CI templates: declared floats, one Node major, Go module path, version route

## Review panel

📍 greengate · 1 phase · 1 release · 1248 words · next: implement Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet), codex.
**Verdicts:** 4 approve-with-changes, 1 approve; 9 carried (8 panel, 1 codex); words 1057 → 1248 (×1.18).
👉 **Decide:** none; approve if the version route, a repo variable and declared floats cover the four parts (decided-by: agent (ADR-0080)).
**Changed by review:** grep, not jq, in Forgejo; covered rnd main writes an empty log; Go module from `vars.GO_MODULE` with a twin test step.

## Picture

```
 templates/ci/{github,forgejo}/*.yaml
   rust:latest, python:3.12 ..... # float: <reason>
   ubuntu-latest ................ ubuntu-26.04
   node:26, node-version: 26 .... must equal NODE_MAJOR (test)
   github/go.yaml ............... GO_MODULE (default ".")
   github/rust.yaml
     attest-main (ci@main, greensummit 2.1.0)
       covers ci-main-rust -> cargo test skips
     mode job: ci-main-* is not the push gate
   sign evidence block .......... wording true everywhere
 Cargo: greensummit 2.0.0 -> 2.1.x
```

Every floating input either pins or says why it floats, the Node major is
checked against one constant, and a version-only bump of a Rust repository
reuses main's signed suite.

## Goal

One greengate pull request answers the four parts of the follow-ups ticket
"greengate's CI templates: pinned images, one Node major, Go module path,
version route" (f495, with f496, f497 and f544 merged into it):

1. **Floats.** No template under `templates/ci/` uses an image tagged
   `latest`, a moving Python tag or `ubuntu-latest` unless a `# float:`
   comment directly above it gives the reason.
   - `runs-on: ubuntu-latest` (every GitHub template) becomes
     `ubuntu-26.04`, the image `ubuntu-latest` names today (actions/runner-images
     README, read 2026-12-31). Pinned: a runner change is then a template
     change, reviewed. decided-by: agent (ADR-0080).
   - Forgejo `rust.yaml`'s `image: rust:latest` (4 jobs) is declared:
     `# float: only the launcher; rustup runs the toolchain rust-toolchain.toml names`
     (the Go template's pattern from f310). decided-by: agent (ADR-0080):
     the toolchain pin belongs in the repository's `rust-toolchain.toml`,
     and a pinned `rust:1.x` image would be a second place to bump.
   - Forgejo `python.yaml`'s `image: python:3.12` (4 jobs) and GitHub
     `python.yaml`'s `python-version: "3.12"` (2 steps) are declared:
     `# float: the 3.12 line takes security fixes only; its patch moves on purpose`.
     decided-by: agent (ADR-0080): a frozen patch would freeze known CVEs;
     the GitHub gate line already hashes `python --version`, so a new patch
     re-runs the checks instead of reusing old evidence.
   - A template test reads every template and refuses an `image:` ending in
     `:latest`, a `python:` image or `python-version` that is not `X.Y.Z`, and
     `runs-on: ubuntu-latest`, unless the line above is a `# float:` comment.
2. **One Node major.** `const NODE_MAJOR: &str = "26";` in
   `crates/greengate/tests/it/ci_templates.rs` is the one place it is named.
   A template test collects every `image: node:<n>` and `node-version: <n>`
   across all eight templates, asserts there is at least one of each form,
   and refuses any value other than `NODE_MAJOR` (a quoted or `x`-suffixed
   major included). A Node bump changes the constant and the templates
   together; the test refuses a template left behind. The GitHub templates
   cannot read a version file the consuming repository may not have, and a
   Forgejo `image:` cannot read one at all, so the test is the guard.
3. **Go module path.** `templates/ci/github/go.yaml` reads the module
   directory from the repository variable `GO_MODULE`, as
   `${{ vars.GO_MODULE || '.' }}` (root by default), and a header comment
   names it. A variable, not a workflow or job `env:`: tree-parity reports a
   gated step that inherits `env:` or carries its own `working-directory:`
   (`crates/greengate-runtime/src/hooks/tree_parity.rs`, `builtin_drift_texts`).
   Both `setup-go` steps read `go-version-file: <dir>/go.mod` and
   `cache-dependency-path: <dir>/go.sum`. The `gate` step (its `go version`
   reads the module's toolchain), `gofmt`, `go vet`, the rnd `go test -json`,
   `go install` and `govulncheck` run with `working-directory: <dir>`; the
   rnd suite runs `mkdir -p "$GITHUB_WORKSPACE/.ci"` and writes
   `"$GITHUB_WORKSPACE/.ci/go-test.json"`, so the labeller still reads it at
   the root. The `go test` step gated on `pre-push-go-test` keeps its exact
   form and runs only when the directory is `.` (the laptop gate runs at the
   root); a twin step with `working-directory: <dir>` and no attest skip runs
   it otherwise. A template test reads the template with `GO_MODULE` set to
   a subdirectory: every `go-version-file`, `cache-dependency-path` and
   step running `go`/`gofmt`/`govulncheck` resolves into it, exactly one
   `go test` step runs, and `.ci` stays at the workspace root; tree-parity
   reports nothing new on the template.
4. **Version route** (as grh's `ci.yaml`, greenharness/grh#96):
   - All four GitHub templates move every greensummit action pin to
     v2.1.0 (`7e00ef11a4cbc01c9c45738d7da7ea7f94f99984`, already the `reuse`
     pin), because their mode jobs must stay identical; the pin assertions in
     `ci_templates.rs` follow. The rust job gains a step `attest-main` (greensummit, `principal:
     ci@main`), after `attest`. `cargo test` also
     skips when `steps.attest-main.outputs.gates` holds `ci-main-rust`
     (`fromJSON(... || '[]')`); `cargo fmt` and `cargo clippy` still run, as
     in grh. The rnd `test` step keeps its `if:`; for a tree so covered its
     script writes an empty `.ci/test.log` and runs no test, so the step
     succeeds, the labeller reads `main green`, and the `TEST_OUTCOME` line
     is unchanged. A comment names the
     opt-in: `.github/greensummit-inputs` with `@version-exempt
     ci-main-rust`, only when `cargo test` reads neither the version nor
     the CHANGELOG (ADR-0110). A separate principal: the `attest` step
     accepts any key in `allowed_signers`, so a laptop key could otherwise
     sign a `ci-main-rust` claim.
   - `sign` keeps signing after a version-route run, as it does after a
     pull-request reuse (ADR-0110). decided-by: agent (ADR-0080): the `v*`
     tag's `evidence` job waits for a note on the exact tagged tree, and a
     version-only bump is the tree a release tags.
   - The mode job's `greensummit/push-gate` step, in every template that has
     it, counts only gates not starting with `ci-main-`
     (`printf '%s' "$GATES" | grep -o '"[^"]*"' | grep -qv '^"ci-main-'`; no `jq`,
     which the Forgejo mode job's `node:26` image is not known to carry): a
     `ci-main-*` note is main's own and says nothing about the laptop's push
     gate (grh's mode job).
   - The `sign evidence` snippet's failure line drops "releases of this
     tree refuse", untrue where no release job reads the note, for
     `$GATE not signed (status: …); this tree has no ci@main note to reuse`.
     The block is changed in `crates/greengate-runtime/templates/ci-snippets/sign-evidence.txt`
     and in every template copy (the identity tests hold them together).
   - `crates/greengate-runtime` and `crates/greengate-fleet` ask for
     `greensummit = "2.1"`; `Cargo.lock` takes 2.1.x, so greengate reads an
     `@version-exempt` inputs spec as valid; a test in `attest_inputs.rs` parses such a spec and fails on 2.0.0.

A `changes/ci-templates-floats-node-go-version-route.md` fragment (minor:
the template behaviour and a block's text change) says that a copied
workflow gets the new `sign evidence` text only after `greengate
ci-snippets` rewrites it.

## Phases

- [x] Phase 1 — the four parts in one pull request: `templates/ci/github/rust.yaml`, `templates/ci/github/go.yaml`,
`templates/ci/github/python.yaml`, `templates/ci/github/js.yaml`,
`templates/ci/forgejo/rust.yaml`, `templates/ci/forgejo/python.yaml`,
`templates/ci/forgejo/go.yaml`, `templates/ci/forgejo/js.yaml`,
`crates/greengate-runtime/templates/ci-snippets/sign-evidence.txt`,
`crates/greengate/tests/it/ci_templates.rs`, `crates/greengate-runtime/Cargo.toml`,
`crates/greengate-fleet/Cargo.toml`, `Cargo.lock`, `docs/ci.md`,
`changes/ci-templates-floats-node-go-version-route.md`.

The live branch `prog/follow-ups/f481-part2-evidence-message-cleanups`
changes the same `sign evidence` failure line (it adds `>&2`); whichever
lands second rebases and keeps both changes.

## Non-goals

- The Forgejo rust template's version route, and the version route in the
  Go, Python and JS templates: the ticket names the GitHub rust template.
- Rolling the new block and runner label out to consuming repositories.
- `node:26` as a major tag is not declared a float: part 2 guards it.

## Verification

- `cargo test -p greengate --test it ci_templates` and the whole workspace
  `cargo test` pass; `cargo clippy --workspace --all-targets -- -D warnings`.
- `cargo run -p greengate -- ci-snippets --check` (from the worktree) passes.
- `actionlint` on the four GitHub templates, when installed.
- A test runs each template's push-gate script: `["ci-main-rust"]`, `[]` and
  empty post `failure`; `["ci-main-rust","pre-push-cargo-test"]` posts `success`.
- A test runs the rust `test` and label scripts with the tree covered and a
  `cargo` stub that fails if called: `main-tests` is `success`.
- A test asserts `attest-main` has `principal: ci@main` and that `cargo test`
  reads its gates.
- `grep -rnE -B1 'ubuntu-latest|:latest|python:3\.12$|python-version: "3\.12"' templates/ci`
  shows each match directly under a `# float:` comment.
- The new tests fail on a reverted template (one `ubuntu-latest` back, one
  `node:24`, `go-version-file: go.mod` back), checked once by hand.

Results (2026-12-31, after the rebase onto origin/main 8a95e1c37):

- Workspace `cargo test` exit 0, `cargo clippy --workspace --all-targets
  -- -D warnings` exit 0; after the review fixes, `cargo test -p greengate
  --test it ci_` 113 passed.
- `greengate ci-snippets --check`: exit 0 ("no marked block" in greengate).
- `actionlint` 1.7.12: no finding of this change. It does not know the
  `ubuntu-26.04` label yet, and four SC1007 warnings in the `evidence`
  scripts are on origin/main already.
- The push-gate, covered-tree label, `attest-main`, float, Node and Go
  subdirectory tests are in `ci_templates.rs`; the relais worker reverted
  one `ubuntu-latest`, one `node:24` and `go-version-file: go.mod` by hand
  and saw the three new tests fail.
- `grep -rnE -B1 'ubuntu-latest|:latest|python:3\.12$|python-version: "3\.12"' templates/ci`:
  14 matches (no `ubuntu-latest`), each directly under a `# float:` line.
- Tree-parity on the GitHub Go template reports one finding, on the root
  `go test ./... # pre-push-go-test` line; the same line reports it on
  origin/main, and the test pins exactly that one.

## Code review
- greengate: backend, lang:rust, platform, unix, tui

## Full reviews (reference)

Round 1 (sonnet): backend approve-with-changes (62k, 119 s); lang:rust
approve-with-changes (71k, 107 s); platform approve-with-changes (54k, 79 s);
tui approve-with-changes (40k, 69 s); unix approve-with-changes (40k, 56 s).
Accepted: jq absent from Forgejo `node:26` (grep filter); a covered rnd
main wrote no test log (empty log); all four GitHub templates move pins;
push-gate and version-route tests; neutral sign wording; setup-go cache
path; tree-parity flags `env:`/`working-directory:` on a gated step
(`vars.GO_MODULE`, twin step); workspace `.ci`; gate step in the module
directory; `@version-exempt` parse test. Duplicates rejected as such.

Round 2 (resumed): unix approve; backend, lang:rust, platform, tui
approve-with-changes, all round-1 findings resolved. Carried into
implementation (medium/low): the twin `go test` keeps the `reused` and
rnd-main conditions and the reuse-guard test counts the pair as one check;
`test_command` per forge for Go and the new rust script; the module
directory in the Go gate line; the covered rnd step prints why no test ran;
Phase 1 also touches `crates/greengate-runtime/src/attest_inputs.rs`.

Codex (high effort): approve-with-changes. Carried (medium): the Node-major
guard also covers the twelve Forgejo bootstrap installers (`latest-v24.x`
URLs and `node-v24` selectors in rust, python and go), which move to
`NODE_MAJOR` with their comments and messages.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,platform,tui,unix body-sha=3e7cd3be7c83 -->
