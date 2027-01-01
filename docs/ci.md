# The CI backstop

Hooks are advisory by construction: `--no-verify` and `hook.skip` are each
one command away, deliberately, and a teammate whose machine never enrolled
runs nothing at all. So the question "what actually stops a bad commit
reaching the default branch" has one honest answer, and it is not a hook —
it is CI, where nothing can be skipped from a laptop.

## greengate does not run in CI — on purpose

The obvious move would be an `greengate run` step, or a marketplace action.
Deliberately not. greengate's job is *local* ergonomics: one binary
orchestrating many tools with scoped selection, index fidelity, live
progress, and escape hatches a human sitting at the keyboard is entitled
to. CI wants none of that — it wants the **real tools, called directly**:

- failures attribute to the tool that found them, in the tool's own words,
  with the platform's log folding and annotations;
- each tool gets first-class caching, matrices, and versions pinned by the
  workflow, not by whatever binary a runner happens to have;
- there is no second opinion to keep in sync: when `cargo clippy` disagrees
  between laptop and CI, that is a toolchain version question, not an
  greengate question.

The checks that exist *only* inside greengate — `ban-terms`, the secrets scan,
`large-files`, `merge-conflict`, the commit-message and branch-name
conventions, `pull-rebase` — are deliberately not reproduced in CI. They
are local ergonomics (catch it before it exists) or they have a better
server-side answer (GitHub's own push protection and 100 MB limit,
platform merge tooling). Losing them in CI loses nothing the tools below
don't already guard: a `debugger;` that slips past the local hook still
has to survive the test suite and review.

One thing this repository points CI at does run there, and it is deliberately
**not greengate**: [`attest`](https://github.com/greenharness/greensummit), a
single-purpose verifier that reads a signed note and reports which checks it
covers. It runs no checks and has no opinions to keep in sync — it verifies a
*document about work that already happened*, which is the opposite of the
second-opinion problem above. It lives in its own repository precisely so this
rule can stay written as it is; greengate is still not installed on any runner.

## The templates

Copy the file for your stack into `.github/workflows/` (GitHub) or
`.forgejo/workflows/` (Forgejo), then prune the steps your repository does
not use. Each step is annotated with the greengate check it mirrors, so the
local and CI stories stay legible against each other.

| stack | GitHub Actions | Forgejo Actions |
|---|---|---|
| Rust | [`templates/ci/github/rust.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/github/rust.yaml) | [`templates/ci/forgejo/rust.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/forgejo/rust.yaml) |
| JS/TS | [`templates/ci/github/js.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/github/js.yaml) | [`templates/ci/forgejo/js.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/forgejo/js.yaml) |
| Python | [`templates/ci/github/python.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/github/python.yaml) | [`templates/ci/forgejo/python.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/forgejo/python.yaml) |
| Go | [`templates/ci/github/go.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/github/go.yaml) | [`templates/ci/forgejo/go.yaml`](https://github.com/greenharness/greengate/blob/main/templates/ci/forgejo/go.yaml) |

Or fetch one directly:

```console
$ curl -fsSL https://raw.githubusercontent.com/greenharness/greengate/main/templates/ci/github/rust.yaml \
    -o .github/workflows/checks.yaml
```

A template pins what it can: the GitHub runner is `ubuntu-26.04`, and Node is
one major. An image or version line that moves has a `# float:` comment above
it that says why.

The GitHub Go template expects the module at the repository root. When it is
elsewhere, set the repository variable `GO_MODULE` to its directory
(`svc/api`): every Go step then runs there. The attested skip of `go test`
holds at the root only, where the laptop's gate runs.

The GitHub Rust template has a **version route**: a commit that only bumps the
version keeps main's signed `ci-main-rust` note, and `cargo test` does not run
again (`cargo fmt` and `cargo clippy` still do). Opt in with the line
`@version-exempt ci-main-rust` in `.github/greensummit-inputs`, only when
`cargo test` reads neither the version nor the CHANGELOG. The note is verified
with the `ci@main` principal, so a laptop's key cannot make that claim.

## What maps where

| greengate check (local) | CI step |
|---|---|
| `pre-commit-cargo-fmt` | `cargo fmt --all -- --check` |
| `pre-commit-clippy` | `cargo clippy --workspace --all-targets --all-features -- -D warnings` |
| `pre-push-cargo-test` | `cargo test --workspace --all-features` |
| `pre-push-audit-rust` | `cargo audit` |
| `pre-commit-lint-js` | `npx --no-install eslint --max-warnings 0 .` |
| `pre-push-run-tests-js` | `npm run typecheck / test:unit / test --if-present` |
| `pre-push-audit-js` | `npm audit` / `pnpm audit`, per lockfile directory |
| `pre-commit-ruff` / `pre-commit-pyright` | `ruff check .` / `pyright --warnings` |
| `pre-push-pytest` | `pytest` |
| `pre-push-audit-python` | `pip-audit -r requirements.txt` |
| `pre-commit-gofmt` / `pre-commit-go-vet` | `out=$(gofmt -l .) && test -z "$out"` / `go vet ./...` |
| `pre-push-go-test` | `go test ./...` |
| `pre-push-audit-go` | `govulncheck ./...` |
| `ban-terms`, `secrets`, `large-files`, `merge-conflict`, commit/branch conventions, `pull-rebase` | **deliberately local-only** — see above |

One shape carries over exactly: the audits. Locally they warn on a branch
push and block a `v*` tag push; the templates express the same split
natively with `continue-on-error: ${{ !startsWith(github.ref,
'refs/tags/v') }}` — advisory red on branches, a hard failure when a
release is leaving the building. That mirrors what this repository's own
release workflow enforces for itself.

## Keeping the two in step

The hook is the fast feedback; CI is the same verdict, slower and
unskippable. When they disagree, it is almost always a tool version —
pin the versions your workflow installs, and consider a
[`tool` pin](custom-checks.md#pinning-tool-versions) in `greengate.conf` so the
laptop warns when it drifts from what CI runs.

## Keeping the marked blocks in step

Parts of the templates are meant to be copied verbatim into your own
workflows: the project-mode reader, the pull-request mode step, the
`main-tests` labeller and the extractor of each language's failing test ids,
the release's wait for main's signed note and its verified-gate decision, and
the `sign` job's last step. Each sits between two marker lines:

```
# >>> greengate pull-request mode (keep every copy identical)
...
# <<< greengate pull-request mode
```

The installed greengate embeds every such body and compares your copy with it
(after removing the common indentation and each line's trailing whitespace):

```
greengate ci-snippets --check   # exit 1 names <file>:<line>: <name> differs
greengate ci-snippets           # rewrites the differing bodies in place
greengate ci-snippets --root ../other-repo
```

The eleven names are `failing tests go`, `failing tests js`, `failing tests
python`, `failing tests rust`, `main note`, `main verified`, `main-tests
labels`, `project mode`, `pull-request mode`, `red-main labels` and `sign
evidence`; `greengate ci-snippets --help`
lists them, one per line. Every template carries `project mode`, `pull-request
mode`, `main-tests labels`, its language's extractor and `sign evidence`, which
reads its gate from the step's `GATE` variable (`ci-main-js`, `ci-main-rust`,
…), so the body is identical in every family. All four languages' templates
add `main note` and `main verified`, the wait for main's signed note and its
decision, one copy of the shell for every language and both modes. A read of
origin that fails is polled again like a missing note; the step refuses the tag
for it only when the last poll of the wait could not read origin.
`red-main labels` is deprecated: no template marks it any more, it stays
embedded so a copy that already carries it keeps matching, and it is removed
after ticket-vision migrates (t05). A name this greengate does not know is warned
about and counted, never a difference: a newer template may carry a name an
older binary predates. A rewrite validates every file first, then replaces each
file whole (a temporary file in the same directory, renamed over the original),
so an interrupt leaves the old bytes or the new; an interrupted rewrite can
leave a `.<name>.greengate-<pid>.tmp` file beside the workflow, safe to delete.
The body is written at the
opening marker's indentation and with the opening marker's line ending.

Exit codes: 0 every block matches or was rewritten, 1 a block differs under
`--check`, 2 usage, 3 an unpaired marker (nothing is written), a file that
could not be read or written, or no git repository to take the root from; 3 wins over 1. A file that is not UTF-8 is skipped
with a warning.

Only `.github/workflows` and `.forgejo/workflows` are scanned, `*.yaml` and
`*.yml` directly under them. The `sign evidence` body names the forge's
directory, which the binary takes from the workflow file's first path
component, so a new forge directory needs a placeholder value in greengate
before its workflows are read.

The pull-request mode block reads the sentence that lists your own deferred
jobs from the step's environment, so the block is identical everywhere:

```yaml
env:
  DEFERRED_TO_MAIN: "install, typecheck, lint, test, build"
```

Without `DEFERRED_TO_MAIN` the step says `deferred to main: every job but this
one`. A rewrite that replaces a body holding a literal `deferred to main:`
sentence prints a note naming the variable to set.

The `pre-commit-ci-snippets` check ([checks](checks.md)) warns about a
difference at commit time and, with `greengate.fix true`, rewrites and
re-stages the file, leaving a file with unstaged changes alone. It warns rather
than blocks, because two machines on two greengate versions would otherwise
block each other; raise it with a `severity` line once every machine has the
same release. Raised to `block`, it refuses the commit while any copy differs,
a file it left alone included.

## Project mode rnd

A trusted `greengate.conf` with no `set mode` line is `rnd` (decisions
ADR-0111): the stage says so on stderr, `mode rnd (default: greengate.conf has
no set mode line)` and a line naming both choices, and `set mode maintenance` or `set mode rnd` ends the notice. A manifest
that is missing, not trusted, unreadable, invalid, sets the mode twice or has a
malformed mode line (`set mode`, `set mode=rnd`, `set modes rnd`) is
`maintenance`; the CI snippet reads the same way, and a pull request whose
head deletes `set mode maintenance` is judged in `maintenance` while its base
still declares it.

A repository whose `greengate.conf` says `set mode rnd` (decisions ADR-0094,
[custom checks](custom-checks.md)) drops the test gates on the laptop, and
every template (Rust, Go, Python and JS, on GitHub and on Forgejo) carries
the `mode` job and moves the proof to main:

- **A pull request** runs only the `mode` job. It reads the mode from the
  base branch and from the head; it is `rnd` only when both say so, so a
  pull request that switches the mode is judged in `maintenance`. It
  verifies the push gate's signed note on the head (`platform: any`) and
  posts the commit status `greensummit/push-gate`: `success`, or `failure`
  with the command to run. That status is the pull request's green. A
  `ci-main-*` note is main's own signature and does not count. The run
  summary names what it leaves to main.
- **A push to main** runs every step, with no attestation skip (but the Rust
  template's version route, above). The test
  step runs the suite once and keeps its raw output under `.ci/`; a label
  step turns that output into failing test ids, compares them with the
  previous main run's list (an actions cache entry,
  `rnd-main-failures-<sha>`), labels each `new since <sha>`, `still failing
  since <sha>` or `new (no baseline)`, and posts the status
  `greensummit/main-tests`: `main green`, or `red main since <sha>: <ids>`.
  The next agent that merges reads it and files it; nothing blocks the
  merge (`ci.red-rnd-main-is-fixed-forward`). When the test job succeeded, the
  `sign` job signs the gate `ci-main-<lang>` (`ci-main-js`, `ci-main-rust`, …)
  for main's tree with the CI key (see [Signing main's
  evidence](#signing-mains-evidence)); a red main signs nothing.
- **A `v*` tag** re-runs no test (`release.prerequisite-evidence`, ADR-0041).
  In every language's template the `js`, `rust`, `go` or `python` job is
  skipped and the `evidence` job waits for the signed note alone, in either
  mode, polled every 30 s, a waiting line at most every 5 minutes, up to 45 minutes, then refuses (see [A release
  in `maintenance`](#a-release-in-maintenance)). greensummit then verifies the
  note, signed by `ci@main` on linux, against the tagged tree's
  `allowed_signers`. No verified note, no release (ADR-0087: a skip stands
  only on a verified attestation). A version bump committed just before the
  tag is a new tree, so the release waits for main's run on it. The log
  reads `release reuses main's evidence for tree <tree>` and `ci-main-js
  signed by ci@main; no test job runs`. The `greensummit/main-tests` status
  is not read: main signs the note only after its run passed, so the status
  adds no evidence. The job holds a runner while it waits
  (`timeout-minutes: 50`), so the pool needs a second slot for main's run.
  `audit` still runs, blocking. A job you add to publish what ships needs
  `evidence`.

The context a branch rule requires in `rnd` is `greensummit/push-gate`, the
status the `mode` job posts: the jobs it skips never report, so a rule that
names one of them would wait forever.

What each language's test step leaves for the label step, and the extractor
that reads it (`.ci/failing.txt` is its output, one id per line; an extractor
removes it first, writes it through a temporary file renamed into place, and
exits non-zero with `failing tests <lang>: cannot read <path>` when it cannot
parse its input):

| template | test step writes | extractor | an id is |
|---|---|---|---|
| Rust | `.ci/test.log` (`cargo test --no-fail-fast`, no colour) | `failing tests rust` (awk) | `<binary>::<test>`, or `<crate> (doc)::<test>` for a doc test |
| Go | `.ci/go-test.json` (`go test -json`) | `failing tests go` (awk) | `<package>.<test>`; a test whose subtest failed is dropped; `<package>` for a package that failed to build |
| Python | `.ci/junit.xml` (`pytest --junitxml`) | `failing tests python` (python3) | `<classname>::<name>`, or `<name>` for a collection error |
| JS | `.ci/test-report.json` (vitest JSON) | `failing tests js` (node) | `<file> > <full name>`, or the file when it failed with no failed assertion |

The Go extractor needs Go 1.24 or later: from that release a package that
fails to build is a JSON event, and before it the build error is plain text
the extractor cannot name. The Python extractor says `python3 not found:
needed to read .ci/junit.xml` and exits non-zero where `python3` is absent.

The labeller, `main-tests labels`, is POSIX `sh` and `awk` under `LC_ALL=C`
(no node, no jq), so its lengths and cuts count bytes. It reads
`.ci/failing.txt` (absent means no report: `no report (test step <outcome>);
see the run summary`) and the baseline file `.ci/baseline/failing.tsv`, which
holds `sha<TAB><sha>`, `red_since<TAB><sha or ->`, then one
`<id><TAB><since-sha>` line per failing id. It writes `.ci/status.json` and
the baseline through temporary files renamed into place, and only then
writes `save=true` to `GITHUB_OUTPUT`. The description is cut to 140 bytes
without ending inside a UTF-8 sequence. An older `failures.json` baseline is
not read: the first run after the switch says `new (no baseline)` once, and
the save removes the old file.

The jobs need `statuses: write`. On Forgejo the automatic token must be
allowed to post commit statuses. A pull request from a fork gets a
read-only token, so its status post fails with HTTP 403 and it has no
green until a maintainer pushes its head, through `greengate land`, to a
branch of the base repository. A baseline the cache evicted (GitHub keeps an unused entry
seven days) gives one `new (no baseline)` run, then the new entry takes
over. Main runs queue one at a time per ref, and a run still waiting when a
newer push arrives is replaced by it: that superseded pending run posts no
`greensummit/main-tests` status and, in either mode, signs nothing, so re-run
it before tagging its commit, and the next run's labels compare with the
last run that finished. A re-run of the same commit restores that commit's
own baseline, so a failure first seen at that commit reads `still failing
since <this sha>` (an older one keeps its first sha), and its save does not
replace the entry. A cancelled main run still posts a failure
(`no report`, `no status computed`, or the red tests it had reached) and never
saves its partial list as the baseline: run it again for a verdict. A red run
that names no test (a compile error) stays red as `no failing test id` and
leaves the baseline as it was. A Rust test binary that aborts names no test
either: when other tests failed in the same run, only those are listed, so read
the run.

The `rnd` wiring supports one of these templates per repository: two would post
the same `greensummit/main-tests` status and share the baseline cache key, each
hiding the other's result. A repository with two languages needs one job
that runs both suites, keeps each extractor's ids (an extractor replaces
`.ci/failing.txt`) and labels the joined list once.

`greengate list` prints the mode in effect and, when the manifest is not
trusted, the mode it declares; `greengate list --json` carries both, as
`"mode"` and `"mode_declared"` (`null` when no mode is declared), additive
fields of `greengate-list-v1`. The mode snippet, the extractors, the
labelling script and the release's `main note` and `main verified` snippets sit between `# >>>` and
`# <<<` markers and are copied verbatim; greengate's own tests run them
(`tests/it/ci_templates.rs`).

### A release in `maintenance`

ADR-0094 has a release reuse main's evidence for the exact tree in both
modes, so the release path above is not `rnd`'s alone:

- **Every language.** A release reads no mode: `evidence` needs only the
  signed note. Main's push signs `ci-main-js`, `ci-main-rust`, `ci-main-go`
  or `ci-main-python` after the suite job passed; a `v*` tag skips the suite
  and runs `evidence`, which waits up to 45 minutes for the note on the tagged
  tree and refuses when there is none (a red main, a `[skip ci]` commit, a
  tree not merged to main, a pending main run superseded by a newer push, no
  `ATTEST_SIGNING_KEY`). `audit` still runs on a tag, blocking. `maintenance`
  posts no `greensummit/main-tests`; `rnd` posts it, and no release reads it.

These need the CI key of [Signing main's evidence](#signing-mains-evidence):
without it main goes red and the release refuses, rather than re-running the
suite.

To go back, revert the templates, or your own copy of them: the suite job
then runs on a tag again. Notes already written to `refs/notes/greensummit`
stay inert.

### Signing main's evidence

A repository needs a CI key before it adopts the template's `sign`
job (greengate 6.9.0; every mode since the next release); without it main goes red and every release refuses.
Once per repository:

```sh
umask 077; d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
ssh-keygen -q -t ed25519 -N '' -C ci@main -f "$d/k"
# the private half, $d/k, becomes the secret ATTEST_SIGNING_KEY:
#   GitHub:  gh secret set ATTEST_SIGNING_KEY < "$d/k"
#   Forgejo: Settings, Actions, Secrets (or PUT /repos/<o>/<r>/actions/secrets/ATTEST_SIGNING_KEY)
printf 'ci@main namespaces="greensummit" %s\n' "$(cut -d' ' -f1,2 "$d/k.pub")" \
  >> .forgejo/allowed_signers   # .github/allowed_signers on GitHub
```

Commit the `allowed_signers` line with the template change, in one pull
request, after the secret is set. The verifier asks for the principal
`ci@main` by name, so the laptop's key in the same file never counts as
main's evidence. What the key changes: the forge's status table, which any
job holding a `statuses: write` token can write, stops being what a release
trusts; the evidence is a signature bound to the tree, the gate and the
platform. What it does not change: the key is a repository secret, and a
branch of the repository can read it, so this is still the trust of write
access, as for every greensummit CI key. The `sign` and verify actions are
pinned by commit sha, because the first one receives the key.

## Skipping what pre-push already proved

"CI is the backstop" does not require CI to repeat work it can *verify*
happened. When `pre-push` has just run the suite against the pushed tree
and every block gate passed, re-running the identical suite on the
identical tree buys a second copy of the same answer — real money on a
resource-constrained runner fleet. So greengate can leave a receipt:

```sh
ssh-keygen -t ed25519 -N "" -f ~/.ssh/greengate-attest   # once, per machine
git config greengate.attest true                          # per repository
```

With the toggle on, a push whose pre-push block gates all passed writes a
note on each pushed tip in `refs/notes/greensummit` and pushes that ref
alongside the branch. The note is a four-line payload plus an SSH
signature over exactly those bytes:

```text
greensummit-v2
tree <the tree the gates ran against>
gates pre-push-cargo-test pre-push-audit-rust
platform aarch64-macos
amont 1.9.0

-----BEGIN SSH SIGNATURE-----
…
-----END SSH SIGNATURE-----
```

This does **not** repeal "greengate does not run in CI". CI still never
executes greengate — the templates' `attest` step is
[`greenharness/greensummit`](https://github.com/greenharness/greensummit), which needs
nothing but `git` and `ssh-keygen`, and skips a test step only when *all four*
hold:

1. the signature verifies against `.forgejo/allowed_signers` (or your
   platform's path), a file **committed in the repository**, whose entry is
   pinned to the `greensummit` namespace:

   ```text
   you@example.com namespaces="greensummit" ssh-ed25519 AAAA…
   ```

2. the attested **tree** is byte-for-byte the tree CI checked out — not
   the commit hash: a reword keeps its attestation, a single changed byte
   loses it, and a PR merge commit whose tree drifted from the tested tip
   never skips;
3. the step's own gate is **named** in `gates`. The list holds only checks
   that PASSED — `Warned` and `Unavailable` never appear, because "could
   not run" is not "passed" — so a CI step with no local mirror (an e2e
   suite, an image build) is never skippable by construction. A push gate
   that passed under `warn` is left out too, and the push says
   `not attested (warn): … — CI will run`: an advisory gate may read more
   than the tree (decisions' `follow-ups` gate reads `origin/main`), and an
   attestation never expires. A tree gate is listed from its commit-time
   proof, as before;
4. the attestation's **platform** is the platform asking. A pass is a pass
   *on something*.

### A matrix asks the fourth question for you

`cargo test` green on an arm64 Mac is no evidence at all about the Windows
leg of a matrix — and a mechanism that let one laptop retire three
platforms' CI would be the unsound version of this whole idea. So the note
records where the suite ran, and `greengate attest covered` defaults to
requiring that platform to equal the verifier's own:

| leg | attestation says | outcome |
|---|---|---|
| `macos-latest` | `platform aarch64-macos` | skips — that suite really ran here |
| `ubuntu-latest` | `platform aarch64-macos` | runs |
| `windows-latest` | `platform aarch64-macos` | runs |

No per-leg configuration: every leg runs the same one-liner and only the
matching one finds anything covering it. greengate's own CI is the worked
example — a laptop push retires the macOS leg's `cargo test` and leaves
the other two exactly as they were.

For a suite whose result genuinely does not depend on where it ran — a
pure-JS unit run, most pytest suites — the workflow says so, once, in a
line that is committed and reviewed like any other:

```yaml
- id: attest
  uses: greenharness/greensummit@9a54c1db68fc641e123f91fbb98a715bba5474ab # v2.0.0
  with:
    platform: any
```

That is a claim about the suite, so make it where the suite is defined
rather than on the signing side: the machine holding the key should not
get to decide that its results travel.

### Reading the result

The action publishes two outputs. Use `gates`:

```yaml
- run: cargo test --workspace
  if: ${{ !contains(fromJSON(steps.attest.outputs.gates), 'pre-push-cargo-test') }}
```

`gates` is a JSON array, and `contains` over an array matches **elements**.
The other output, `covered`, is the same names as a string, where `contains`
matches **substrings** — so a gate named `pre-push-cargo-test-slow` satisfies a
check for `pre-push-cargo-test` and skips the real suite. `covered` is kept
only for workflows written against the older inline templates; new ones should
not use it.

Everything is fail-open, and the action says why it found nothing rather than
leaving you guessing:

```text
greensummit: attested on aarch64-macos, this leg is x86_64-linux
greensummit: no attestation found for tree 9f2a1c…
```

If you would rather not depend on an action, `greensummit covered` (`cargo
install greensummit`) is the same verifier as a binary, and `greengate attest
covered` runs it too, through the `greensummit` library greengate links (decisions
ADR-0037), for CI that is neither GitHub nor Forgejo. All of them answer to
the format in
[`SPEC.md`](https://github.com/greenharness/greensummit/blob/main/SPEC.md).

Origin is the source of truth. `greengate attest covered` treats the local
`refs/notes/greensummit` as a mirror of origin's: deleting that ref on
origin revokes every attestation it held — the next `covered` in any clone
deletes its copy and prints how to undo that — and an origin that cannot be
reached covers nothing, with the reason on stderr. The spec in
`.github/greensummit-inputs` may mark a path with a leading `?` (`?build.rs`): it
may be absent, and the gate re-runs the day it appears.

What signs is the machine that ran the tests, so the trust statement is
exactly "whoever holds `greengate.attestKey` vouches for this tree" — the same
trust you extend by pushing at all when you are the only committer. On a
team, that key is a shared authority: hand one to each developer (one
`allowed_signers` line each) or accept that any holder can mint "tests
passed". And the failure doctrine is the gate stamps' own, one direction
only: no note, an unknown format version, a foreign or tampered note, a
mismatched tree, a signer CI never heard of — every one of them reads as
"no attestation", and no attestation means CI **runs the tests**. The
mechanism can only ever save a redundant run; it cannot skip a check that
did not happen. `--no-verify` skips pre-push entirely, mints nothing, and
CI quietly does the full job — which is the backstop doing exactly what it
is for.

### A gate the busy host deferred

Under `set onBusy defer` (ADR-0013), a heavy gate whose host slot did not
free in time is deferred: it does not run locally and is never attested, so
the attest step leaves it out of `gates` and the CI step runs it, exactly as
for a gate that was never run. Nothing in CI changes. What a repository owes
is the promise behind the line: every heavy gate it may defer has a CI step.

## Reusing a result when only plans changed: declared inputs

Every cache above is keyed by the whole tree, so a commit that changes only
`docs/plans/*.md` — the plan that opens a branch and the closing commit that
records its verification — misses all of them. `.github/greensummit-inputs` lets a
repository say what each gate reads; a result is then reused on any tree whose
declared paths are byte-identical to the ones it passed on (attest's
[input fingerprints](https://github.com/greenharness/greensummit/blob/main/SPEC.md)).
Both halves use the same fingerprint, from one module
(`crates/greengate-runtime/src/attest_inputs.rs`):

- **CI** verifies the signature as before, but on the fingerprint.
- **The local hooks** file each gate's stamp under its fingerprint too, in
  `refs/notes/greengate-gate-inputs`, and honour it at pre-commit (judged on the
  *staged* tree, so partial staging is judged on what is committed) and
  pre-push. Never run `git notes prune` on that ref: its keys are not objects.
  A gate the spec does not declare keeps the whole-tree behaviour, and so does
  every gate when the spec is missing, invalid or ambiguous. The token's
  identity (command, tool, greengate version) still has to match.

The grammar cannot exclude paths, so a declaration is only as good as its
completeness: a gate that omits something it reads is skipped wrongly the day
that something changes. `greengate attest check-inputs --require <gate>…` (run by
`make check`, gates listed in the Makefile's `ATTEST_GATES`) fails unless each
named gate declares every tracked file, by real ancestry: `crates/foo` never
stands for `crates`, and one gate is never rescued by another. Only
`docs/plans/` is exempt, and the spec itself, `.gitattributes` and
`.gitmodules` are always part of a fingerprint. Exit 0 covered, 1 something is
not covered, 2 no usable spec; it is the opposite of `covered`, which fails
open. A new top-level path or `docs/` child therefore fails the check until it
is declared for every gate — a deliberate cost of a skip nobody has to trust.

### With no declaration: the canonical tree

A repository that declares nothing needs nothing: since amont 1.56.0 the same
reuse works with no `greensummit-inputs` file, on attest 1.5.0's
[canonical tree](https://github.com/greenharness/greensummit/blob/main/SPEC.md).
The canonical fingerprint is that of the tree with the *content* of the
top-level `docs/plans/` left out and its *existence* kept, so a closing plan
commit reuses every gate while a plan added, deleted or renamed, or any other
path changed, does not. Nothing is declared, so nothing can be under-declared
and no completeness check is needed.

- **The push** adds `canon <fp>` to the signed block and files the block under
  the canonical key in `refs/notes/greensummit-inputs` (a repository with a
  valid spec keeps its `input` lines and gains the `canon` line).
- **The local hooks** file each gate's stamp under the canonical fingerprint
  too, in `refs/notes/greengate-gate-inputs`, and honour it at pre-commit and
  pre-push. A repository with a spec that is valid keeps its declared route; one
  whose spec is invalid, ambiguous or unlistable gets neither route, and the
  gate runs.
- **The cost of the exemption:** a gate that reads the *contents* of a plan (a
  formatter or linter over the whole tree, a link checker) would be skipped on a
  plans-only change. Ignore `docs/plans` in that tool's configuration, or opt
  the repository out with `set planExempt off` in `greengate.conf` (see
  [configuration](configuration.md#greengateplanexempt--reusing-gates-across-a-plans-only-commit)).

### In CI: verify, run what is uncovered, sign what passed

`ci.yaml` splits the work in three so that no job that runs the test suite
holds the key:

1. **`verify`** always runs `make attest-inputs` (an undeclared new file
   changes no fingerprint, so only this catches it), then asks attest's
   verifier once per platform which gates a signature covers, and prints one
   plain line per gate: `<gate>: skipped, a signature covers this tree's
   declared inputs (ADR-0024)` or `<gate>: running, no valid signature`. It
   names no commit: a signed payload identifies a tree. A `schedule` run
   covers nothing.
2. **The heavy jobs** (`rust`, `msrv`, `deps`, the `test` legs, the Windows
   `cargo test` step) run only when uncovered. `test` takes its matrix from
   `verify`, because a job-level `if` cannot see the matrix. The Windows
   installer and end-to-end steps always run: they install the latest
   published release, an external input no fingerprint captures. A job that
   passed writes a result file (gate, platform, tree) and uploads it.
   The load scenarios (`make test-load`) are the `load` job, gates
   `ci-load-ubuntu` and `ci-load-macos`.
3. **`sign`** is the only job with the key. It signs the gates `verify` reused
   from a pull request (below), and a result only when it
   succeeded, names the tree `sign` itself is standing on, and names the
   platform the workflow declares for that gate (`scripts/ci-attest-sign-plan.sh`),
   one block per platform. It runs on `push` and on same-repository pull
   requests, never for a fork (no secret), never for a pull request labelled
   `no-pr-sign`, and never on `schedule`. A branch
   push runs through `pull_request`, so that is where a branch's signatures are
   made; the merge to `main` finds them again because the declared inputs are
   unchanged.

### Reusing a pull request's run

A pull request's passing leg proves the tree it checked out. When the push to
`main` checks out that same tree, the leg need not run again (decisions
ADR-0110), even where no signature was made: `sign` waits for every leg, so a
pull request merged while one hung, or one labelled `no-pr-sign`, leaves
none. greensummit's
[`reuse/`](https://github.com/greenharness/greensummit/tree/main/reuse)
sub-action does both halves:

- the leg's **last step** records the gate it passed, with a hash of its
  command (`mode: record`, on success only);
- **on a push to `main`**, the same gate is asked back from the merged pull
  request's run of the same job. A signature is asked first.

The run says which happened, one line per gate:

```text
ci-rust: skipped, reused rust from run 50828000093 (ADR-0110)
ci-msrv: running, no valid signature; not reused: no merged pull request …
```

In greengate's `ci.yaml`, `verify` does the asking and `sign` signs the reused
gates. In the GitHub templates the suite job asks for itself, its check steps
are skipped, and `sign` signs `ci-main-<lang>` as if they had run. Both reuse
in `maintenance` only. A template's gate line is the job's check commands
followed by the tool versions, so another version runs the checks: keep it in
step with the steps when you edit them. The job needs `actions: read`,
`checks: read` and `pull-requests: read`. A read that fails, or times out,
runs the checks. GitHub only: Forgejo has no check run to read.

greengate's own legs compare the command, not the version of each linter
installed on the runner, as a signature does not either.

**Stopping it.** A red `main` on a gate that an earlier run reused on that
tree means the reuse missed a failure. Whoever handles the red run turns it
off the same day, with no commit:

```sh
gh variable set CI_PR_PROOF_REUSE --body off --repo <owner>/<repo>
```

Then:

- hold releases until a push run on `main` shows that gate running and
  passing. The signature made from the reuse outlives the switch and covers
  every tree with the same inputs, so the fix must change one the gate reads;
  when the cause was outside the repository (a runner image, a service),
  change the workflow file, which every gate reads;
- file a ticket to revisit ADR-0110;
- once the cause is fixed, `gh variable delete CI_PR_PROOF_REUSE --repo
  <owner>/<repo>`.

greengate's weekly `schedule` run reuses nothing. The templates have no such
run: a miss there is seen when a later change fails on the same behaviour.

**Auditing a commit.** In greengate, run every gate again on a commit of
`main`, with no signature and no reuse: after a red `main` on a reused gate, or
to confirm a reused or signed verdict.

```sh
gh workflow run ci.yaml --ref main -f sha="$(git rev-parse --verify "<commit>^{commit}")"
gh run list --workflow ci.yaml --event workflow_dispatch
```

The input is the full SHA of a commit on `main`, dispatched from `main`;
anything else fails the run.
The run is named `audit <sha>`, but it and its checks attach to `main`'s tip.
Only the workflow YAML is the tip's: the scripts and the `Makefile` are the
audited commit's. So an older commit may run its own script, which also runs
every gate but says `running, no valid signature`, and a commit that lacks
something the YAML calls fails. Two jobs judge against today, not the
commit's date: `excerpt-fixtures` compares with greenbelay's current `main` and
can go red on an older commit; `audit` reads today's advisories and warns.

An audit signs nothing, records no signature and counts for no release.

### Which event proves what

A tree is tested once per platform, at the cheapest point that still stops
a bad release (decisions plan 2026-10-17-amont-ci-proves-platforms-once):

| event | runs |
|---|---|
| pull request | Linux: `rust`, `msrv`, `deps`, `hooks (ubuntu)` |
| push to `main` | what the pull request deferred: `hooks (macos)`, the Windows `cargo test`, both `load` legs, each skipped where a signature covers the tree; a leg the pull request did pass on this tree is skipped by reuse |
| tag | nothing new: the release waits until every gate is attested for the tagged tree |

A pull request runs macOS, Windows and `load` too when it changes something
platform-specific (`scripts/ci-platform-touched.sh`). That means the
workflows, the CI scripts, the cargo test runner (`scripts/test-tmpdir.sh`), the toolchain or dependency tree, the installers,
`npm/`, `templates/`, or a product source file with a platform `cfg`. Adding
the `full-ci` label also runs everything. A deferred gate says so in the
`attestations` summary: `<gate>: deferred to the push to main`. A platform
can therefore go red on `main` after a green pull request; that is fixed
forward, and no release ships until it is green.

The trust is the trust of write access: the workflow and the scripts `sign`
runs come from the ref under test, so whoever can push a branch can edit them,
and `allowed_signers`, and any job running that code could upload an artifact
under any name. The split is separation of duties (a test job holds no key and
signs nothing); against a hostile pull request the guarantee is write access. `.github/CODEOWNERS` states that intent.
A signature made with a key added in a pull request covers nothing on `main`,
whose own `allowed_signers` decides.

A tracked file that configures a gate (`greengate.conf`) must be a declared input
of that gate, or a change to its scope would be invisible to the fingerprint:
a gate whose declaration omits a tracked `greengate.conf` is not offered the
fingerprint route at all, and keeps the whole-tree behaviour.
Settings outside tracked files are not in any fingerprint; they were not in the
whole-tree key either.

## Skipping lint: tree gates

Test gates are signed from `pre-push`. Lint and format are different: the
pre-commit linters see staged files only, so their pass says nothing about
the whole tree. A **tree gate** (a `tree` line in `greengate.conf`) runs the
whole-tree command at commit, beside the other checks, and its pass is
attested as `tree-<name>`:

```yaml
- id: attest
  uses: greenharness/greensummit@9a54c1db68fc641e123f91fbb98a715bba5474ab # v2.0.0
  with:
    anywhere: tree-eslint     # formatting and lint do not depend on the platform

- name: Lint
  if: ${{ !contains(fromJSON(steps.attest.outputs.gates || '[]'), 'tree-eslint') }}
  run: npm run lint
```

### Command parity

An attestation names a gate, and a gate is worth only the command behind
it. So the CI step must run **exactly** the gate's normalized declaration:

- the declared command;
- with `{cache}` removed;
- then a dangling trailing `--` removed;
- then whitespace collapsed.

`tree eslint eslint * attest npm run lint -- {cache}` requires
`run: npm run lint`. Tool resolution is part of the command
(`uvx ruff@0.16.0`, `uv run`, `npm run`), so CI and the laptop resolve the
same tool. One gate proves one command: two CI steps (`ruff check` and
`ruff format --check`) are two gates.

`greengate tree-parity` (and the `pre-commit-tree-parity` check) enforce this. It
fails closed on a gated step it cannot read with certainty:

- a block scalar, an anchor or alias, a quoted form with escapes, or
  `${{ }}` in `run:`;
- a step-level `env:` or `shell:`, or a `working-directory:` the gate does not
  declare as `cwd=`;
- any `env:` or `defaults:` the job or workflow hands down.

The one inherited setting it accepts is `defaults: run: shell: bash`, and only
for a simple command: no pipe, list, redirection or substitution. There,
bash's `-e` and `pipefail` cannot change the verdict. Run
`greengate tree-parity` as an ungated CI step, so a drift committed with
`--no-verify` still fails.

A step skipped on a built-in test gate (`!contains(…, 'pre-push-cargo-test')`,
and likewise `pre-push-go-test`, `pre-push-pytest`, `pre-push-run-tests-js`)
is compared with that gate's local command, and a difference is a
**warning**, never a failure: CI is skipping a step on a signature of a
different command. The equivalences it accepts:

- `cargo test`, with `--workspace` and `--all-features` optional;
- `go test ./...`;
- `pytest`, `python -m pytest`, or `uv run [--no-sync|--frozen] pytest`;
- one of `typecheck`, `test:unit` or `test`, through npm, pnpm or yarn.

`-q` and `-v` are ignored. Anything else differs: a coverage floor, `-race`,
`--locked`, a package subset, a `make` target, a pipe. A check only CI makes
belongs in a step that is never skipped.

The push gate also defers to the stamps of a blocking `pre-commit`
declaration of the same name (`pre-commit cargo-test … block <command>`; for
the npm gate, the script the step runs, as `pre-commit test:unit`), so that
command earns the signature too. The step is compared with it as well,
token for token, `-q` and `-v` aside, and a difference is one more warning
naming the declaration's line and both commands. A step whose words carry
shell syntax (quotes, `$`, globs, braces, `#`) differs even when the text is
equal: its shell rewrites them, a declaration runs them as written. The
declaration is read from the manifest alone, so a config severity override
or a `skip` line does not hide it: `amont run --stamp pre-commit-<name>`
stamps through a skip. There is no per-step suppression; the fix is to make
the two commands the same.

## The provenance record (not a skip)

Next to its attestation, a push can publish a second signed note,
`refs/notes/greengate-provenance`: what the push carried besides its tests, the
plan it implements and the verdicts given on it (decisions ADR-0036). amont-agent
writes the unsigned payload when its implementation-review hook passes a
push with a plan; greengate's pre-push signs it with the attestation key under the
namespace `greengate-provenance` and publishes it by tree and by commit, with the
same append-and-push loop as attestations. The format is the attest SPEC's
`greengate-provenance-v1` section.

CI never reads it, and no step is skipped on it. `amont-agent shipped <plan>`
does: it lists each pull request a plan shipped in, its merge commit, its
release, and the record that went out. A repository's `allowed_signers` must
list the namespace (`namespaces="greensummit,greengate-provenance,amont-provenance"`) for a record
to verify.
