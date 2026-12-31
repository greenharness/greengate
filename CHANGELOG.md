# Changelog

What an upgrader gets, in sentences. Each [GitHub
release](https://github.com/greenharness/greengate/releases) carries the
mechanical pull-request list too, generated; this file is the part a human
wrote, and the release workflow refuses to tag a version whose section is
missing here.

## Unreleased

minor: the JS CI templates' `evidence` job is built from the shared `main note` and `main verified` blocks, as the Rust, Go and Python ones are, and a release in `rnd` now waits for main's signed `ci-main-js` note alone, like every other language and like `maintenance`: it no longer waits for the `greensummit/main-tests` status first (the note is signed only after main's run passed, so the status added no evidence, ADR-0087), and the job no longer needs `statuses: read`. `greengate ci-snippets` no longer knows `release evidence` and `verified gate`: a JS workflow that carries them gets the unknown-name warning; copy the `evidence` job from the new template, or revert your copy of the templates to go back.

## v6.28.0

minor: `greengate ship` takes its turn in the merge line of the base branch (`refs/merge-turn/<base>`, kept by the merge-when-green skill's `merge_turn.py`): it waits while another pull request holds the turn, exits 75 at the `--wait` cap with its place kept for 30 minutes, and leaves the line once it has merged. A repository with no line, a host without the script and a line that cannot be read merge as before. `greengate.ship.merge-turn` names another script, or `off`.

## v6.27.0

A push of the merge line (a parentless empty-tree commit to `refs/merge-turn/<base>`, as the merge-when-green skill's `merge_turn.py` makes to keep the line of PRs waiting to merge) owes no push gate, as a ticket-id reservation does: pre-push drops such refs before judging, so a push of the line alone is neither refused nor gated. Any other ref, and any commit with a parent or a non-empty tree under that namespace, is judged as before.

## v6.26.0

`greengate ship` refuses to merge a head that does not contain its base's tip: before each merge request it fetches the base and asks `git merge-base --is-ancestor`, and a head behind it ends exit 12 `behind` with the rebase, `greengate land --force` and the re-run as `next:` lines (greengate ADR-0032). An unanswered check ends 11 `unreadable` (12 `rejected` after a refused request). After a lost race with a sibling merge, the next round therefore usually ends `behind` instead of merging.

`greengate land --wait <receipt>` keeps the shared wait contract (ADR-0114) with its land exits unchanged: `--max-wait SECONDS` sets the cap (default 540, refused above 570, 0 reads once; `--wait` already carries the receipt), a wait whose cap ends with the worker still running exits 75 with `rerun: greengate land --wait '<receipt>'` as the last stderr line (also at 130 and 143, when SIGINT or SIGTERM stops the waiting and never the land), polling is 5 s growing by 1.5 to 30 s with 20 % jitter instead of a fixed 2 s, and `--json` prints one object (verb, target, state, exit, elapsed_s, cap_s, polls, detail, rerun). A wait without `--max-wait` no longer runs forever.

The Rust, Go and Python CI templates, on GitHub and on Forgejo, now carry the project-mode `mode` job the JS templates had: in `rnd` a pull request runs only `mode`, which posts `greensummit/push-gate`, and each push to main runs the suite, labels each failing test `new since <sha>` or `still failing since <sha>` and posts `greensummit/main-tests`. The labelling is now one shared POSIX `sh` and `awk` block, `main-tests labels`, fed by a per-language extractor (`failing tests rust`, `go`, `python`, `js`), and the JS templates use it too; `greengate ci-snippets` knows these five new names, prints its known names one per line, and keeps `red-main labels` embedded but deprecated until ticket-vision moves off it. A `v*` tag reuses main's signed evidence as before. The first main run after the switch says `new (no baseline)` once.

## v6.25.2

patch: the CI signing step downloads each gate result by its exact artifact name, so what an artifact holds can no longer name another gate: the flat-file fallback of 6.25.1 is gone and only `<artifact>/<file>` is read.

- Host slots: with automatic sizing, a second heavy job now starts beside the
  first once 60 s have passed since the last admission, whatever the one-minute
  load, unless the host is under memory pressure. The third keeps the load test.
  `git config --global greengate.hostSecondSlot 0` turns it off
  (docs/configuration.md). In the slots crate, `Sizing` gains `AutoLoad`;
  `Probe`, `WaitedBy` and `HostSizing` are now `#[non_exhaustive]`.

patch: `greengate ship` and `greengate ci wait` read a Forgejo status page that answers `"statuses": null` as an empty page, instead of failing with "response has no usable statuses" on a pull request whose statuses fill the first page.

## v6.25.1

patch: the CI signing step signs a result that download-artifact unpacked with no directory of its own, which it does when only one result exists (every other gate reused). v6.25.0 was never published for that reason: this release carries it.

## v6.25.0

`greengate land --tag v<x>` (and `--detach`) now refuses a `v*` tag whose commit is not on the default branch's first-parent line, naming the merge commit to tag instead; `greengate.releaseBranch` names another release line, or `any` turns the check off.

- The GitHub CI templates skip, on a push to `main` in `maintenance` mode,
  the checks the merged pull request passed on the same tree, and sign them
  (ADR-0110). The suite job now needs `actions: read`, `checks: read` and
  `pull-requests: read`. greengate's own CI does the same per leg.

- `greengate ship` no longer exits 12 `conflicting` at its first read on a
  pull request Forgejo is still re-testing: it reads it up to 3 times, about
  5 s then 7.5 s apart. A real conflict is reported about 12.5 s later, unless
  GitHub already reads it `DIRTY`.

- The `sign evidence` CI block parses in bash again: the apostrophe in its
  `GATE` hint made it a syntax error with `GATE` set, and garbled the hint with
  it unset (never in a release). Re-run `greengate ci-snippets` on a copy taken from `main`.

- The go CI templates' format step now fails when `gofmt` is missing or cannot
  run; it passed before. If you copied a go template, replace the step's command
  with `out=$(gofmt -l .) && test -z "$out"`. A `.go` file that `gofmt` cannot
  parse, a fixture under `testdata/` included, now fails the step too.

- A command run by `greengate slot run --detach` no longer sees
  `GREENGATE_SLOT_DETACHED`. A `slot run` inside it that queues on its own now
  waits to its own `--wait` instead of ending on the detached worker's stall
  window. It also follows the foreground rules: a `--wait` above 570 s now exits
  2, even under a held slot.

- `greengate ship` waits up to 300 s for a Forgejo merge instead of hanging up
  after 25 s, which made Forgejo abort the merge and could leave the pull
  request answering 405. Give the call a 600 s timeout whatever `--wait` is. On
  Forgejo, checks that turn green after about 240 s now end exit 75 with the
  `rerun:` command, which merges at once.

- `greengate land` now lands a branch behind its base when `git merge-tree` is
  clean and the base changed no path the branch changed since the fork point
  (ADR-0031). It says so on stderr, the JSON carries `trial_merge`, `base_sha`
  and `overlap`, and the land journal records a `behind-base-accepted` line
  once the push is accepted. A conflict, an overlap or an answer git did not
  give still refuses with `behind-base`, now naming the overlapping paths or
  the missing answer.

- `greengate land --tag v<x>` now refuses when the lookup of the release line's
  ref errors or times out; it pushed the tag unchecked before. A ref that does
  not exist behaves as before.

- Host slots read relais's session from `GREENLIFT_SESSION_ID` as well as
  `RELAIS_SESSION_ID`, ahead of its rename to greenlift.

## v6.24.0

The CI templates no longer float the tools they install: `govulncheck` is
installed at `v1.11.0`, and Node is `26` (`node-version` and the Forgejo
`node:26` image). The GitHub Go template reads the Go version from
`go.mod` (`go-version-file`); the Forgejo one keeps `golang:latest` as a
launcher, declared a float in a comment. A copy made
before keeps what it has; copy the new lines to take the pins.

`pre-push-pull-rebase`'s advisory for a default branch that moved ahead now names `git rebase <remote>/<default>`, then `greengate land --force`, one per line, instead of `git merge <remote>/<default>`, matching `land`'s own `behind-base` refusal (patch).

A push that only deletes a `v*` tag is no release: `pre-push-audit-*` runs the branch audit (findings warn), so no release judgement rests on `.greengate-audit-waivers` and the push cannot be refused for what the working tree holds (patch).

A `v*` tag push audits the tagged commit only: when the checkout's `HEAD` is not the tagged commit (or the tags name different commits), the audit refuses and says to push from a checkout at the tag, instead of pairing this checkout's lockfile findings with the tag's waivers (patch).

A refusal for a push of a `v*` tag beside a tag whose object is not in this repository names only the commits that exist, never the all-zero placeholder (patch).

The tag audit run from a subdirectory of the checkout now sees the repository's root lockfiles: `git ls-files` listed only the current directory, so `audit-js` found nothing there and a `v*` tag with shipped vulnerabilities passed silently (patch).

A release whose tagged commit's `.greengate-audit-waivers` cannot be read now says the read failed, with git's reason, and no longer says the file is missing or to commit it; the release is still refused (patch).

A `v*` tag in a `maintenance` repository no longer re-runs the suite in the CI templates: the JS templates' `sign` and `evidence` jobs now run in both modes, and the Rust, Go and Python templates gain a `sign` job (gate `ci-main-<lang>`) and an `evidence` job that waits up to 45 minutes for main's signed note and refuses a tree main never signed. Existing consumers need the `ATTEST_SIGNING_KEY` secret and a `ci@main` line in `allowed_signers` (see docs/ci.md); `greengate ci-snippets` knows two new blocks, `main note` and `main verified`; to go back, revert your copy of the templates (minor).

The CI templates pin `actions/checkout` v7.0.1, `actions/cache` v6.1.0, `actions/setup-node` v7.2.0, `actions/setup-go` and `actions/setup-python` v7.1.0, which run on Node 24 (patch).

`greengate ship` merges a green pull request that lost a race with a sibling merge: on a Forgejo 409 or 405 "try again later" (GitHub: 405 "Base branch was modified"), or a re-read that shows it not mergeable while the forge re-tests it, it re-reads and asks again, up to 3 rounds 5 s then 7.5 s apart, each request pinned to the judged head and read back. Exit 12 after it means three refusals in a row (patch).

`pre-commit-ci-snippets` now honours a `severity pre-commit-ci-snippets block` line: a drifted copy it does not rewrite (fixing off, or a file with unstaged changes or untracked) is reported as a failure, so `block` refuses the commit. At the default `warn` the commit still goes through, and its summary now adds `1 check(s) reported a problem but are set to warn: pre-commit-ci-snippets`. Until now the check always warned, so a raised severity had no effect (patch).

The Rust, Go and Python CI templates now mark their `sign evidence` block, so `greengate ci-snippets` checks a copy of it; the block reads its gate from a `GATE` env var set on the step (`ci-main-js`, `ci-main-rust`, `ci-main-go`, `ci-main-python`) instead of naming `ci-main-js`. A copy of the old JS block differs once: run `greengate ci-snippets` to rewrite it and add `GATE: ci-main-js` to the step `env:`; to go back, revert your copy of the templates (patch).

## v6.23.0

`greengate land` (plain, `--force` and `--detach`; not `--tag`) now refuses a branch whose base (`<remote>/HEAD`, `<remote>/main` or `<remote>/master`) is not an ancestor of HEAD, before any gate runs: exit 1, JSON `status: "refused"` and `reason: "behind-base"`, with `pushed`, `dst`, `base`, `behind`, `conflicts` (the paths `git merge-tree` reports), an advisory `carry` (`yes`, `no` or `unknown`: whether the implementation review will carry over the rebase) and `next` (`git rebase <base>`, then `greengate land --force`). The real land fetches the base first and skips the check, with one stderr line (`behind: null`, `base_check: "skipped"`), when it cannot; `--dry-run` never fetches. Each refusal appends a line to `<git-common-dir>/greengate/land-journal.jsonl`. `land` also accepts `--quiet`, which hides the `fetching <base>` progress line (minor).

## v6.22.0

`greengate ci wait (--pr N | --sha S | --run ID) [--wait SECONDS] [--json]` waits for a CI run, or a commit's checks, on GitHub and Forgejo under the shared wait contract (cap 540 s, refused above 570); exits 0 passed, 10 red (names the failing job), 11 blocked, 75 pending at the cap (last stderr line `rerun: <command>`), 3 not found, 1 environment, 2 usage.

`greengate ship --wait` keeps the shared wait contract (ADR-0114): the cap defaults to 540 s and is refused above 570, pending at the cap exits 75 (it was 11, which is now blocked or unreadable only) with `rerun: greengate ship <pr>` as the last stderr line (also at 130 and 143), polling is 5 s growing by 1.5 to 30 s with 20 % jitter, and `--json` gains verb, target, state, exit, elapsed_s, cap_s, polls, detail and rerun beside the former keys. Callers that re-run on 11 must re-run on 75.

`greengate slot run` keeps the shared wait contract (ADR-0114, ADR-0028): the cap flag is `--wait SECONDS` (`--max-wait` stays as an alias), a foreground cap above 570 is exit 2 (it was unbounded: pass `--detach` for a longer wait), a wait that ends at 75 prints `rerun: greengate slot run … -- <cmd>` as the last stderr line (the old `rerun with: … --detach -- <cmd>` is now `or detached: …` above it, and the worker prints the rerun line too), SIGINT while queued exits 130 like SIGTERM exits 143 with the same line, and `--json` prints one object on stdout when no command ran. A command's own 75, 10 and 11 and the verb's 74, 129 and 128+signal are unchanged.

`greengate ship --wait` keeps the whole verb under the Bash tool's 600 s: the pre-merge re-read and the merge request start only while their forge calls (25 s each, with the verify read) still fit before 595 s. When no room is left the verb ends 75, nothing merged, with `rerun: greengate ship <pr>`; the rerun finds the checks green and merges. Every other exit is unchanged.

`greengate ship` with no argument on a branch that has no pull request now exits 3 (unknown target, ADR-0114) instead of 1, with `--json` status `unknown`. A lookup that fails for any other reason (credentials, network, an unreadable list, a detached HEAD) still exits 1. Callers that treat 1 as "no pull request" must handle 3.

A detached `greengate slot run --detach` worker now ends on a stalled line: no admission anywhere and no move in its place for 300 s (the crate's stall rule; `GREENHARNESS_SLOT_STALL_S` is its test seam). Its ceiling is raised from 1800 s to a 3600 s safety bound, so a worker in a moving line waits past half an hour instead of ending `exited 75` at 1800 s (host-slot-admission t41 saw one end that way while 6 hook waits were admitted). Both ends exit 75 in the log; the log line says which, and a ceiling at the default reads `(detached default)`. A foreground `slot run` is unchanged: no stall window, it waits to its `--wait` (ADR-0022 and ADR-0028, amended 2026-12-19).

A push of a ticket-id reservation (a parentless empty-tree commit to `refs/programmes/ids/<slug>/<pair>`, as `relais programme new-ticket` makes) owes no push gate: pre-push drops such refs before judging, so a reservation-only push is neither refused nor gated. Any other ref, and any commit with a parent or a non-empty tree under that namespace, is judged as before.

## v6.21.0

`greengate commit <path>… -m <subject>` stages the named paths, commits exactly them, checks the subject (prefix, no emoji, at most 50 characters) and that HEAD advanced, and prints the sha and `--stat`; exits 0 committed, 10 refused, 11 a hook rejected it, 12 HEAD did not advance, 1 environment, 2 usage; `--json` for the machine reading; `--trailer` is added only for an origin owner in `greengate.commit.ownOwners`.

## v6.20.0

`greengate ci-snippets [--check] [--root <dir>]` compares the marked `# >>> greengate <name>` blocks of a repository's `.github` and `.forgejo` workflows with the copies the binary embeds: `--check` exits 1 naming `<file>:<line>` and the block, a plain run rewrites the differing bodies atomically, an unpaired marker exits 3 and writes nothing (see docs/ci.md). The new built-in `pre-commit-ci-snippets` (warn, fixes with `greengate.fix true`, leaves a file with unstaged changes alone) reports the same difference at commit time, and the built-in count is now forty. The `pull-request mode` block of both `js.yaml` templates now reads its `deferred to main:` sentence from `DEFERRED_TO_MAIN` in the step's `env:` (default text `every job but this one`), so a consumer that edited the sentence in place gets the default text until it sets `DEFERRED_TO_MAIN`; the templates also point to https://greenharness.github.io/greengate/ci.html instead of `docs/ci.md`, and a new `sign evidence` marked block covers the `sign` job's last step.

A `platform=any` gate in a repository that says `set executor cluster` now leaves the laptop only when its `load5 / ncpu` is 0.75 or more, and runs here again below 0.5 (ADR-0024, superseding ADR-0016's "cluster first" for these gates). Each hook process says its placement once on stderr. `--cluster` and `greengate.rehearse.cluster` still pin a rehearsal to the cluster; `platform=x86_64-linux` gates are unchanged.

`greengate ship` behind mutual TLS now reads its client certificate from `SSL_CLIENT_CERT` when `greengate.ship.client-cert` is unset (the git config pair still wins), and a curl-backed forge request (anything but GitHub) that fails in TLS with no certificate configured now says to set `greengate.ship.client-cert` and `greengate.ship.client-key`, or export `SSL_CLIENT_CERT`, instead of showing curl's bare error (docs/ship.md).

`greengate rehearse --status` now says where a waiting `platform=x86_64-linux` gate of a queued cluster run is: an indented line `<gate>: place cluster  reason cluster-unavailable: lane quota full, waiting`, or `place deferred  reason deferred-to-ci: ...` under `onBusy defer` (relais's placement policy, homelab-offload t08/t40). A line with two leading spaces belongs to the record above it; these lines are for people, not an interface to parse, and the place is inferred from the queued phase, not read from the quota.

A trusted `greengate.conf` with no `set mode` line now runs in project mode `rnd` instead of `maintenance` (ADR-0111), and the stage says so on stderr with how to choose. A manifest that is missing, not trusted, unreadable, invalid or sets the mode twice stays `maintenance`, and the CI mode snippets read it the same way. Add `set mode maintenance` to keep running the tests at push.

This is a behaviour change: a trusted repository with no `set mode` line moves from `maintenance` to `rnd`, and a repeated or malformed mode line (including `set mode`, `set mode=rnd` and `set modes rnd`) is now `maintenance`.

## v6.19.0

The slot journal's `repo` is now the canonical path (`fs::canonicalize` on Unix; an unresolvable path is kept as written), through one function, `pub canonical_repo` in greenharness-slots, so one checkout is one repository in the journal; the holder `repo` in `greengate slots --json` is canonical too, which is a visible change. The journal now rotates by size: at 8 MiB a writer moves `waits.jsonl` to `waits.<at_ms>-<pid>.jsonl` (lock `waits.lock` beside it), keeps the newest 4 rotated files and removes older ones only past 24 h, and the promotion budget reads the rotated files of its window. Readers read `waits*.jsonl`, oldest first (see docs/host-slots.md). The t07 baseline script needs both changes: the glob for the rotated files and the canonical path (the old `amont` symlink path no longer matches new rows).

## v6.18.0

A pre-push gate that passes under `warn` is no longer named in the CI attestation, so CI runs its job instead of skipping it on a signed, never-expiring record (the reason a warn pass earns no stamp, f129). The push prints `not attested (warn): <gates> — CI will run` when it drops one.

`run --stamp` ends its report with one machine line, `greengate-states {"<gate id>":"<state>",…}`, where a state is `stamped`, `covered`, `failed`, `deferred`, `passed-under-warn` or `not-stamped`. A reader that must tell a warn pass (exit 4, not a failure) from another unstamped gate reads it instead of the prose (f185). A `warned` finding is `not-stamped`, never a pass.

`greengate changelog collect` keeps `changes/`: when the collected fragments leave it empty it writes an empty `changes/.gitkeep` (printing `kept changes/ (wrote changes/.gitkeep)`), so a gate input that names `changes` still resolves after a release; before, the directory was removed and the release PR needed a hand-added `.gitkeep`. A failed write exits 1 and names the `touch` that fixes it.

The CI templates under `templates/ci/` (and the snippets in `docs/ci.md`) pin every action to a commit sha with its exact tag as a comment, so a repository that copies one runs the code it copied: `actions/checkout` v4.4.0, `actions/cache` v4.3.0, `actions/setup-node` v4.4.0, `actions/setup-go` and `actions/setup-python` v5.6.0, `greensummit` v2.0.0. A test refuses an unpinned `uses:` line.

## v6.17.1

The generated AGENTS.md block no longer tells an agent whose tooling caps a foreground command to run a long land in the background (the greenbelay implementation-review hook refuses that, since the result is unknown when the call returns); it names the detached land and its `--wait` instead.

## v6.17.0

A `v*` tag push reads `.greengate-audit-waivers` from the tagged commit, not the checkout it starts from, so a tag lands from any clean worktree as the rehearsal judged it; without the commit in the repository the working tree is read as before.

`tree-parity` also compares a CI step skipped on a built-in test gate with the blocking `pre-commit` declaration of the same name, whose stamps the gate defers to, and warns when the two commands differ (a step matching only the built-in no longer hides a declaration that runs other tests).

`pre-push-run-tests-js` now says when dependencies are not installed: a package that declares `dependencies` or `devDependencies` with no `node_modules` or `.pnp.cjs` in it or any parent up to the repo root is refused before any script runs, with a line naming the install command its lockfile points at (a typecheck failing with "Cannot find module" no longer reads as a code error).

Added `greengate ship [<pr>] [--wait SECONDS] [--json]`, which waits for a pull request's checks, merges it pinned to the judged head through `gh` or `curl`, verifies the merge and fast-forwards the live checkout; see `docs/ship.md` for its exit codes and `greengate.ship.*` keys.

## v6.16.0

`greengate slot run --detach -- <cmd>` queues the command as a worker that keeps its place in line (max wait 1800 s), prints its log path and exits 0; the log ends `slot run exited <code>`. A `slot run` wait that ends now journals `why` (`slots full 3/3`, `load …`, `ramp`, `N ahead`). The readers of `waits.jsonl` (`greengate slots`, the relais journal reader) take unknown keys.

## v6.15.2

No code change: 6.15.2 carries 6.15.1's code and exists so the npm packages reach it. The 6.15.1 release reached GitHub, crates.io and the Homebrew tap, but its npm publish failed after Sigstore had logged one platform tarball, and npm cannot publish that version with provenance afterwards. `@greenharness/greengate` on npm goes from 6.15.0 to 6.15.2.

## v6.15.1

With `greengate.cluster.signer in-cluster`, a push now publishes the signer block a collect filed for the pushed tree even when this machine ran no gate of its own, so a `platform=x86_64-linux` gate the laptop skips reaches CI's `x86_64-linux` leg as `cluster-signer@x86_64-linux`.

## v6.15.0

- **A gate can be declared `platform=x86_64-linux`, and the detached cluster
  lane runs it in a pod of the size it asks for.** Write `platform=x86_64-linux
  cpu=4 memory=8Gi cargo test` (`cpu=` is 1 to 4 whole CPUs, `memory=` 1Gi to
  8Gi, defaults 2 and 4Gi). The lane runs it with `TMPDIR=/cache/tmp` beside
  `target/`, in the foreground under tini, and the in-cluster signer signs its
  pass as `x86_64-linux` (ADR-0104). Such a gate never satisfies this machine's
  own gate from a cluster token (ADR-0015), and a host that is not Linux does
  not run it: it prints `greengate: <id> skipped: needs x86_64-linux (host: ...)`
  on stderr and skips it (inert, never passed). `greengate list --json` gains `platform`, `cpu` and
  `memory_gib`. A gate with `platform=any` is unchanged, and a pending record
  written before this release still reads. A command whose first word is
  `cpu=...` or `memory=...` is now read as a size and refused without
  `platform=x86_64-linux`.

## v6.14.0

- **`greenharness-slots` journals what an admitted waiter waited for.** Each
  `admitted` row of `waits.jsonl` gains `"reason"` (the cause that took the
  most time: `behind`, `full`, `load`, `ramp` or `none`) and `"behind_ms"`,
  `"full_ms"`, `"load_ms"`, `"ramp_ms"`, the milliseconds spent under each.
  The time between one non-admitting poll and the next is charged to the
  reason the first gave, so a waiter that stood behind others and then on the
  ramp is not recorded as ramp-only. A `handed` row (a wait of nothing), a
  `now` row and a `timeout` row carry none of the fields, and an absent
  `"reason"` means not measured, not `none`. New public items: `WaitedBy`,
  `Lease::waited_by` and `WaitContext::waited_by`. Old rows and old readers
  are unchanged: the fields are additive.

- **A rehearsal no longer takes a tree stamp for an audit (#673).** Its
  last "anything left to run?" check took a gate stamp on the tree as proof
  for an audit gate, while the push hook answers an audit only with a record
  younger than `greengate.auditMaxAge`. Once a stamp outlived its record,
  `rehearse` and `land`'s pre-stage ran nothing, printed `went to the cluster
  ()`, and the hook refused `evidence-missing` on every land. The check now
  applies the audit rule, so the owed audit runs and writes a fresh record,
  and a rehearsal with nothing left to send says `every gate is already
  vouched for`.

## v6.13.0

- **`greenharness-slots` adds `refused_line_with`, so a caller names its own
  survey command, or none (f27).** `refused_line(bin, marker)` ends the
  `bare`, `dead_pid`, `slot_free`, `io` and `bad_record` hints with
  `see: <bin> slots`, which is right only for greengate: relais has no
  `slots` command. `refused_line_with(bin, survey, marker)` takes the survey
  command separately; with `None` (or a blank one) those hints are the reason
  alone, so a tool's line names only its own commands (ADR-0073).
  `refused_line` keeps its signature and its output, and greengate's lines
  read as before. relais switches to `refused_line_with("relais", None, …)`
  once it requires this release.

- **`audit-python` audits a requirements file beside its direct references
  (f29).** Since f142, one `-e .`, `name @ url`, path or archive line
  held its whole directory: nothing was sent and it read "did NOT run".
  When direct references on the file's own lines are its only non-PyPI
  sources, they alone are held, named by line (`1 direct reference not sent
  (requirements.txt line 1)`, then `its own dependencies NOT checked`), and the
  rest is audited: a hashed file's pins in batches, an unhashed file's kept
  lines resolved from a private copy. Findings refuse a tag as any finding
  does; the directory reads NOT fully checked, which blocks no branch push.
  An include, a `${VAR}`, two options on one line, or any other non-PyPI
  source keep today's whole-directory hold.

- **`pre-push-audit-python` no longer blocks on a `requirements.txt` that is
  not a regular file (f30).** A FIFO under the tracked name made the hook
  wait for a writer, and the push with it. A FIFO, a device or a directory
  there is now never opened: the hook says `<path> is a FIFO (named pipe),
  not a regular file — the audit did NOT run`, with `Next: remove it, then
  git checkout -- <path>`, and does not start pip-audit. The directory is
  named NOT checked; neither a branch nor a release push is blocked.

- **`greengate slots` names who has a recordless slot open, and why it has
  no record (f32).** A held slot whose holder record is missing, stale or
  unparsable used to print `unknown (old client)`, even for a current
  greengate whose record was lost. It now prints one line per slot, `slot N:
  no record; open by pid P (amont, running 1h17m)`, from one `lsof` and one
  `ps` within 3 s (`open by: unknown (lsof missing|failed|timed out)` when
  `lsof` gives no answer; the command still exits 0). `--json` keeps
  `unknown` and adds `unrecorded` (`slot`, `cause`, `record_pid`, `open_by`,
  `open_by_error`). The queued line says `N with no record`. A grant whose
  `holders/` directory is gone makes it again before writing its record,
  and a record that still cannot be written is printed once on stderr.
  `greenharness-slots` adds `Status.unrecorded`, `Unrecorded`, `RecordCause`
  and `Lease::record_error()`.

- **Every display guard escapes the same invisible characters (f41).**
  `sanitize` (the trust prompt, the fleet listing, paths found on disk) and
  the refused `GREENHARNESS_HOST_SLOT` hint now escape every character
  `printable` does: besides the controls and bidi marks they already
  escaped, the soft hyphen U+00AD, U+061C, the zero-width characters
  U+200B–200D (ZWJ and ZWNJ included, so a joined emoji or a Persian word
  shows `\u{200d}` / `\u{200c}`), the separators U+2028/2029, U+2060–2064,
  U+206A–206F, the BOM U+FEFF and the tag block U+E0000–E007F. A name that
  held one now shows `\u{…}` in its place, `--json` string values that pass
  through `sanitize` (the `gates` rows) included. Characters escaped before
  print as before. `greenharness-slots` adds
  `greenharness_slots::is_invisible_format`, the one table these guards
  share.

- **A version split during a land is named, not a bare `evidence-missing`
  (f40).** Land asks the pre-push hook's greengate its version again once
  the pre-stage passed, and always asks, even when the hook's binary is
  land's own path (a Homebrew upgrade replaces it in place). A binary
  upgraded during the pre-stage refuses with `the pre-push hook's greengate
  changed during the pre-stage, from <L> to <H>; the stamps just made would
  not count there; nothing was pushed`, and
  names `<hook binary> land` first. When the hook still refuses
  `evidence-missing` and an owed built-in gate passed under another
  version, it says which (`GREENGATE_LAND_VERSION`, set by land on its
  push; `not recorded` from an older land), this hook's version, and the
  `land` to run under the hook's binary. Exit codes unchanged.

- **`changelog` exports its own flag list (f43).** The top-level flag
  allowlist reads `changelog`'s list from its module, as it does for `slot`,
  `land` and `test-selected`, so a flag listed there is never hidden by it
  (the parser still matches its flags as literals). No flag, message or exit code changed.

- **`slot run` ends with its parent (f31).** A `greengate slot run` whose
  parent exits (a killed hook, a test that died, a closed terminal) no longer
  outlives it holding a slot. Running, it stops its command (SIGTERM, then
  SIGKILL after 2 s), frees the slot (journalled `released`) and exits.
  Waiting in line, it leaves the line, journals the wait as `orphaned` and
  runs nothing. A SIGTERM or SIGHUP sent to the run itself takes the same
  path, forwarded to the command. `nohup greengate slot run -- …` (SIGHUP
  ignored) and a run started by init (ppid 1) keep running. Exit codes: the
  command's status; 75 when `--max-wait` runs out; 129 when the parent exited
  while the run waited; 128 plus the signal when the command was stopped or
  the run itself was signalled. A stderr nobody reads no longer panics the
  run.

- **An unknown-flag refusal stays on screen (f44).** It is now three lines
  on stderr: the bad flag, the verb's own line from the usage text and
  ``see `greengate <verb> --help` ``, instead of the whole usage text that
  scrolled the flag off an 80x24 terminal. The exit code (2) is unchanged.

- **The slots journal escapes the invisible characters (f53).** `waits.jsonl`
  and the holder and lease records now write U+2028 and the other characters
  the display guards escape (the tag block, bidirectional marks, zero-width
  characters, C1 controls) as `\uXXXX`, a surrogate pair beyond the BMP, so
  a name read back from the journal cannot hide them. Older lines with the
  raw characters still read back.

- **`audit-python` splits a requirements file that has `-r`/`-c` includes
  (f50).** A direct reference beside an include, or inside an included
  file, no longer holds the whole directory: the references are held,
  named by file and line, and the rest is audited. An `-r` file is read in
  place, a `-c` file is named by absolute path; a `-c` file that holds a
  reference, or an include that is a URL or cannot be read, keeps the
  whole-directory hold.

- **`greengate slots` says when the admission lock was busy (f51).** A survey
  taken then reads only the slot records, so a slot held with no record is
  not counted. The human output now prints `incomplete: admission lock busy;
  unrecorded holds not counted; retry shortly` under its header, and
  `--json` carries `"complete":false` (`true` otherwise). The exit code is
  unchanged.

- **`pre-push-audit-python` no longer sends private package names from a
  virtualenv to PyPI (f02, ADR-0055).** The venv route ran `pip-audit --path`,
  which looks up every installed name. It now reads the installed
  `*.dist-info` and sends exact pins of the public ones only: names a
  `uv.lock` gives another registry, and names installed from a URL, VCS or
  path, are skipped and counted in the usual `private/non-PyPI package(s)
  skipped` line. A virtualenv with only private packages says so and does
  not block. A private-index package in a venv with no `uv.lock` carries no
  mark and is still sent.

## v6.12.0

- **The queued heartbeat names each check's own wait bound (f20).** An
  `onBusy defer` check now reads `defers to CI in at most 40s
  (greengate.slotWait)`, a bounded `warn` check of land's pre-stage
  `(greengate.warnSlotWait)`, and any other wait `(greengate.timeout)`; before,
  every row counted down from `greengate.timeout`, so a 60 s wait said "at most
  59m00s". A deferring check that then waits on a sibling of its own run to the
  ceiling moves its row's end to `greengate.timeout`.

- **`greenharness-slots` lets a caller wait in line on its own clock (f11).**
  `wait_in_line_clocked` is `wait_in_line_paced` with the time read from a
  `LineClock` the caller passes. A `LineClock` has two methods, `monotonic`
  and `wall_ms`. The crate still reads the `admitted-at` stamp itself and
  applies the same stall rule. relais uses this to test a stalled line on a
  hand-moved clock instead of real time. Nothing else changes:
  `wait_in_line_paced` keeps its signature and its real clocks.

## v6.11.0

- **`greengate land` names the owed gates that did not pass (f34).** A land
  whose `warn` gate failed, warned, could not run, or was deferred to CI on a
  busy host used to report a plain `landed`. Land now prints
  `gate <name> did not pass (<outcome>)` on stderr, after the `next` commands
  and before the verdict. `--json` and a detached land's receipt carry
  `gates.unpassed` (`[{"gate", "outcome"}]`, always present). `outcome` is
  `deferred`, `warned`, `failed`, `unavailable` or `unknown`. Exit codes and
  `status` are unchanged. Land reads this back from the records the
  pre-stage left. The run notes gain a `covered <epoch> <gate>` line for
  gates the push skipped as already passed. Older greengate versions ignore
  that line, and it is never counted as a run.
  An older greengate that runs in the same repository (an older installed
  hook, say) drops that line when it rewrites the note, and land then
  reports such a gate as `unknown` rather than passed.

## v6.10.0

An rnd release now ships on a signed note, not a commit status. The JS
templates' new `sign` job signs the gate `ci-main-js` for main's tree after a
green rnd main run, with a CI key (secret `ATTEST_SIGNING_KEY`, principal
`ci@main`). The `evidence` job still waits for `greensummit/main-tests`, then
waits up to 15 minutes for that note and ships only when greensummit verifies
it; its timeout is now 50 minutes (ADR-0041, ADR-0087).

Before you adopt this template in an rnd repository, set the secret and add
the `ci@main` line to `allowed_signers`
([Signing main's evidence](https://greenharness.github.io/greengate/ci.html#signing-mains-evidence)).
Without them, main goes red and every release of it refuses.

## v6.9.0

- **`greengate land` says what to do when the push asks back (ADR-0094).**
  When a blocking `test-selected` asks which tests cover the change, land
  now exits **5**, status `answer-needed` (in `--json`, the verdict line and
  a detached land's receipt), instead of 1. Its last stderr line is
  `answer in .greengate/test-selection.md, then run: greengate land` (the
  same land, `--tag` included and shell-quoted). Exit 5 means an answer is
  owed: running land again without one fails the same way. A script that
  maps land's codes 0 to 4 sees 5 as unknown until it learns it; greenbelay's
  `land-retry` check reports an unknown receipt word as skipped, never as a
  pass. An answer that names a test id (or vitest file) that does not exist
  now rewrites the request, with the bad ids in it. A new branch's push
  lists each changed file once in the request. The `greengate.conf` comment
  now says a busy host defers heavy gates at commit only; land and rehearse
  wait for a slot.

## v6.8.0

- **Say what a project mode does, once and correctly (ADR-0094).** A stage
  run prints `N checks skipped by mode rnd: <ids>` once: the questions
  asked about a stage beside its run (the stamps a push owes, its audits,
  what `greengate land` must run first) no longer print it, nor the
  `hook.skip`, `replaced by test-selected`, `paused during` and
  `held back` lines, which a pre-push hook printed two to four times. The
  generated AGENTS.md paragraph now says what each mode runs: `rnd` names
  the test gates it drops at commit and push; `maintenance` says each gate
  runs at its declared stage, and that a gate declared at both runs once
  for a commit that passed it at commit. The rnd JS CI templates say
  `base branch <ref> could not be fetched` when the pull request's base
  cannot be fetched, and leave git's error on the log, instead of
  `base does not declare rnd yet`; the decision (`maintenance`, full run)
  is unchanged.

## v6.7.0

- **A push-stage test-selection request names `greengate land` as its escape.**
  The request `test-selected` prints at push said `GREENGATE_SELECTION=full
  git push ...`, which the default `greengate.pushGates refuse` turns away
  before the gate runs, so the request only ever appears inside a rehearsal.
  It now says `` `GREENGATE_SELECTION=full greengate land` (or `rehearse`) ``.
  Tests now prove the push-twin ask-back and the full escape through
  `greengate land` (project-modes t16).

- **An `rnd` release reuses main's evidence (ADR-0041, ADR-0094).** In the JS
  CI templates, a `v*` tag in project mode `rnd` no longer runs the `js` job.
  A new `evidence` job looks for main's `greensummit/main-tests` status of
  `success` on a commit of main's first-parent line (its last 50) with the
  tagged tree, and prints `release reuses main's evidence for tree <tree>`.
  It waits up to 30 minutes for main's run, then refuses; it refuses at once
  when main failed on that tree, when the commit is `[skip ci]`, when the tree
  is not on main, or when the token gets HTTP 401, 403 or 404. `audit` still
  runs on the tag. A job you add to publish what ships should need `evidence`.
  The snippet sits between `# >>> greengate release evidence` markers; copy it
  verbatim.

## v6.6.0

- **Maintenance narrows the tests once a selector is declared (ADR-0094).**
  In project mode `maintenance` (the default), a trusted, blocking
  `test-selected` declaration replaces its stack's full test gate: a `rust`
  selector drops `cargo-test` (the built-in and a declared one, at either
  stage), a `vitest` selector drops `run-tests-js`. The stage says
  `N checks replaced by test-selected: <ids>`, and `greengate list` reads
  `replaced by test-selected`. The full gate is dropped as a skip, never
  paired, so the attestation never names it and CI's full PR suite still
  runs. A skipped or warn-only selector replaces nothing, and without a
  selector `maintenance` runs the full suite as before. `rnd` now drops
  `test-selected` with the other test gates. The generated AGENTS.md block
  gains a paragraph on answering a test-selection request when the manifest
  declares the gate.

- **`greengate test-selected`, Maintenance's test gate (ADR-0094).** Declared
  as `pre-commit test-selected … greengate test-selected rust -- <full suite>`,
  it runs only the tests a change covers: Rust by module path with
  `cargo nextest`, vitest through `vitest related`. When it cannot map a
  change (a `src/` file an integration test may reach, a file outside every
  module, an empty vitest selection) it refuses with a request, and the
  pushing agent answers in `.greengate/test-selection.md`, bound to the gated
  tree; the gate runs the union. `--full`, `GREENGATE_SELECTION=full` or
  `git config greengate.selection full` run the full suite. Its pass is
  stamped as `test-selected`, never as the full suite, so CI still runs it.
  Every declared command now also receives `GREENGATE_WORKTREE` and, at
  pre-push, `GREENGATE_PUSHED_COMMIT`.

## v6.5.0

greengate 6.5.0 adds the project mode of decisions ADR-0094: `set mode rnd`
or `set mode maintenance` in a trusted `greengate.conf`, strict and set once,
read only from the committed file (no `git config` override). `set mode rnd`
drops the test gates at both stages (`pre-push-run-tests-js`,
`pre-push-cargo-test`, `pre-push-go-test`, `pre-push-pytest`, and any declared
check of the same short name, such as a `pre-commit cargo-test` line); clippy,
go-vet, pyright and every other gate still run. A dropped gate is announced
once per stage (`checks skipped by mode rnd`), is not owed by a push or `run
--stamp`, and shows in `greengate list` as `skipped via mode rnd`; `greengate
list --json` adds `mode` and `mode_declared`, and an untrusted declared mode
is named as not applied. The generated AGENTS.md block gains a paragraph only
where a mode is declared, so every other repository's block is unchanged. The
JS CI templates read the mode: an `rnd` pull request runs one job that
verifies the push gate's signed note and posts `greensummit/push-gate`, and
main runs the full set and posts `greensummit/main-tests` with each failing
test labelled new or still failing. A repository that declares `set mode`
needs greengate 6.5.0 on every host that commits to it: an older greengate
refuses the key.

## v6.4.0

The host-slot journal now names the repository on every line. Each `waits.jsonl` row (`admitted`, `released`, `timeout`, `promoted`, marker rows, and the rest) carries `"repo"`, the worktree's absolute path; for a push rehearsal it is the worktree the snapshot was taken from. At the default slot directory the journal also moves out of `/tmp`, to `$XDG_STATE_HOME/greenharness-slots/waits.jsonl` (else `~/.local/state/greenharness-slots/waits.jsonl`), so a reboot keeps it. `GREENHARNESS_SLOT_DIR` keeps its journal beside the locks as before. Rows an older greengate wrote stay in the slot directory's own `waits.jsonl` (`/tmp/greenharness-slots-<uid>/`, or `$XDG_RUNTIME_DIR/greenharness-slots/` on Linux), and an older greengate still running appends there; read both files. A state directory that cannot be written falls back to the slot directory. The promotion budget reads both files. Action for a reader of the journal (a script, a dashboard): read `/tmp/greenharness-slots-<uid>/waits.jsonl` (or `$XDG_RUNTIME_DIR/greenharness-slots/waits.jsonl`) and `~/.local/state/greenharness-slots/waits.jsonl` (or `$XDG_STATE_HOME/greenharness-slots/waits.jsonl`) both. An empty or relative `XDG_STATE_HOME` is ignored, as the XDG spec says, and `~/.local/state` is used.

## v6.3.1

greengate 6.3.0 was tagged but never published: its release guard refused,
because `greenharness.toml` `[extension] version` still said 6.2.0 (the
version bump touched `Cargo.toml` only). 6.3.1 carries everything 6.3.0
announced, below, and sets both version files to 6.3.1. Install 6.3.1; there
is no 6.3.0 build. The v6.3.0 git tag stays on its commit and is never moved; it names
no release.

## v6.3.0

greengate 6.3.0 adds `greengate changelog new|collect|check`, release notes as
one file per pull request (relais drive-only t16: 24 of 26 sibling-merge
conflicts in one drive were in `CHANGELOG.md`). `new` writes
`changes/<slug>.md`; `collect <version>` folds the fragments into a `##
v<version>` section below `## Unreleased` in the order they reached the main
line, and deletes them, writing `CHANGELOG.md` through a temp file and
staging nothing; `check` exits 1 when `## Unreleased` was edited directly or a
fragment is empty. A fragment never conflicts with a sibling or a release, so
siblings merge in any order. The verb is new: nothing changes for a repository
that does not call it. Upgrade every host that pushes before declaring `check`
at `block`.

## v6.2.0

greengate 6.2.0 ends the held-marker rollout (host-slot-admission t15, phase
3; #580). A bare `GREENHARNESS_HOST_SLOT=held` now queues instead of skipping
the queue. It also carries audit fixes (f142, f143, f189). Before installing,
check that every holder on the machine is greengate 6.0 or later, or relais
0.96 or later.

A bare `GREENHARNESS_HOST_SLOT=held` no longer skips the host-slot queue
(host-slot-admission t15, phase 3). Only `held:<lease>` naming a live lease
does, which every holder from greengate 6.0 and relais 0.96 exports. A bare
marker now queues like any other refused one: two lines on stderr naming both
writer versions, and one `marker_refused` row with reason `bare`; it no
longer writes `marker_bare`. A command run under a holder older than those
releases (a repository's vendored greengate below 6.0, say) waits for its own
slot, bounded like any wait (the stall rule, then `greengate.timeout`):
upgrade that holder. Until now nothing printed for a bare marker; the
`marker_bare` journal row was its only trace, and it counted none in the
day before this release. `Marker::Held` keeps its `bare` field, always
`false` now, until the next major.

The batched audit of a hashed `requirements.txt` with markers counts what it
skipped per pin, not per name: `numpy` pinned at two versions with only one
skipped reads "1 skipped", not two. Its time budget is now shared by every
`requirements.txt` directory of the run, so a repository with many of them
no longer runs far past the gate's wall time; a directory reached after the
budget is spent is named NOT checked and its tool never starts (decisions
follow-up f143).

A branch push of `pre-push-audit-js` now judges what a `v*` tag would
(decisions follow-up f189). Its findings are audited again with `--prod` /
`--omit=dev`, as on a tag, so a branch run that finds only dev-only ids, or
only waived shipped ids, says the tag would pass instead of "this will BLOCK
a v* tag push"; the dev-only ids are named, in a mixed project too. A
production re-audit that cannot answer says so (`could not audit production
dependencies in <dir>; judged the whole tree`) and is no longer recorded, on
a branch or a tag, so the next push asks again. The audit-js record keys gain
`package.json` and a revision line, so the first push after the upgrade
audits once more. `audit-rust` and `audit-python` still judge the whole tree
on a branch, and now say so on a second line.

audit-python sends pip-audit a `requirements.txt` name only when it can show
the name is public (ADR-0055; decisions follow-up f142). It reads the file's
index lines and includes, the `PIP_*` index variables and pip's config files.
A hashed pin that uv annotated with another index (`# from <url>`, from
`--emit-index-annotation`) is held back and named as skipped: homelab's
laya-decisions no longer sends `torch`. When a non-PyPI index is set, an
unannotated hashed pin is held back and the directory reads NOT fully checked.
An unhashed file is not sent at all and reads NOT checked, because a resolve
sends every dependency's name. A direct reference (`-e .`, `lib @ git+…`, a
path) holds its file the same way, even with no index set, so such a directory
now reports "did NOT run" until it is compiled with hashes. With no non-PyPI
source and no foreign annotation, the run is unchanged. Sources are named by
label and host only, never by URL. A gap warns and never blocks a push. A
hashed file with an index option line now skips the resolve as well.

## v6.1.2

The first published release carrying v6.1.1's change: a pass under a `warn`
gate is a completion, not a stamp (see v6.1.1 below). v6.1.1 was tagged but
never published: its musl and aarch64 Linux builds could not reach the one
apt mirror the release workflow allowed. The Linux release targets now build
without apt (greengate#575): musl needs no `musl-tools`, and aarch64 builds
natively on an arm runner, whose packaged binary is now also run before
release.

## v6.1.1

A pass under a `warn` gate is now a completion, not a stamp (greengate#566;
decisions follow-up f129). `run --stamp` of a warn pass writes nothing and
exits 4 with `not stamped: passed under warn`, and a stamp written earlier, or
before the gate was downgraded to `warn`, no longer skips that gate at the next
push. A rehearsal followed by a push or a land within one hour still skips the
gate, so heavy gates keep their saving; after the hour, or once `origin/main`
moved and a new rehearsal ran, the gate runs again.

`pre-push-audit-go` completes in a repository with a tools module (follow-up
f140). A `tools/go.mod` holding only a `tool` directive has no package, so
`govulncheck ./...` there answered "no packages matched" and the gate ended
"could not complete" in the four operators and cluster-vision. Such a module
(no package, a `tool` line; never `toolchain`) is now audited with
`govulncheck tool`, and because tools do not ship, its findings only warn:
one `audit-go: in a tools module, whose tools the release does not ship — not
blocking: tools (govulncheck tool): GO-…` line, never a refusal, on a branch
or a `v*` tag. A module with both packages and tools is
still audited with `./...` alone. The #288 drift warning for a step that
inherits `env:` or `defaults:` now says who skips it (the step's `if:`, not
greengate), names the key and its line, and is reported at each gated step's
`if:` line with the fix: move the key onto the other steps that need it, or
drop the `if:`.

A rehearsal's snapshot prepare now takes a host slot (programme
host-slot-admission t30, from t28). The rehearsal worker ran the dependency
install (`npm ci`, pnpm, yarn) and `greengate.snapshotPrepare` with no slot
and no journal row: on 2026-11-28 a land rehearsal building Redis from source
drove the load to 450 while the three slots sat idle. The prepare is now one
heavy job named `snapshot-prepare` in `waits.jsonl` (`rehearsal:true`, plus
`prestage:true` for land's pre-stage), taken at the first tool it spawns and
given back before tree lint and the first gate, which queue for their own.
Carry and the clone stay unqueued. It waits as the rehearsal's gates do:
`onBusy defer` and `GREENGATE_ON_BUSY=defer` or `now` do not reach it (land
always waits), and it ends at `greengate.timeout` with `could not prepare the
snapshot: the host stayed busy`. A prepare with nothing to install files no
row. Ships in the release after 6.1.0.

`greengate land` no longer ends `evidence-missing` on a repository whose
cluster gate goes detached (relais follow-up f35). With
`greengate.rehearse.cluster true`, land's pre-stage handed the gate to an Argo
Workflow and returned, so land's own push found no collected pass, every time.
A Workflow an earlier rehearsal left running on the tree made the pre-stage
skip the gate the same way. The pre-stage now never submits or rides a
Workflow: it runs the gate on the Job lane and waits for its pass. The
post-commit rehearsal and `rehearse --cluster` go detached as before.

## v6.1.0

`greengate slot run` no longer ends a wait on a stalled line (ADR-0022,
amended 2026-11-28; programme host-slot-admission t21). It waits in line to
`--max-wait` and exits 75 there, so `slot run --max-wait 3000 -- <cmd>` in
the background keeps its place instead of exiting 75 after 300 s and queueing
again at the back (37 such stalls in 26 h, 36 retried at once, every one
behind a holder that held 15 minutes or more). `GREENHARNESS_SLOT_STALL_S` is
ignored by `slot run`, with no warning; relais still reads it. `--help` says
exit 75 only when `--max-wait` runs out.

## v6.0.0

greengate 6.0.0 is a major for `greengate-fleet` alone: its old aval flag and five `--json` keys are gone (#543). It also carries the host-slot changes once meant for 5.6.0, which never shipped (#541, #542, #544), the queued heartbeat's ceiling (#547), python audits of marked hashed pins (#549), and a test fix (#546).

**Breaking, `greengate-fleet` only** (programme topo-spotter-rename t28): the
names greengate 5.3.0 kept for the session hook of aval, which became
greentopo, are gone, with no alias.

- `fix --aval-hook` is removed: it is an unknown argument (exit 2). Use
  `--greentopo-hook`.
- `scan --json` and `fix --json` rename five keys: `aval_hook` →
  `greentopo_hook`, its state `no_aval` → `no_greentopo`, the warnings
  `aval_hook_ignored` → `greentopo_hook_ignored` and `aval_hook_unjudged` →
  `greentopo_hook_unjudged`, and `install_aval_hook` → `install_greentopo_hook`.
  No release warned about these renames in its output (5.3.0 only kept the
  old keys), so the census stands in for that warning: on 2026-11-28 the fleet
  repositories, the dotfiles source, `~/.claude`, grh and relais held no
  reader of the old keys, and greengate-fleet keeps no scan cache to read
  back.

Install greengate 5.4.0 or later and relais 0.94.0 or later on every machine
before this release: older readers refuse the new `held:<lease>` marker below
and queue behind their own parent.

Holders now export `GREENHARNESS_HOST_SLOT=held:<lease>`, their own lease
id, instead of the bare `held` (ADR-0022, amended; programme
host-slot-admission t15, phase 2): `greengate slot run` for the command it
runs, and a heavy hook check for its tools, from the lease it holds or the
one parked between two heavy gates. A `slot run` nested under a live lease
passes the inherited marker through untouched. The bare `held` is still
accepted, and now leaves one `marker_bare` row in `waits.jsonl` per process
(no `waited_ms`, no `reason`), so the holders still writing it can be
counted before a later release refuses it.

`greengate slot promote` has an off switch. If promotion misbehaves on a
machine, `git config --global greengate.hostPromote 0` (or `--system`) turns
it off without a reinstall. To turn it back on, unset each scope that holds a
value (see `docs/host-slots.md`):
`git config --global --unset greengate.hostPromote` for a global one, and
`sudo git config --system --unset greengate.hostPromote` for a system one.
`GREENGATE_HOST_PROMOTE=0` turns it off for one process. The environment can
only turn promotion off: a `1` there never undoes a host `0`. Between the two
git scopes the usual order holds, so a `--global` value beats a `--system`
one. A refused promote says `refused (off)` with a `set by:` line, exits 1,
and journals one `promote_refused` row with `"limit":"off"` and a `source`
(`env`, `global` or `system`). The queue, `slot run` and `slots` are
untouched. A promote refused before it reaches the queue no longer creates
the slot directory, and a `no-room` refusal now has hints (programme
host-slot-admission t23).

New API in `greenharness-slots`: `Refused::Off`, `host::OffBy` (a closed set
of three sources, so a fourth would be a breaking change), `host::resolve_promote`,
`host::promote_from_host`, `promote_off`, `PromoteAnswer`,
`PromoteError::one_line` and `SESSION_ENVS`. `PromoteError`'s `Display` no
longer repeats its I/O cause, which is its `source()`: print `one_line()` for
both on one line.

A hook queued for a host slot now says where its wait ends and how to skip it (#547; programme host-slot-admission t20): `queued 1m00s for a host slot (greengate.hostSlots 2), defers to CI in at most 59m00s (greengate.timeout); skip the queue: rerun with GREENGATE_ON_BUSY=now`. The end is what is left of `greengate.timeout` (3600 s when it is 0), an upper bound; a land's rehearsal leaves the clause out, since it always waits. The deferral roll-up reads `wait for a slot, up to 1h00m (greengate.timeout):`.

Fixes: the test `slot_run::a_session_moves_its_own_waiting_job_to_the_head` no longer races (#546). It holds the promote holder until the waiting client has printed its id line, where it used to release the holder first and fail on a loaded machine.

A fully hashed `requirements.txt` whose pins carry environment markers (what
`uv pip compile --universal` writes) is now audited without a resolve, every
platform's pin included (#549, decisions f118). pip-audit under `--no-deps` drops a
pin whose marker this host does not match, without a word, so
`jinja2==2.10 ; sys_platform == 'linux'` read clean on a Mac; the pins are
now audited with their markers stripped, one version of a name per run, and
the file ends with `audit-python: audited requirements.txt (N package
versions, K skipped)`. A run that stops part-way keeps what it found, says
why, and leaves the result neither clean nor waivable. In every audit that
runs per directory (rust, go, python's requirements files), a directory
whose run times out is now named NOT checked and the other directories'
findings still count; before, the timeout dropped them. A result with such
a gap is not recorded, so the next push audits again instead of replaying it.

## v5.5.0

`greenharness-slots` gains `wait_in_line_paced`, with `Pause` and `Ended`:
the one wait loop of ADR-0022 with the pause between polls owned by the
caller, which may also end the wait with its own answer. `wait_in_line` is
now that loop with a 200 ms sleep, unchanged for its callers. relais can
then wait for a host slot through it instead of its own copy of the loop
(programme relais-modularise t05).

## v5.4.0

A hand-set `GREENHARNESS_HOST_SLOT` no longer skips the host slot queue
(ADR-0022, amended; programme host-slot-admission t10 and t15). The marker a
holder exports becomes `held:<lease>`, its lease id, and one reader in
`greenharness-slots` admits a child without queueing only when that lease is
live: a holder record names it, its writer is alive, and its slot is locked.
This release reads both forms, so the bare `held` that greengate and
relais still export keeps working; `1`, a path or a dead lease now queue,
with two lines on stderr saying why and one `marker_refused` row in
`waits.jsonl` (no `waited_ms`; a `reason` and `ppid`). The next release
writes the new form, and the one after refuses the bare one. New API in
`greenharness-slots`: `held_marker`, `held_marker_in`, `Marker`, `Refusal`,
`MarkerLog`, `refused_line`, `held_value`, `Lease::id` and `Lease::marker`.
greengate's own tests now run with slots off (`GREENGATE_HOST_SLOTS=0`)
instead of a bare marker.

## v5.3.0

`greengate-fleet fix --greentopo-hook` is the new name of `--aval-hook`, and
the fleet's human output says greentopo where it said aval (programme
topo-spotter-rename t21). `--aval-hook` still works and warns, until the next
major removes it. The `--json` keys keep their old names (`aval_hook`,
`no_aval`, `install_aval_hook`, `aval_hook_ignored`, `aval_hook_unjudged`),
because renaming a `--json` field is a major change.

## v5.2.0

An agent session can move one of its own waiting jobs ahead in the host slot
queue: `greengate slot promote <id> --reason <text> [--to N]` (ADR-0022,
amended; programme host-slot-admission t13, under the person's rules in t06).
A move goes up to the head, at most 3 times per session in a rolling 24 h,
never past a job that has waited 20 minutes or more, and never moves another
session's job. Each is journalled in `waits.jsonl` as a `promoted` line with
its reason, and a refusal names its limit (a `promote_refused` line).
`greengate slots` now lists the queue (position, id, wait, session, command)
and `--json` gains `queue`; `slot run` prints its id and the promote command
when it starts to wait. In `greenharness-slots`, a ticket now holds who waits,
and a waiter finds its ticket by inode, so a renamed ticket is read at its
true place; new API: `Waiter::id`, `queue_in`, `promote_in`. Only tickets
written by 5.2 or later can be moved: relais and older binaries queue as
before and are passed like any other job.

## v5.1.1

A hook check no longer defers to CI because its line stalled (ADR-0022,
amended for the hook path; programme host-slot-admission t18). Under `onBusy
wait`, in land's pre-stage and in `onBusy defer`'s sibling extension a check
waits in line until its ceiling (`greengate.timeout`, `greengate.warnSlotWait`,
`slotWait`) and defers there, as a commit or push could wait before 5.0. 75 of
158 hook deferrals in the first 13.4 h of 5.0 were stalled lines. A ceiling
still defers; nothing runs unqueued. `greengate slot run` keeps its stall end
and exit 75, and `--now`, `GREENGATE_ON_BUSY=now` and relais are unchanged.
The deferral roll-up prints each command under its label, so it copies whole
and fits 80 columns, and the ceiling cause names the setting that set it.

## v5.1.0

`greengate-fleet` judges and installs the session hook with `greentopo`, not `aval`, and looks for `.claude/hooks/greentopo-heads.sh` (#524, programme topo-spotter-rename t16). A repository the fleet sweep has not reached reports its hook stale until `aval hook uninstall` and `greentopo hook install` have run there.

## v5.0.0

`--on-timeout run` is removed, and `onBusy wait` and `slot run`'s exit 75
change meaning (`cli.compat.interface-is-public`).

### Changed

- **BREAKING: a wait that ends runs nothing** (ADR-0022). A heavy check whose
  wait for a host slot ends now defers to CI, where `onBusy wait` used to run
  it unqueued after `greengate.timeout`. The wait ends when the line has
  stalled (no admission anywhere and no change of place for 300 s) or at the
  timeout. A heavy `warn` check of land's pre-stage defers after
  `greengate.warnSlotWait`, where it used to run unqueued. A gate that defers
  in a rehearsal or a pre-stage is recorded as an hour-long `deferred`
  completion, so land still pushes and CI runs it. Three failed polls in a
  row, after the queue was joined, end the wait the same way.
- **BREAKING: `greengate slot run --on-timeout run` is refused** (exit 2). Pass
  `--now` to skip the queue up front. `--on-timeout exit` still works, with
  a deprecation warning. There is no release that accepts `run` with a
  warning, because running unqueued after a wait is the defect ADR-0022
  removes. A wait now also ends, with exit 75, when the line stalls for
  300 s before `--max-wait`. Its message says which of the two ended it. A
  slot queue that fails while queued exits 74 (EX_IOERR), because retrying
  would fail the same way.
- **Admission counts the holders' own load** (ADR-0022). A further slot is
  taken while `load1 < cores + 4 × Σjobs(holders)`, where the test used to be
  against the cores alone. One holder at `jobs 2` no longer keeps slots 2
  and 3 shut by itself. A waiter held back by load says the limit:
  `load 31.0 >= 14 (6 cores + 4×2 holder jobs)`.
- **`greenharness-slots`, BREAKING for a reader of its types:**
  `WaitReason::Load` gains `holder_jobs`, and `WaitContext` gains `end`. A
  fleet grep found no reader outside greengate that matches the one or
  builds the other without `..default()`. New: `wait_in_line`, the one wait
  loop every caller uses, with `WaitBounds` and `LineEnd`; `Stall`, the stall
  clock, whose `window_from` reads a caller's `STALL_ENV` value; `WaitEnd`
  (`#[non_exhaustive]`); `load_limit`, `LOAD_PER_JOB`, `STALL`, `STALL_ENV`
  and `POLL_FAILURES`. `acquire` now waits in line under the same rule.

### Added

- **`GREENGATE_ON_BUSY=now`** runs every heavy hook check of that run at once,
  unqueued, and says so. It is read from the environment only: `set onBusy
  now` in `greengate.conf` is refused, so no committed file skips the queue.
  `greengate slot run --now` does the same for one command.
- **`waits.jsonl`:** an `end` field (`stalled`, `ceiling`, `io_error`) on a
  wait that ended without a slot, and a `now` outcome. A holder record that
  names no `jobs` now adds one slot's width to `holder_jobs`, as the load test
  counts it.
- The deferral roll-up offers the command that waits first, then
  `GREENGATE_ON_BUSY=now`. It offers `set onBusy wait` only after a `slotWait`
  deferral, since a stall defers under either policy.

## v4.13.0

### Added

- The host-slot journal, `waits.jsonl`, now says how busy the host was and
  how long each slot was held. Every wait line carries `holders` (slots held
  when it was written, its own lease included on an `admitted` or `handed`
  line) and `holder_jobs`. Every lease, when it is dropped, appends one
  `"outcome":"released"` line with `granted_ms` and `held_ms`. A reader that
  sums waits selects `has("waited_ms")`; `docs/host-slots.md` has the line,
  and one that pairs a release with its grant. Both come from the
  `greenharness-slots` crate, so relais writes them too once it updates. Holder
  records gain a `lease` id; `greengate slots --json` is unchanged.

### Fixed

- A heavy check now bounds vitest and Go too: greengate sets
  `VITEST_MAX_WORKERS` and `GOMAXPROCS` to the slot's width beside the cargo
  and make keys (`go build` / `go test` default `-p` and `-parallel` to
  `GOMAXPROCS`). `pre-push-run-tests-js`
  booked 2 jobs but vitest 4 started a worker per core but one (11 on a
  6-core Mac), and a loaded host then timed out PGlite tests. A suite that
  must run its files one at a time sets `VITEST_MAX_WORKERS=1` in its own
  `test` script: the variable outranks `fileParallelism: false`.

- On a release, `pre-push-audit-python` asks `uv export --no-dev` what ships
  only when a batch has findings to split, once per lock directory, and not
  after the time budget is spent. Out of time, every finding counts and a
  warning says so. Its warnings now each name a next step: the network only
  when pip-audit's reason names it, else `pip-audit --version`;
  `greengate.timeout` when time ran out; `$TMPDIR` when a scratch file failed.
- After an upgrade, an audit that an older greengate could not complete is
  run again on the next push. An `unchecked` record now carries the version
  that wrote it and answers only to that version, so a new route that can
  check is no longer masked for up to an hour. Clean records and records with
  findings still answer across versions.
- `pre-push-pytest` in a push snapshot (a rehearsal, `amont land`, or
  `greengate.testPushedTree`) now imports the pushed code, not the working
  tree's. The snapshot has no virtualenv, so the gate borrows the source
  checkout's, whose editable install points at the source `src`. A branch
  whose tests used a symbol the working tree did not have yet failed at land.
  The snapshot's copies of the editable install's directories now go first on
  `PYTHONPATH`.
- `greengate land` refuses at once when the repository's pre-push hook would
  run another greengate version, naming both versions and the hook's binary.
  A built-in gate's stamp carries the version that made it, so the push used
  to end `evidence-missing` while `rehearse --wait` said there was nothing to
  rehearse. The refusal names the re-bake (`greengate init` from land's
  binary) and the land through the hook's binary.

## v4.12.0

### Added

- `pre-push-audit-python` audits a uv project that has no
  `requirements.txt` and no virtualenv from its `uv.lock`. It exports the lock
  (all packages, groups and extras), sends pip-audit only packages locked from
  PyPI, and runs pip-audit with `--no-deps --disable-pip` so nothing is
  resolved or installed. Private and non-PyPI packages are counted, not sent. An export that fails,
  or a lock with nothing public to audit, says "did NOT run" and is never
  reported as clean.

### Fixed

- `pre-commit-lint-json-yaml` reads `tsconfig*.json`, `jsconfig*.json`,
  `.vscode/` files and `devcontainer.json` as JSONC, the format their own
  tools use. Comments and trailing commas no longer block the commit, and
  these files are parsed in-process, so they need no node.

## v4.11.0

### Changed

- **BREAKING: greengate signs and reads greensummit notes** (ADR-0073).
  git-attest is renamed greensummit 2.0.0 (`greenharness/greensummit`), and
  greengate now links it. Attestations are signed `greensummit-v2` under
  namespace `greensummit` into `refs/notes/greensummit` and
  `refs/notes/greensummit-inputs`. Signer blocks a collect has not pushed yet
  are filed under `refs/notes/greensummit-local/`. The declared-inputs spec is
  `.github/greensummit-inputs` (or `.forgejo/…`). Nothing reads the
  `greengate-attest` or `amont-attest` notes any more, and gate stamps under
  the old `amont-gate` names are ignored too, so every gate runs once after
  the upgrade and its next push signs again.
- **What to do with this release**:
  - each repository's `allowed_signers` lists `greensummit` in `namespaces=`;
  - its CI uses `greenharness/greensummit@v2`;
  - its spec file moves with `git mv .github/attest-inputs .github/greensummit-inputs`;
  - the in-cluster signer runs this greengate, because a block it signs under
    the old header is refused by `cluster collect`.

  The signing key stays at `~/.ssh/greengate-attest`. Signer blocks an older
  greengate left unpushed under `refs/notes/attest-local/` stay there, unread;
  delete them with `git update-ref -d` if you want them gone.
- **`greengate attest check-inputs` prints its ok line on stderr**, as
  `check-greensummit-inputs: ok` (was `check-attest-inputs: ok` on stdout):
  the exit status is the answer.

## v4.10.0

### Changed

- **greenpiste is now greenbelay** (ADR-0071). greengate reads greenbelay's
  provenance payloads from `<config dir>/greenbelay/provenance` (then
  `amont-agent`'s directory, until the census), `greenharness-quiet` counts
  greenbelay's `.greenbelay-tmp-*` temps and `tool = "greenbelay"` entries,
  and CI fetches the excerpt fixtures from `greenharness/greenbelay`. Install
  greenbelay 6.0.0 with this release: greengate no longer reads greenpiste's
  names.

## v4.9.0

### Added

- **`greengate land --detach`** returns in seconds and lands in the background. It records the sha it judged (`HEAD`, or the tag object, as `land` pushes it), writes a `running` receipt, starts a worker that pushes only that sha and never takes the retry after a pre-push hook that moved `HEAD` (it ends `refused` and names the new `HEAD`), and prints the `greengate land --wait '<receipt>'` command (`--json`: `{"status":"detached","receipt","log","wait"}`). `--force`, `--tag` and `--json` combine as in the foreground; `--dry-run` and a non-unix host are usage errors (exit 2). A second launch while a worker lives is refused (exit 1) and names the running receipt. The worker's output goes to a log beside the receipt.
- **`greengate land --wait <receipt>`** polls every 2 s, prints the verdict line and exits with the land's exit code. A worker that died leaves a `running` receipt with a free lock: `--wait` prints `worker <pid> died`, the log and a rerun command with the original flags, and exits 1; a missing receipt exits 2. It takes no other land flag.
- Every landing receipt, foreground or detached, also carries `remote_before`, `remote_after`, `gates` and `exit`, and is written by rename so a reader never sees half a file. Pruning an old receipt also removes its `.log`, `.lock` and `.json.tmp`, and never prunes one whose worker still holds the lock.

## v4.8.0

### Added

- **`snapshotDeps reuse` now reuses npm's `node_modules`.** An npm unit's
  tree is cloned copy-on-write and kept only when `npm install --dry-run
  --offline` would add, remove and change nothing and leaves
  `package-lock.json` untouched; npm reads the installed tree, so a package
  whose version was raised in place is caught even with its timestamps set
  back (a file edited in place without a version change is not, as with
  pnpm). Any
  refusal installs, as before. Measured on a 25,143-file tree: 43% of `npm
  ci`'s time and 2.5% of its disk. A link in the clone that points outside
  the snapshot now refuses too. yarn stays install-only: its own checks
  accept a tree with a package missing.

## v4.7.0

### Changed

- `pre-push-branch-pattern` allows `prog/<slug>/<id>`, the branch the programme skill names for a programme ticket: `prog` is the one prefix that takes two names, each `[[:alnum:]_-]+`. Every other prefix is unchanged, and the generated AGENTS.md block and `branch_style.prefixes` do not list it, so no repository's block drifts on upgrade; `branch_style.pattern` and the rejection message show it.

## v4.6.0

### Changed

- **`snapshotDeps reuse` clones or refuses; it never copies.** The clone of a
  working tree's `node_modules` is now `clonefile(2)` on macOS and
  `cp --reflink=always` on Linux, and the old plain-copy fallback is gone.
  `cp -c` itself turned out to copy the whole tree silently, with exit 0, when
  the snapshot's temp dir sits on another volume; `clonefile(2)` refuses
  there. Measured on a 1.3 GB tree of 74,417 files: the clone adds 27.7 MB in
  9.8 s, where the old fallback wrote 1.3 GB in 463 s. A refused clone prints
  one line with the fix (set `TMPDIR` to a directory on the working tree's
  volume, or `git config greengate.snapshotDeps install`) and the unit
  installs, as before. npm and yarn still always install under `reuse`.

## v4.5.0

### Changed

- **greengate reads greenpiste's data names first.** Provenance payloads are
  read from `<config>/greenpiste/provenance`, and each one missing there from
  the old `<config>/amont-agent/provenance` (named once per push);
  the quiet-run sweep accepts `.greenpiste-tmp-*.json` temps and the `tool`
  value `greenpiste` beside the old ones, and the unsigned-legacy-payload
  message says to upgrade greenpiste. The old names go at the programme
  census.

## v4.4.0

### Changed

- **greengate signs and writes its notes under green names** (plan
  "greengate signs its notes under green names", Phase 4, ADR-0068). From
  this release nothing greengate writes is called `amont`; old notes still
  verify and read for the 30-day window, after which the census removes the
  old reads.
  - Gate stamps are `refs/notes/greengate-gate`, `-gate-inputs`,
    `-gate-cluster` and `-gate-done`, with the header `greengate-gate-v1`.
    Stamps already under `refs/notes/amont-gate*` are still read, but a note
    is read whole under one name, the green ref first: once a key gets a
    green stamp, its legacy stamps are no longer read, so those gates re-run
    once. `greengate-fleet gates` and the gate ordering read the runs of both
    refs. The pre-commit marker file carries the green header too, so a commit
    that straddles the upgrade loses one stamp (a re-run, never a wrong skip).
  - Attestations are signed under the `greengate-attest` namespace, header
    `greengate-attest-v2`, filed under `refs/notes/greengate-attest` and
    `-inputs`, with the producer line `greengate <version>`; this is git-attest
    1.10, which the release pins. Provenance is
    `greengate-provenance-v1`, signed under `greengate-provenance` and filed
    under `refs/notes/greengate-provenance`. A payload an older greenpiste
    left on disk (`amont-provenance-v1`) is not signed: its file is kept and
    named, with "upgrade greenpiste, then delete the file or re-run its
    review", so nothing writes an `amont-provenance` note.
  - The signing key is `~/.ssh/greengate-attest`. While it is absent,
    `~/.ssh/amont-attest` is used, and `greengate doctor` prints one line
    saying how to rename it (`mv ~/.ssh/amont-attest ~/.ssh/greengate-attest`)
    and exits 1 until it is renamed: rename it right after installing, so a
    script that runs `greengate doctor` keeps passing. Doctor also lists any
    `refs/notes/attest-local/amont-*` signer ref an older greengate left; they
    are no longer read.
    It is the same key: `allowed_signers` keys do not change, but each line
    must list the namespaces `greengate-attest` and `greengate-provenance`
    (the fleet's files already do).
  - **Cluster gates re-run once.** The cluster contract `amont-cluster-v1` is
    now `greengate-cluster-v1`. It is hashed into every cluster gate identity,
    so every cluster pass recorded before this release stops matching: every
    repository's `platform=any` gates run on the cluster once more, each at
    its first push after the install. Detached cluster runs still pending at
    install are lost (their tokens no longer match).
  - The in-cluster signer signs under the `greengate-attest` namespace and
    header. It refuses a block under the old header until the census: such a
    block is not published, and the laptop signs that gate itself.
  - **Install together:** this greengate, greenpiste's and relais's matching
    releases (greenpiste writes `greengate-provenance-v1`, relais names its
    check `greengate-gate@<tree7>`), git-attest 1.10 (already out) and the
    rebuilt in-cluster signer image.
  - **Before installing, unset `greengate.cluster.signer`**
    (`git config --global --unset greengate.cluster.signer`), so the laptop
    signs until the signer runs this release; set it again once the signer
    Deployment runs this release's image. You do both.

## v4.3.0

### Changed

- **greengate's last `amont` names are renamed** (plan "greengate's last
  amont names, and the packs renamed", Phase 1). Names a repository commits
  are written under the new name and still read under the old one until the
  fleet census; names only greengate holds move outright.
  - Pack markers: `greengate add` writes `# greengate:pack:start` and
    `:end`. A block under the old `# amont:pack:` markers is still read, and
    a re-`add` of the same source replaces it in place under the new markers.
    When both spellings of one source exist, the old block is removed and a
    warning says so. A marker with no partner is an error naming it, its line
    and the fix, and blocks that overlap are refused before anything is cut.
  - The release audit's waivers file is `.greengate-audit-waivers`.
    `.amont-audit-waivers` is read only when the new file is absent; with
    both, the new one wins and the old one is named in a warning. Waiver
    messages quote the file they read. `greengate migrate --tracked` renames
    `.amont-audit-waivers` to `.greengate-audit-waivers` (a `git mv`, content
    unchanged); it does not respell pack markers, so a trusted
    `greengate.conf` stays trusted.
  - The audit's local cache ref is `refs/notes/greengate-audit` (format
    `greengate-audit-v1`); `greengate migrate` deletes
    `refs/notes/amont-audit` and says so (one extra audit on the next tag
    push). A repository that 4.0 to 4.2 already migrated keeps that ref until
    an explicit `greengate migrate`; it is harmless and never read.
  - The inline secret waiver is `greengate:allow-secret`; `amont:allow-secret`
    no longer waives (no fallback: only greengate's own repository used it);
    a line reported as a secret that holds the old pragma gets a one-line
    stderr hint naming the new one.
  - `--format json` reports `greengate-check-v1` instead of `amont-check-v1`:
    a breaking change to that output (a fleet grep found no reader).
  - Stamp commits are authored `greengate <greengate@localhost>` with the
    message `greengate stamps`, and a rehearsal's host-slot holder is named
    `greengate`.
  - The hook shim placeholder is `__GREENGATE_BIN__`. Installed hooks hold
    the resolved path, never the placeholder, so nothing is re-baked.
  - Printed and generated text names `greengate`: the untrusted-manifest
    warning, `install`'s AGENTS.md pointer line, and the generated block
    (`## Git hooks (greengate)`, `greengate list --json`, `greengate land`).
    A block written by 4.2 makes `pre-commit-agents-md` warn, as any older
    block does.
    The `reason` value `list --json` gives for an untrusted or changed
    manifest now reads `greengate.conf` and `greengate trust`.
  - The staged-only stash suffixes `.amont-absent` and `.amont-symlink` are
    still read when a stash is put back; nothing writes them.
  - The in-cluster signer reads only `greengate-gates` (homelab removed
    `amont-gates`).

## v4.2.0

### Changed

- **Signed and local notes are read under both names** (decisions ADR-0068,
  plan "greengate signs its notes under green names", Phase 2). Nothing is
  written under the new names yet; that is Phase 4.
  - Gate stamps are read from `refs/notes/greengate-gate` (and its
    `-inputs`, `-cluster` and `-done` siblings) first. The `amont-gate` refs
    are read only for a key the green ref holds no note for. A note's header
    must be its ref's (`greengate-gate-v1` under the greengate refs,
    `amont-gate-v1` under the amont ones), or it vouches for nothing. Each
    name set keys its inputs ref with its own domain.
  - A signer block collected from the cluster is checked under the namespace
    its header names (`greengate-attest-v2` under `greengate-attest`,
    `amont-attest-v2` under `amont-attest`), never the other. Until the
    writers switch, a block under the new names is refused, and the laptop
    signs those gates.
  - Each verification `greengate attest covered` and `greengate stamps` make
    says `verified under <namespace>` on stderr, in git-attest's wording
    (the line is stable: a count of those lines covers greengate's
    verifications too).
  - git-attest 1.9 is required (it reads both names in `covered`).

## v4.1.0

### Added

- **An in-cluster attestation signer:** `greengate cluster sign [--watch]`.
  Run in a pod with its own ServiceAccount, it signs a finished detached gate
  run from what Kubernetes recorded about it, and writes the signed
  `x86_64-linux` block to one ConfigMap per Workflow in `attest-signer`.
  - It signs only pods owned by the Workflow (`ownerReferences`), and reads
    the gate ids and the tree from the Workflow object.
  - A missing or unreadable pod is judged again while the Workflow is
    young. A run with no passing gate is recorded as skipped. Expired
    ConfigMaps are deleted.
  - Exit codes: 0 clean, 1 a failed pass, 2 a usage or key problem.
  - Under `--watch`, SIGTERM stops after the current run with 0, SIGINT
    with 130. A second signal ends it at once.
  - The heartbeat at `$HOME/heartbeat` says `clean` or `failed`.
  - See [configuration](docs/configuration.md).
- **`greengate.cluster.signer = in-cluster`**, with
  `greengate.cluster.signer-namespace`:
  - collect reads the signer's blocks, verifies each with git-attest
    (signature, tree, platform, every passed gate), and files it in
    `refs/notes/attest-local/amont-attest`, which origin syncs never touch;
  - the push publishes that block in place of the laptop's
    `x86_64-linux` signature;
  - a tree with no verified block is signed by the laptop as before, and a
    push never waits.
  - Unset, nothing changes. Pending files written by 4.0 still read.

### Changed

- **git-attest 1.8:** a principal ending in `@<arch>-<os>` signs only
  blocks of that platform.
- **rustix 1.1.6** clears RUSTSEC-2026-0486.

## v4.0.0

### Breaking

greengate 4.0 reads and writes only greengate's names: there is no
period where both spellings work. The first 4.0 command in a repository
moves what greengate 3.x left there, once.

To upgrade, in this order (the full steps are in
[install.md](docs/install.md#upgrading-from-3x-to-40)):

1. Wait until no host slot is held (`greengate slots`) and no `amont`
   process runs. The slot names switch once (below), so greengate, relais
   and greenpiste go in together.
2. Install greengate 4.0 with the matching relais and greenpiste.
3. Run any `greengate` command in a repository: it moves that repository.
   Then `greengate migrate --global` for the machine's keys.
4. Rename each repository's committed names with `greengate migrate
   --tracked` (or across a root, `greengate-fleet fix --apply --migrate`; see
   below).
5. Run `greengate doctor`. It exits 1 and names what is left (an `AMONT_*`
   variable, an `amont.*` key, 3.x state, a `greengate.cluster.kubeconfig`
   still under `~/.config/amont/`), with the command that moves it, until it
   exits 0. It does not look at the committed names: the upgrade is done once
   step 4 has moved every repository (any it skipped is named there).

What changes:

- **Configuration and environment.** `amont.*` git config keys are now
  `greengate.*`, and `AMONT_*` variables are `GREENGATE_*`; greenpiste's own
  `amont.agent.*` keys and `AMONT_AGENT_*` variables are not greengate's and
  do not move. An `amont.*` key or `AMONT_*` variable left behind is
  ignored, and `greengate doctor` lists each one.
- **Host slots.** The pair is `GREENHARNESS_HOST_SLOT` /
  `GREENHARNESS_SLOT_DIR`, and the directory is `greenharness-slots`. A lock
  directory cannot be read under two names, so the three tools switch in one
  install with no slot held; installed apart, the host runs two queues.
- **State in `.git`.** Ledgers, markers and the state folder (`amont-*`,
  `amont/`) are moved to `greengate-*` and `greengate/`, in every
  worktree, with their headers rewritten. A 3.x `amont-held` store is
  never moved: the command is refused until `greengate restore` has put
  its changes back.
- **Committed files.** 4.0 still reads `amont.conf`, `amont.pack`, the
  `amont:pack:*` markers inside a manifest and the `<!-- amont:start -->`
  markers where the new ones are absent, until a later release drops that
  fallback: run the sweep before then. `greengate migrate --tracked` renames
  the files (`git mv`; the content and its trust are kept), respells the
  markers and stages the result, in the repository it runs in.
  `greengate-fleet fix --apply --migrate` commits that in each repository of
  a root that is already on a branch named `chore/greengate-names`; one on
  another branch, or with uncommitted tracked changes, is skipped and named.
- **Cluster gates** run in the `greengate-gates` namespace, as
  `greengate-gate-runner`, with `greengate-*` Job and Workflow names and
  `app.kubernetes.io/managed-by: greengate`. Repoint
  `greengate.cluster.kubeconfig` at the kubeconfig the homelab's
  `scripts/greengate-gates-kubeconfig.sh` writes
  (`~/.config/greengate/kube/homelab.yaml`); `greengate doctor` names a
  value still under `~/.config/amont/`.
- **`greengate trust`** without `--show` prints its listing and verdict
  on stderr, like its other messages; `greengate trust --show` is the
  command whose stdout is data, so a script that read `trust`'s stdout
  reads `trust --show` instead.
- **Unchanged:** the `amont` and `amont-fleet` executables (hook shims
  still call them), the `__AMONT_BIN__` shim placeholder, the
  `refs/notes/amont-*` namespaces, and the `amont-snapshots` repository.

To go back to 3.x, before installing it: run `greengate migrate --reverse`
in each repository and `greengate migrate --reverse --global` once, revert
each sweep commit, and point `amont.cluster.kubeconfig` at the 3.x
kubeconfig. 4.0 leaves a reversed repository (or the machine's keys) alone
until `greengate migrate` (or `greengate migrate --global`) is run again.

### Changed

- The host slots count physical cores (ADR-0021). On a machine with
  hyper-threads the logical count doubled the queue: a 6-core, 12-thread
  laptop ran 6 slots of 2 jobs, 12 jobs on 6 cores. It now runs 3 slots of 2
  jobs, and admits a second holder while the load is below 6 rather than 12.
  Machines without hyper-threads (Apple Silicon, most CI runners) are
  unchanged. `greengate.hostCores N`, or `GREENGATE_HOST_CORES`, sets the
  count by hand: `12` restores the old sizing on that laptop.
- The slots crate now reads `greengate.hostCores` and `greengate.hostSlots`
  for every client, so relais and greengate size the one queue from the same
  numbers.

### Added

- A waiter says why it waits, after whom it waits behind: another waiter
  ahead, slots full, the load at or above the core count, or the
  one-per-minute ramp, and points once to `greengate slots`.
- `greengate slots` names the threads where they differ from the cores, and
  tags a count that plain detection did not set; `--json` gains `cores` and
  `cores_source` (a stable token: `env`, `global`, `system`, `detected`,
  `logical_fallback`, `limited_by_affinity`). `greengate doctor` prints the
  host cores and the host slots on stderr, one line each with its source.

### Fixed

- A host with no `greengate.*` key in its git config no longer gets a
  "git cannot report config scopes" warning: git's exit 1 for no match is
  read as no keys.
- `waits.jsonl` lines carry `"cores"`, and `"cap"` where the sizing is
  known, so lines from before and after a sizing change can be told apart.

## v3.2.0

### Added

- `set rootRunsMembers test,typecheck` in `amont.conf` declares which of a
  workspace root's gate scripts already run every member, so the push stops
  running them again in each changed member. A monorepo whose root script is
  recursive (`pnpm -r test`) ran every changed member twice. greengate keeps no
  list of runners or flags: the repository declares it, and the push, when a
  script ran at the root and in members with nothing declared, says it may be a
  repeat and names the line to add (`none` silences it). Members are those the
  workspace names (`pnpm-workspace.yaml`, else `package.json` `workspaces`); a
  package outside them, or a file greengate cannot read, still runs. A local
  `git config` can only remove names from the committed line. The push prints
  one line for the members it skipped, naming the root's command, says when a
  declared workspace could not be read, and announces each package it runs (a
  count of the packages that run). greengate 3.1 and earlier report the new line as an
  unknown key at every run, without blocking, until upgraded.

## v3.1.0

### Fixed

- A resumed release of an older tag no longer moves what installers read as
  current. On 2026-11-10 a dispatch of v3.0.0, run to finish its npm publish,
  rewrote the Homebrew formula back over v3.0.1. The tap job now reads the
  tap's formula first and leaves a newer one alone; npm publishes an older
  version under the `backport` dist-tag rather than `latest`; and GitHub does
  not mark it the latest release. `scripts/release_order.py` answers both
  questions, with its own tests. A dispatch runs the workflow as it was at
  the tag, so this protects resumes of releases from the next one on.

### Changed

- A blocking commit-time declaration now also fires at commit on the files its
  push twin reads. `pre-commit cargo-test *.rs` stands in for the built-in
  `pre-push-cargo-test`, which also runs for `Cargo.toml`, `Cargo.lock`,
  `rustfmt.toml` and the toolchain pin; a commit changing only one of those
  fired neither side, earned no stamp, and the push ran the whole suite again
  without saying why (2026-11-10: a land that held for two hours). The twin is
  the built-in of that short name, a `pre-push` line of the same name, or, for
  `typecheck`, `test:unit` and `test`, the npm push gate. A `files` declaration,
  a `warn` one, and one whose twin has no patterns are left as written. The
  commit says so when it tests only through its twin's files
  (`cargo-test: Cargo.lock is read by pre-push-cargo-test — running it at commit`).
- When a same-named commit-time declaration does not vouch for a push, the push
  now says why before it runs the gate: what the declaration covers and what it
  misses (with the `amont.conf` line to edit), that it is a `warn` check, that
  `hook.skip` switched it off, which opt-in marker is missing, or that its
  program was not found. These were silent, a refused push included. Exit codes
  are unchanged.
- `greengate list --json` gains trailing `scope_from_twin` and `scope_twin`
  fields, and the text view a continuation line under a widened row.
  `scope_files` and the fields before them are as they were; read `--json`, not
  the indented lines.

## v3.0.1

### Fixed

- The push gate's `cargo test --workspace` runs once per workspace, not once
  per touched member crate. Each changed file maps to its nearest
  `Cargo.toml`, which for a member is its own manifest, and the gate ran the
  whole suite from each one in turn: a change to six crates of one workspace
  ran it six times, under a single "running cargo-test" line. Roots now
  collapse to the workspace root cargo reports (`cargo locate-project
  --workspace`); `cargo fmt --all` and clippy's workspace mode collapse the
  same way. When more than one run is still due, each is announced
  (`cargo test: 1 of 2, in tools/x`), also in a piped run.

## v3.0.0

amont is now **greengate** (Green Harness ADR-0064). The command, the crates
and the packages change name; the names it reads stay, and every hook a 2.x
install wrote keeps working.

### Changed

- The binaries are `greengate` and `greengate-fleet`. Every message, usage
  line, error prefix and `--version` (`greengate 3.0.0`) says greengate, from
  one names module. `greengate install`, `install.sh`, `install.ps1` and the
  Homebrew formula also place `amont` and `amont-fleet` beside them as
  **copies**, written by rename (a commit during an install never finds the
  binary missing), so shims baked to `…/amont` keep running the new build. A
  2.x `amont install` over the alias replaces only the alias. The alias is
  the same binary, so `amont --version` answers `greengate 3.0.0`: a script
  that reads the first word of it sees the new name.
- `install`, `enroll`, `init` and `uninstall` print their report on stderr,
  in one stream and in order; stdout is left for data. A script that read
  `amont install`'s stdout reads stderr now.
- **2.x installers and CI images now receive 3.0.0 under the name `amont`.**
  Each release ships `amont-<version>-<target>` archives beside the new
  `greengate-<version>-<target>` ones, holding the same build as regular files
  `amont-<v>-<t>/amont` and `amont-fleet`, because 2.x `install.sh`, the
  homelab runner image and anything else that builds that name from
  `releases/latest` keeps doing so. They ship until a census finds no 2.x
  consumer.
- New shims bake `greengate` and fall back to `~/.local/bin/greengate`, then
  `amont`, then PATH; their install hint names greengate. `greengate-fleet`
  finds `greengate` on PATH, then `amont`, and reads a shim rendered by the
  2.3.1 template, or baked to `amont` beside the binary, as current: 3.0.0
  reports no repository drifted, and `fix --apply` rewrites none of them.
- Crates: `greengate`, `greengate-fleet`, `greengate-runtime`, and the two
  shared with greenpiste and relais, `greenharness-quiet` and
  `greenharness-slots`, all at 3.0.0. The `amont-*` crates stay at 2.3.1,
  neither republished nor yanked. `cargo install greengate` places no alias:
  run `greengate install` once for it.
- Homebrew: `fredericrous/tap/greengate`. The tap renames `amont` to it, so
  `brew upgrade` moves an installed amont over.
- npm: `@greenharness/greengate` (its `bin` maps both `greengate` and
  `amont`) and six `@greenharness/greengate-<target>` packages, by trusted
  publishing. npm's `amont` stays at 2.3.0 and is deprecated towards it.
  v2.3.1's npm publish had failed (`NPM_TOKEN` hit npm's 90-day limit,
  `E401`); the job now holds no npm secret.
- Each release ships `greenharness.toml`, the manifest grh pins, with the
  sha256 of each unix tarball, checksummed and attested with them; a
  released asset is never uploaded again under the same tag.
- Unchanged in 3.0.0, and read under both names in a later release: config
  keys (`amont.*`), `amont.conf`, `AMONT_*` variables, ledgers and state
  paths under `amont`, the AGENTS.md generated block, signed-notes refs.

### Before this release

- npm stays at 2.3.0 until the rename to greengate. v2.3.1's npm publish
  failed (`NPM_TOKEN` hit npm's 90-day limit that day, `E401`), and the
  release workflow's npm job is now off: the rename publishes
  `@greenharness/greengate`, sets up npm's trusted publishing once on it, and
  deprecates `amont` towards it. `npm i -D amont` keeps installing 2.3.0,
  which works. The GitHub release, crates.io and the Homebrew formula carry
  every version. The job itself already publishes by trusted publishing
  (OIDC, npm 11.6.2) and holds no npm secret, ready for the new packages.

## v2.3.1

### Changed

- The repository moved to [greenharness/greengate](https://github.com/greenharness/greengate),
  the first step of its rename to greengate (Green Harness ADR-0064). Old
  `fredericrous/amont` URLs redirect: git remotes, the web pages, the API,
  release downloads and the raw `install.sh`. The manual moved to
  <https://greenharness.github.io/greengate/>; its old address does not
  redirect. The installers, `amont --help`, the CI templates, the issue
  templates, the crate and npm `repository` fields and the docs name the new
  home. The binary, the crates, the npm package and the formula keep the
  name `amont` for now. Installed hooks keep the old install-hint URL until
  the rename re-installs them; it redirects.
- The tap rewrite (`scripts/bump-tap.py`) writes the new owner into the
  formula's four `url` lines and its `homepage`, and accepts a formula still
  on the old owner. `scripts/test_bump_tap.py` checks it, in `make lint`
  and CI's `rust` job.

## v2.3.0

### Added

- A land waits for a host slot once. Inside a rehearsal, land's pre-stage
  included, a pre-push keeps its slot from one heavy gate to the next
  instead of queuing again, and in land's pre-stage only, a heavy `warn`
  gate waits at most `amont.warnSlotWait` (default 600 s, 1 to 3600) and then
  runs unqueued, never deferred. `waits.jsonl` lines gain `pid`, and those
  written by amont's checks `name`, `session`, `rehearsal` and `prestage`;
  a handoff is a new value of the `outcome` field, `handed`. A parked slot
  is released before a gate runs on the cluster executor, which takes no
  host slot (ADR-0016). A grant also removes the hidden `holders/` temp
  files of dead processes. An older amont binary under a newer
  `rehearse` reads the new `prestage;detached=…` marker as no detached
  gates.

## v2.2.2

### Fixed

- amont #436: `amont slots` names the session holding each slot. A holder
  read `CLAUDE_SESSION_ID`, which Claude Code never sets, so its session was
  always empty; it now reads `CLAUDE_CODE_SESSION_ID`, then
  `RELAIS_SESSION_ID`, then the old name, and each line ends `session <first
  8 characters>` (`--json` keeps the full id). A push rehearsal's holder
  names the worktree it was taken from, not its temporary snapshot.

## v2.2.1

### Fixed

- amont #431: `amont land` no longer refuses with `evidence-missing` over a
  heavy `warn` gate on a busy host. Inside a rehearsal, land's pre-stage
  included, the gate waits for a host slot (up to `amont.timeout`) and runs;
  plain pushes and commits are unchanged and still defer a `warn` gate at
  once. The deferral advice now gives every deferred gate, `warn` or
  `block`, its own command that waits (`AMONT_ON_BUSY=wait amont run --raw
  <gate>`), and offers `set onBusy wait` only for the `block` checks, since
  it cannot stop a `warn` gate deferring.

## v2.2.0

### Changed

- **A commit a quick check refused no longer waits for the heavy ones**
  (ADR-0020). Pre-commit ran every check at once, so `cargo test` ran its
  whole suite for a commit `cargo fmt` had already refused in seconds. Now
  the Light checks run first, and the Heavy ones (clippy, go vet, pyright,
  declared `heavy` and moved gates) start only when no Light check blocked.
  Otherwise each Heavy check the change reaches is reported, once and in
  every output mode, as skipped:

  ```
    ↷ 2 check(s) skipped because pre-commit-cargo-fmt failed: pre-commit-clippy, pre-commit-cargo-test
    fix the failures above and commit again; to run one now:
      amont run pre-commit-clippy
      amont run pre-commit-cargo-test
  ```

  A skipped check earns no stamp, so the corrected commit runs it. A passing
  commit starts its Heavy checks once its slowest Light check finishes.
  `amont run` follows the same waves. `git config amont.failFast false`, a
  trusted `set failFast false`, or `AMONT_FAIL_FAST=false` for one run
  restores one wave. `<common-dir>/amont-waves` records the wait and what was
  skipped, one line per commit.

## v2.1.0

### Added

- **`amont attest covered --strict`** (#271): exits 3 when an attestation
  for the checked-out tree was found but its signature did not verify, where
  the default fail-open answer is 0. Either way the rejection is now named
  on stderr ("an attestation was found but did not verify: …"), so "nobody
  attested this" and "somebody attested it and the signature is bad" are no
  longer the same silence. stdout keeps its covered-names-only contract.
- `amont tree-parity` and `pre-commit-tree-parity` now compare a CI step
  skipped on a built-in test gate (`pre-push-cargo-test`, `pre-push-go-test`,
  `pre-push-pytest`, `pre-push-run-tests-js`) with that gate's local command,
  and warn when they differ (#288): CI was skipping a step on a signature of
  another command. A warning, never a failure; the accepted equivalences are
  in docs/ci.md.

### Fixed

- `pre-commit-prettier` no longer runs in a repository that never chose
  prettier just because a dependency hoisted `node_modules/.bin/prettier`
  (#307). A prettier config file, or `prettier` in the root package.json, is
  the opt-in; `amont list` now reads the same config names as the check.
- When amont cannot locate the index being committed, every declared
  pre-commit gate is now refused, not only an `index` one: a gate reading
  `$AMONT_INDEX_FILE` could fall back to the default index and pass blind.
  The refusal carries git's own reason (`safe.directory`, not a repository),
  and a git dir whose name ends in `\r` is no longer cut short (#411).
- `amont land --json` no longer prints a credential carried in the push URL:
  a password, or the user part of an http(s) URL, reads `***` (#411).
- A declared `heavy` pre-push gate is now owed before the connection
  whatever its scope (#414). A `*` declaration can be any command; one ran
  for over a minute inside `amont land`'s own push. It is stamped by a
  rehearsal, `amont land` and `amont run --stamp`, and a bare push without
  that stamp refuses, as for a scoped gate. A light `*` gate still runs in the
  hook.
- The "git opened its connection to the remote" advice is no longer printed
  inside a rehearsal snapshot or `amont land`'s pre-stage, where no
  connection is open (#414).
- A pre-push gate that passed in a working tree with uncommitted tracked
  changes is no longer attested for CI on the pushed commit (#289): it tested
  what was on disk, not the commit. The attestation now signs, per pushed
  tip, only the gates that saw that tip's content (a clean HEAD, a rehearsal
  snapshot, or a checkout under `amont.testPushedTree`), the same rule the
  push stamps follow. With `amont.pushStamps false`, a dirty tree no longer
  writes an audit record either. CI runs what is left unattested.

## v2.0.1

### Fixed

- **A push no longer re-runs a paired suite on a tip that already passed it**
  (ADR-0019). A push-side twin such as `pre-push-cargo-test` was skipped
  only when every pushed commit in its scope carried the commit-time stamp,
  so one older commit without it — made without hooks (relais's
  `commit-tree`), or deferred on a busy host — ran the whole suite again on
  code whose tip had passed. Now a ref is covered when its tip's own stamp
  key (tree, declared inputs, canonical tree) holds the pair's token, and a
  second line says so: `the code at tip <sha> passed at commit`. A pair
  declared with the `files` marker keeps the per-commit rule; a command that
  picks the staged paths itself should carry `files` if it has a `pre-push`
  twin (`docs/custom-checks.md`).

## v2.0.0

### Changed

- **A heavy push gate no longer runs while git holds the connection open**
  (ADR-0018). git connects to the remote before it runs `pre-push`, so a test
  suite or an audit run there held the connection for as long as it took, and
  a forge dropping the idle session failed a push whose gates had passed. A
  bare `git push` whose scoped push gates have not run on its tree is now
  **refused** at once, naming the gates and `amont land`. This is a breaking
  default: a script that pushes bare exits non-zero where it used to run the
  gates. `git config amont.pushGates inline` restores the old behaviour, per
  repository or `--global`. After upgrading from before 1.70.0, commit-time
  stamps no longer count, so the first bare push of an existing branch is
  refused once; `amont land` clears it.

### Added

- **`amont land` runs the push gates first**, on a snapshot of the exact
  commit, with no connection open, then pushes; the push itself skips them. A
  failing gate pushes nothing. `--json` adds a `gates` object (`owed`, and
  `prestage`: `stamped`, `ran`, `failed`, `refused`, `interrupted`) and a `ref`
  field.
- **`amont land --tag <name>`** pushes one existing tag the same way: the gates
  its range owes and, for a `v*` tag, the release audits run on the tagged
  commit first. A tag already on the remote is refused; `--dry-run` says
  `would-land`.
- **Dependency audits leave the connection too.** Wherever an audit runs on
  the pushed content, its report is recorded in `refs/notes/amont-audit`
  (local, never pushed), keyed by the lockfiles for a branch push and by the
  tree for a `v*` tag. A push with a fresh record replays it against today's
  waivers, without running the tool. Freshness is `amont.auditMaxAge` (24 h);
  a report that could not check lasts one hour.
- A gate that completed without passing (a warning, a missing tool) is
  recorded in `refs/notes/amont-gate-done`, never as a pass, so a refusing
  push does not ask for it again while the record holds.

## v1.70.0

### Fixed

- **A declared pre-commit gate judges the index `git commit` is sealing.**
  `git commit -a` and `git commit <paths>` seal a temporary index that git
  names to the hooks only in `GIT_INDEX_FILE`, and amont strips every `GIT_*`
  variable before a declared command runs. A gate that reads the index
  (`git diff --cached`, `amont-agent suppressions --staged`) therefore judged
  the old one, passed on nothing, and its pass was stamped onto the tree
  actually committed. Upgrading voids those passes: every declared pre-commit
  gate's stamp token gains a version, so each gate runs once more, even
  behind a wrapper script. Pre-push tokens are unchanged.

### Added

- **`AMONT_INDEX_FILE` and `AMONT_INDEX_GIT_DIR`** for every declared
  pre-commit command: the absolute index being committed, and the absolute git
  dir it belongs to. Git never reads either, so a test suite's fixture
  repositories are untouched; a consumer honours the index only where its own
  `git rev-parse --absolute-git-dir` matches. Neither is set on pre-push, and
  an inherited value is always removed first.
- **The `index` command-column marker** (pre-commit only, not beside
  `platform=any`): that one command also gets `GIT_INDEX_FILE`, for a tool
  that reads the index through git and cannot be taught the variable. When the
  index cannot be located, an `index` gate is refused rather than run blind.
  An older amont reads `index` as the program name and only warns.

## v1.69.0

### Added

- **A rehearsal that outlives the laptop** (ADR-0017). `amont rehearse
  --cluster`, or `git config amont.rehearse.cluster true` for the post-commit
  rehearsal, sends the `platform=any` gates a rehearsal would run, and the
  cluster may take, to one Argo Workflow (a pod per gate), and returns. The code
  goes in as a Forgejo snapshot commit (`amont.cluster.snapshotRemote`, read
  back before anything is submitted) or is fetched from a pull mirror that
  already advertises HEAD (`amont.cluster.mirrorRemote`, `amont.cluster.mirror`).
  The next commit or push, `amont stamps`, `amont cluster collect` and `amont
  rehearse --status` collect what finished into cluster tokens, from the pod's
  recorded facts only and under the identity frozen at submission; the push then
  skips those gates and signs the `x86_64-linux` attestation as for a Job-lane
  pass. The submission is written to `cluster-pending` before anything is
  created and a lost answer is reconciled, never repeated. `rehearse --stop`
  terminates the Workflows. With none of the new keys set nothing changes.

## v1.68.1

### Fixed

- **No colour codes off a terminal** (decisions ADR-0021,
  `cli.output.no-color-off-terminal`). The ✓ ✗ ! signs and highlighted
  fragments are painted only when stdout is a terminal, so a CI log, a
  redirected file or an agent's captured output reads as plain text. A git
  hook run by a person in a terminal is unchanged. `FORCE_COLOR` turns colour
  back on through a pipe; `NO_COLOR` and `TERM=dumb` still turn it off.

## v1.68.0

### Added

- **prettier and eslint say which copy they ran** (ADR-0019). A tool the
  checkout's root `package.json` does not declare, taken from PATH or npx's
  cache, still runs, plus two warning lines: its version and where it came
  from, then the command that pins it (`pnpm add -D --save-exact
  prettier@3.9.10`, with the checkout's manager). A tool `package.json`
  declares but nobody installed no longer falls back to PATH's copy: the check
  does not run, says `run pnpm install`, and does not block the commit. The
  `--version` probes are bounded at five seconds and kill their whole process
  group, and a `node_modules/.bin` copy runs exactly as before. A tree-gate
  version probe whose tool exits 0 but leaves a child holding its output now
  keeps that answer once the child's group is killed (it used to time out);
  a cancelled probe still answers nothing.

## v1.67.0

### Added

- **A gate may run on the homelab cluster** (ADR-0016). A declared check
  marked `platform=any`, in a repository whose trusted `amont.conf` says
  `set executor cluster`, runs as one Kubernetes Job when the machine's git
  config names `amont.cluster.kubeconfig` and an `amont.cluster.image` pinned
  by `@sha256:`. It takes no host slot. `set clusterPrepare <cmd>` runs a
  step in the checkout before the gate. The cluster proves only passes: a
  failure there, or any trouble reaching it, re-runs the gate here unchanged,
  the local result is the verdict, and one line goes to `amont/cluster.log`.
  A cluster pass is recorded in `refs/notes/amont-gate-cluster` under its own
  identity (the command, the prepare step, the image digest), never as a
  local stamp or a laptop attestation; a commit or push of the same tree
  reuses it, and a new image runs the gate again. `platform=any` with `fix`
  or `files` is a broken line. An older amont reads the marker as the program
  name, so add it once everyone has upgraded.
- **A cluster pass is attested for CI on `x86_64-linux`.** pre-push signs a
  second block per pushed tip, `platform x86_64-linux`, naming only the
  `platform=any` gates the cluster proved on that tip's tree; the laptop's
  block never names them. `amont stamps` accepts such a block for those
  gates, so they read `attested`; `amont attest covered` is unchanged. A
  `platform=any` push gate whose commit twin the cluster proved on every
  pushed tree is gated at commit, not run again.

### Fixed

- **Ctrl-C or `kill` during a cluster gate never falls back to a local run,
  and asks for its Jobs to be deleted.** The signal is recorded in the
  handler itself, so a gate whose `kubectl` died of the same Ctrl-C can no
  longer reach the local re-run before the cleanup. Every Job carries an
  `amont.run` label for its run: the cancel deletes by name once the Job is
  known, and by that label while `kubectl create` is still in flight or its
  answer was lost (it timed out, or the signal landed first). A Job whose UID
  `kubectl create` did not print is deleted by name instead of holding its
  slot until the deadline. A second signal still ends amont at once and
  leaves the Job to its deadline.
  The bundle-too-big line names the size, the cap in MiB and the setting to
  raise; "the cluster did not answer" is said once per hook, not once per
  gate (every gate still logs it), and later gates no longer announce a
  cluster run.

## v1.66.2

### Fixed

- **A deferred check no longer reports a failure it never had.** When the busy policy defers a heavy check to CI, its refused spawn used to reach the check as a failed run, so a deferred `clippy` printed "Clippy warnings" and a deferred `cargo-test` printed "Rust tests failed. Push aborted." right before the line saying it was deferred and the commit or push went on. A deferred check now prints only the deferral, as `warn` lines already did.
- **A `warn` check never waits for a host slot.** A check whose severity is `warn` cannot stop a commit or push, so on a busy host it now takes a free slot or defers to CI at once, under either busy policy, instead of holding the push, and its open connection to the remote, while it queues. adr-lint's `cli-probe` held pushes for over 30 minutes this way.

## v1.66.1

### Fixed

- **npm carries 1.66.1.** 1.66.0's npm publish failed: Sigstore already
  logged its platform tarball (409), so no re-run could publish it with
  provenance. 1.66.1 is the same code as 1.66.0, and the other channels
  (GitHub release, Homebrew, crates.io) carry both.

## v1.66.0

### Added

- **`amont run --stamp [<gate>…]`** (ADR-0015) runs the gates on HEAD of a
  clean worktree and stamps the tree the way the commit and push hooks do, so
  a later commit or push of that exact tree skips them. It is for a tool that
  verifies a tree in a worktree of its own (relais). A commit-time gate's
  token goes on the tree note, a push gate's on the tree and the commit, and a
  push gate covered by its commit-time twin is not run twice. A dirty
  worktree is refused (exit 2); a failed gate exits 1; a deferred or unjudged
  one writes no token and exits 4. Nothing is signed: the pre-push hook still
  signs what it finds stamped.
- **`amont stamps [--json] [--tree <rev>] [<gate>…]`** reports each gate as
  `stamped`, `attested`, `deferred` or `absent` for a tree, for the gate as it
  is declared now — the published query relais reads instead of the notes.

## v1.65.1

### Fixed

- **A gate with nothing to judge is no longer stamped as passed.** At
  pre-commit, a declared gate whose scope matched no staged file returned
  `Passed`, so a commit that only touched files outside its scope (a plan
  edit, say) was stamped `gate@…` for a run that never happened. When an
  earlier commit had deferred that gate on a busy host, the two commits
  could share a canonical key (it ignores `docs/plans/` content), the
  deferred commit inherited the token, and the push attested the gate to CI.
  Such a gate is now `Inert`, as a docs-skip already was: nothing is
  stamped, and the push twin defers or runs as it should.

## v1.65.0

### Changed

- **A heavy check runs at its share of the cores, not all of them.** A hook
  check or `amont slot run` command now gets `MAKEFLAGS`, `CARGO_BUILD_JOBS`,
  `RUST_TEST_THREADS` and `NEXTEST_TEST_THREADS` set to
  `max(1, weight × cores / cap)`, the formula relais already used, so six
  holders on 12 cores no longer run 72 jobs at once. That includes a check
  that runs unqueued after its slot wait. A value the check or its parent
  already set wins. `amont slots` and `waits.jsonl` show each holder's
  `jobs`. In `amont-slots`, `parallelism`, `width_env`, `bound_width` and
  `record_wait_jobs` are new, `Holder` gains `jobs`, and `record_wait` is
  unchanged.

### Fixed

- **`amont --bogus --help` prints the help and exits 0**: help wins over a
  word amont does not know (cli.help.help-and-version). An unknown word alone
  is still a usage error with exit 2, and a hook's own arguments, `--help`
  included, still reach the hook untouched.

## v1.64.0

### Added

- **`amont uninstall --repo`** removes this repository's shims and
  bookkeeping and nothing else: the machine's template dir, `init.templateDir`
  and the binary stay exactly as they were. Like a plain uninstall it forgets
  the repository's attestations and gate stamps and revokes its `amont.conf`
  trust, so arming it again needs `amont trust`. It is what an installer that
  armed one repository runs to disarm it (`grh`, ADR-0050).
- **`amont list --json` says what is installed.** Two new fields,
  `installed` (this repository) and `template_dir` (the machine's), read the
  shim files themselves: `present`, `absent`, `partial` or `unknown`, with the
  binary each shim bakes. The format stays `amont-list-v1`.

## v1.63.0

### Changed

- **A commit's own heavy checks are no longer spaced apart.** The host
  slots admit at most one new job every 60 s, so that separate jobs on an
  idle machine do not all start at once. That spacing also applied to one
  commit's own checks, and one commit waited 10m48s behind its siblings. A
  check whose process already holds a slot now skips it; the load test and
  the cap still apply.
- **For crate users**: `amont_slots::Probe` gains `own_held`, the slots the
  asking process holds. A new public field, hence a minor version.

## v1.62.0

### Added

- **One host queue for every heavy job** (ADR-0014). The host slots are now
  `amont-slots`, a new std-only crate on crates.io and the one
  implementation relais will link instead of its copy. Waiters are served in
  order, a waiter says whom it waits behind (`queued behind relais: cargo
  test (amont-wt-x, 4m)`), and every acquisition is logged to
  `waits.jsonl` in the slot directory. `docs/host-slots.md` is the contract.
- **`amont slot run -- <command>`** runs any heavy command in that queue.
  It passes the exit status through, and exits 75 without running anything
  when no slot frees within `--max-wait` (default 90 s), unless
  `--on-timeout run`. **`amont slots [--json]`** lists holders and waiters.

### Changed

- **The slot count follows the machine** when `amont.hostSlots` is unset: at
  most half the cores, a new holder only while the one-minute load is below
  the core count, at most one per 60 s, and the first always. It used to be
  a fixed quarter of the cores. `git config --global amont.hostSlots N`
  fixes it as before.
- **Only the process that took a slot holds it**: a daemon a command leaves
  behind never keeps a slot.

## v1.61.1

### Fixed

- **npm has 1.61.x again.** The 1.61.0 npm publish stopped half-way:
  Sigstore answered 409 for a tarball npm's own retry had already logged,
  and no re-run could get past it, since the same tarball gets the same
  answer. 1.61.1 is 1.61.0's code, published everywhere. A release re-run
  now treats that 409 as "already published" when the registry has the
  version, and names the cause when it does not.

## v1.61.0

### Added

- **A busy host can defer heavy gates to CI** (ADR-0013). `set onBusy defer`
  in `amont.conf`, with `set slotWait <seconds>` (default 60), turns a heavy
  check whose host slot does not free in time into a deferral: it does not
  run, never blocks, earns no stamp and is never attested, so CI runs it.
  The hook says which checks it deferred and how to run one now
  (`AMONT_ON_BUSY=wait amont run <id>`). The default, `wait`, is the
  behaviour so far. Declare `defer` only where CI runs every heavy gate.
- **Declared checks can be heavy**: the `heavy` marker on an `amont.conf`
  line, or a line that moves a built-in heavy gate (`pre-commit
  cargo-test`), now queues for a host slot like clippy and the built-in
  suites. An amont older than this reads `heavy` as part of the command, so
  add it once everyone reading the file has upgraded.

### Changed

- **A gate deferred at commit defers at push too**, instead of running the
  suite with the remote's connection open; a deferral can only move a gate
  to CI, never make it pass. A commit never defers behind its own checks, a
  push waits at most one `slotWait`, and a rehearsal always waits.
- **For contributors**: CI pins aval 1.11.0, which reads the refreshed
  fleet pack's `governs:` rule fields.

## v1.60.0

### Added

- **`amont-quiet`, a new std-only crate on crates.io**: the one
  implementation of the quiet-run active entry, the JSON file per running
  check that relais's pane tails (decisions ADR-0039). amont writes through
  it now, and amont-agent and relais will too, in place of their own copies.
  `docs/quiet-runs.md` is its contract and lives in amont.

### Changed

- **The active entry follows one set of rules**, chosen where the copies
  disagreed. An empty `HOME` now names no directory: amont used to write a
  relative `.local/state/quiet/active` under the repository. A pid counts as
  gone only when `kill` says `ESRCH`. A pid that is no process (zero,
  negative, wider than an `i32`) is dead and never signalled. The temp file
  is `.<id>.json.tmp`, created new, so a planted symlink is never followed,
  and a sweep removes temps older than an hour, including the
  `<id>.json.tmp` files earlier versions left behind.
- **A release publishes nothing until every platform is proven**: the tag
  waits until main's CI has attested macOS, Windows and the load scenarios
  for the tagged tree, while a pull request now proves Linux only.
- **For contributors**: `scripts/check-no-deps.sh` also checks build
  dependencies and every target, and allows `amont-quiet` by name while its
  own tree is empty, as it allows `git-attest`. The release-gate tests no
  longer share a temp directory, which made them fail together on a busy
  machine.

## v1.59.0

### Added

- **`amont-fleet --json` measures attest's contract step** (decisions
  ADR-0037). Each repository gains `attest`: `deprecated_opt_out` (only `set
  planExempt off` opts it out of the canonical tree), `spec_with_gates`, and
  every attest action pin with the release it names. The scan counts
  `repos_with_deprecated_opt_out` and `repos_pinning_attest_before_1_7`;
  `git-attest` 2.0.0 waits for both to be zero. Read from HEAD through the
  `git_attest` library.

### Changed

- **For contributors, a faster test suite**: `cargo test --workspace` takes
  about 90 s instead of about 230 s. The integration tests are one binary
  (`crates/amont/tests/it/`; `make test RUN=<file>` still works), so a
  change rebuilds in seconds. amont's fixed waits are shortened in test
  builds only (`AMONT_TEST_CLOCK_SCALE`), and the real-clock load scenarios
  run in CI (`make test-load`). `scripts/mutants-check.sh` and the
  `mutants` workflow check that a branch deleting tests leaves no mutant
  uncaught.

## v1.58.0

### Added

- **`manifest_severity` in `amont list --json`** (additive; still
  `amont-list-v1`): for a declared check, the severity its `amont.conf` line
  says, trusted or not. `declared_severity` reads `warn` for a check that
  cannot run, an untrusted one included, so a reader asking what a fresh
  clone declares (relais's `init --detect`) had no way to know; `null` for a
  builtin and for a line that did not parse.

### Changed

- **amont calls attest for the attestation format** (decisions ADR-0037).
  The payload, the spec, fingerprints, the canonical tree, the note keys,
  signing, the publish loop and the verifier come from the `git_attest`
  library; amont's own copies are gone. `amont-runtime` gains that one crate,
  std-only, allowed by name in `scripts/check-no-deps.sh` only while its own
  tree is empty. The notes amont publishes are unchanged.
- **`amont attest covered` judges with attest's full verifier.** Its flags,
  output and exit code are the same, but it now reads input fingerprints, the
  canonical tree and every block of a note, as CI's action does, so it covers
  gates it reported uncovered before (relais, its one caller, skips more), and
  a stale fingerprint no longer covers anything. Without `--principal` it
  accepts whoever signed, if that key is in the signers file, instead of the
  file's first entry, which silently uncovered every other signer on a team.
- **`amont attest check-inputs`** runs attest's completeness proof, which
  `git-attest check-inputs` shares; output and exit codes are unchanged.
- After a notes push, the local mirror is updated only when the remote is
  `origin`, as attest's SPEC says; amont updated it for any remote.
- `set planExempt off` in `amont.conf` is still honoured; `amont list` says on
  stderr that it is deprecated in favour of `@plan-exempt off` in
  `attest-inputs`, attest's own file.
- The provenance record's specification moves from attest's SPEC to
  `docs/provenance.md`: it is amont's.
- The canonical-tree tests no longer vendor attest's `canon.txt`: attest's
  library is tested against it where it lives.

## v1.57.0

### Added

- **The provenance record is signed and published.** When amont-agent's
  implementation-review hook passes a push that carries a plan, it leaves an
  `amont-provenance-v1` payload (the plan and its body-sha, the review
  verdict, the preview outcome, the tree and the branch patch). With
  `amont.attest` on, pre-push now signs it with the attestation key under its
  own namespace, `amont-provenance`, and publishes it to
  `refs/notes/amont-provenance`, keyed by tree and by commit (decisions
  ADR-0036, attest SPEC `amont-provenance-v1`). It runs whether or not a gate
  passed, refuses a payload whose `tree` is not the pushed commit's, keeps the
  payload when the publish fails, and never blocks a push. CI never reads it.
  `.github/allowed_signers` lists the new namespace.
- **The signer writes the record's `canon`.** The payload amont-agent hands
  over carries no `canon` line; pre-push computes canon(T) of the pushed tree
  (in the repository's own object format, whatever `planExempt` says) and
  inserts it after `tree` before signing, so every signed record's `canon` is
  the canonical tree attestations use. A payload that already carries a
  `canon` line was written by a pre-release amont-agent: it is not signed and
  not removed, and pre-push names the file to delete. When canon(T) cannot be
  computed nothing is signed and the payload waits for the next push. The
  canonical-tree tests read attest's `tests/vectors/canon.txt`, vendored.

## v1.56.0

### Added

- **Plan-only commits reuse every gate with no declaration.** With attest
  1.5.0, a repository that declares no `attest-inputs` file reuses a gate's
  result on any tree that differs only in the *content* of the top-level
  `docs/plans/`: the closing plan commit of a branch no longer re-runs the
  suite, locally or in CI. A plan added, deleted or renamed, or any other
  path changed, still re-runs everything. A push adds `canon <fp>` to the
  signed block and files it under the canonical key; the local stamps are
  filed under the canonical fingerprint. A repository with a valid spec keeps
  its declared route; an invalid, ambiguous or unlistable one gets neither.
- **`set planExempt off`** in `amont.conf` opts a repository out, for a gate
  that reads the contents of a plan. It is read from the committed bytes by
  every producer and verifier and fails narrow. The line is strict here:
  exactly `on` or `off`, once, plain blanks; anything attest would read as
  "on" is a broken line rather than a silent opt-out.

### Changed

- Whether a spec exists is read from a successful `ls-tree`, not from a
  `cat-file -e` probe, so an absent spec and a git that failed are different
  answers.

## v1.55.2

### Fixed

- **Pushing a tag no longer rebases your checkout.** `pre-push-pull-rebase`
  synced the checked-out branch whatever the push carried, so pushing a
  release tag from a checkout on a branch that was behind rebased it and
  refused the tag with "push again". It now acts only when the push
  publishes the checked-out branch.

## v1.55.1

### Fixed

- **A version-bump commit is rehearsed, and its push skips the suite.**
  `pre-push-cargo-test` declared `.rs` files only, while `cargo test` ran
  for a `Cargo.toml` or `Cargo.lock` change too. A release commit got
  "nothing to rehearse", then its push ran the full suite (557 s for relais
  0.22.0), and that pass was never stamped, so the next such push ran it
  again. The gate now declares every file it runs for, as does
  `pre-push-go-test` (`go.sum`). A registry test keeps each push suite's
  scope equal to what it consumes.

## v1.55.0

### Added

- **A plan-only commit no longer re-runs a gate whose inputs did not change.**
  A repository that commits `.github/attest-inputs` (or `.forgejo/…`) names
  what each gate reads. A stamp for such a gate is also filed under the
  fingerprint of those bytes, in `refs/notes/amont-gate-inputs`, and honoured
  at pre-commit (judged on the staged tree, so partial staging is judged on
  what will be committed) and at pre-push. The closing commit of a branch
  changes only `docs/plans`, so it reuses the stamp of the code commit before
  it: here, a pre-push rehearsal of 2 s against 32 min. A gate the declaration
  does not name keeps the whole-tree key, as does every gate when the
  declaration is missing, invalid or ambiguous. A tree that tracks `amont.conf`
  offers the route only to a gate whose declared inputs cover it, so a
  scope-only edit still misses. The token's identity (command, tool, amont's
  version) still has to match. Never run `git notes prune` on that ref: its
  keys are not objects.
- **`amont attest check-inputs --require <gate>…`** proves each named gate
  declares every tracked file, by real ancestry: `crates/foo` never stands for
  `crates`, one gate's declaration never covers another's, and only
  `docs/plans/` is exempt. A declared input list is only as safe as it is
  complete, and a new file outside every declaration changes no fingerprint.
  It exits 0 when covered, 1 when something is not, and 2 when there is no
  usable declaration (unlike `attest covered`, which fails open). `--tree
  <rev>` checks a tree other than `HEAD`.

### Changed

- **Gate stamps are keyed by declared inputs as well as the tree.** Recorded as
  ADR-0011, which replaces ADR-0010's stamp key; the fleet counterpart is
  `decisions` ADR-0033. `amont land` (the other half of ADR-0010) is unchanged.

### Upgrading

- Nothing to do. A repository that declares no inputs sees no change, and an
  older amont ignores the new ref, finds no stamp and runs the gate. A stamp's
  identity includes amont's version, so the first push after upgrading re-runs
  each gate once.

## v1.54.0

### Added

- **`amont land --dry-run`** says what a land would push, without pushing:
  the branch, the push URL, the sha and the destination ref, or the refusal.
  No network, no ref written. `--json` adds `dst`, `receipt_dir` and
  `lease` (true with `--force`).
- **Landing receipts.** Every land that is not a dry run writes
  `<git-dir>/amont/land/<started-unix-nanos>-<pid>.json` with the final
  status and the sha it pushed, so what a retry pushed no longer depends on
  the tracking ref. Receipts older than seven days are deleted by the next
  land.

### Fixed

- **A branch tracking `main` lands under its own name.** `git worktree add
  -b <b> origin/main` leaves the branch tracking `main`, and land used to
  follow that and refuse it as a push to `main`. A branch whose upstream is
  `main` or `master` under another name now lands under its own name on
  that remote, and its upstream moves there, as `git push -u` would.

## v1.53.0

### Added

- **`hook.skip` accepts several names joined by commas.**
  `git -c hook.skip=clippy,prettier commit` is the same as one
  `hook.skip` per name, and `git config --add hook.skip a,b` works too.
  Until now a comma-joined value was read as one name that matched nothing,
  and every check ran; the commit looked skipped and was not. Names stay
  exact (a check id cannot contain a comma, so the split is never
  ambiguous, and joining never turns a name into a glob). `amont-fleet`
  lists each name separately and refuses to toggle one that sits in a joined
  value, since no single `git config --unset` can remove it.

## v1.52.0

### Added

- **`amont land` pushes a branch and proves the remote ref moved.** A push
  that exits 0 says the remote accepted something, not that the branch now
  points where you pushed it. `amont land` resolves the one effective push
  URL (`pushurl` and URL rewriting honoured; more than one destination is
  refused), pushes an explicit `<sha>:refs/heads/<branch>` with the pre-push
  hooks running, and reads the same URL back. Exit `0` landed, `1` refused,
  `2` usage, `3` unreachable or accepted-but-unverifiable, `4` accepted but
  the expected tip was not observed (the observed sha is reported; it does
  not claim a lost update, since another writer may have moved the ref).
  `--force` leases on the tip it just read, `--json` prints one document on
  stdout and everything else goes to stderr, ending in a plain verdict line of
  at most 80 columns. One retry, only when the hook rebased HEAD and said
  `push again`. See `docs/configuration.md#amont-land`.

### Changed

- **A gate stamp now names what ran, and only the complete token skips.**
  Stamps were keyed by the tree alone, so a pass made by one binary still
  skipped the run of the tool that replaced it. A token is now
  `<name>@<identity>`: the full command plus the resolved program's path,
  size and modification time (a built-in: its name and amont's version).
  A program that cannot be found earns no stamp and is never skipped on one.
  Stamps from earlier versions are bare names and are not honoured, so each
  costs one re-run; the notes still parse in either direction
  (`amont-gate-v1` is unchanged), though an older amont still matches a bare
  token by its own rules.

### Fixed

- **A commit note no longer hides the tree's push stamps.** After an amend
  that kept the tree, the commit's own note (commit-time scripts only)
  shadowed the tree note, and the push gate ran again for content it had
  already judged. `stamps_for` now reads both.
- **A refused fork no longer makes a gate's identity unknown.** The hash
  behind a stamp identity now retries a spawn the scheduler refused, like
  every other git call on the stamp path, and a failed hash is no longer
  remembered for the rest of the process. Both used to fail toward a cache
  miss, never a wrong skip.

## v1.51.0

### Added

- **A quiet check says it is running, for relais's pane.** While a captured
  check runs under quiet, amont writes one small active-run entry
  (`$QUIET_ACTIVE_DIR`, else `${XDG_STATE_HOME:-~/.local/state}/quiet/active`,
  0600) naming the check, its session (`CLAUDE_CODE_SESSION_ID`) and its
  log; when it ends the entry gains `exit` and `ended` and is left for
  relais's watcher, which shows the run live in its pane (relais
  `docs/quiet-runs.md`). It is written only inside a Claude Code session
  (`CLAUDE_CODE_SESSION_ID` set), and never changes a check's output or
  verdict.

## v1.50.0

### Added

- **A quiet check's tool output goes to a log, not into the result.**
  Under quiet (`amont.quiet auto`, the default when nobody is at a
  terminal — an agent, a pipe), a captured check's tool output is written
  to `<git-dir>/amont/logs/<check>.<pid>.log` as it arrives, tailable as
  `.log.tmp` while it runs, and only a bounded excerpt is kept in memory
  (64 KB, whatever the tool prints). A check that fails, warns, fixes or
  cannot run prints its own messages, each failure block of the tool's
  output in full (cargo's `failures:` section, a pytest traceback, a
  vitest or eslint failure), the runner's exit code and `full log:
  <path>`; inside a stage a passing check prints nothing, as before. Under
  `CI` a failure prints its whole log, which would otherwise go away with
  the runner. A log that cannot be written never changes the verdict: the
  excerpt and `log not written: <reason>` print instead. A passing
  `amont run clippy` printed 3.4 KB of download lines; it now prints
  `ok clippy 17.3s log=<path>`. The excerpt is shared with `amont-agent
  quiet`, held together by golden fixtures and a CI cross-check.
- **`amont run <check>` is captured whatever `amont.progress` says, and
  `--quiet` / `--raw` decide for one run.** A check run by name prints
  `ok <check> <N>s log=<path>` on a pass, and `running <check>, log <path>`
  once it has written output and run 5 seconds.

- **A snapshot installs yarn dependencies.** A directory holding a tracked
  `yarn.lock` is a unit like npm's and pnpm's: yarn 1 installs with
  `yarn install --frozen-lockfile --non-interactive --prefer-offline`,
  yarn 2+ ("berry") with `yarn install --immutable`, told apart by the
  committed lockfile — berry's opens with a `__metadata:` block — so the
  pushed commit decides, and each flavour gets the spelling it accepts
  without a warning. A yarn 1 workspace (the Happier fork) rehearsed and
  pushed in a checkout with no `node_modules`, and every workspace's
  typecheck died on `Cannot find module` having tested nothing (#308).
  `package.json`'s `packageManager` now names any of the four managers,
  and settles a directory holding more than one lockfile. yarn is never
  reused: a frozen install checks the lockfile against the manifests, not
  the installed tree, so `reuse` installs a yarn unit and says so, the way
  it does for npm.

### Fixed

- **A bun lockfile is refused with the fix named.** `bun.lock` and
  `bun.lockb` are recognised as units — so a push that does not touch one
  skips it like any other — and a unit the push needs fails the
  preparation: `amont cannot install bun dependencies — set
  amont.snapshotPrepare to the install command, or amont.snapshotDeps off`.
  Before, the gate ran over no dependencies and failed every workspace at
  once, which reads like a broken branch (#308).

## v1.49.1

A correction to the `docs-skip` marker from v1.49.0; upgrade when you use it.

### Fixed

- **A `docs-skip` check is no longer stamped as having passed.** v1.49.0
  reported the skip as a pass, so the commit's gate stamp named a check that
  never ran. Nothing in this repository's CI read that stamp, but a
  same-named `pre-push` declaration would have deferred to it, and an
  attestation could have told CI the gate was covered. The skip now reports
  nothing verified, and the gate runs wherever a stamp would have excused it.

## v1.49.0

The scope column learns directories, and a check can step aside for a
documentation edit.

### Added

- **A directory in the scope column.** `claude-plugin/**/*.md` triggers a
  check on a change under that directory and on nothing else: a sibling such
  as `claude-plugin-old/` does not match. A repository whose build embeds one
  directory of markdown no longer has to run its test suite on every
  `README.md` edit. The form is exactly `dir/**/*.ext`, with whole directory
  segments and no glob characters; any other `/` or glob in a scope is
  refused as before, and `amont list` shows the token it understood.
- **`docs-skip`, a marker for the command column.** Written like `fix` and
  `files` (`pre-commit  adr  *+.adr.yaml  block  docs-skip aval check`), it
  makes a check stand down when the staged change only edits existing
  `.md`, `.mdx`, `.rst` or `.adoc` files outside `adr/`, and says so:
  `skipped — the commit only edits existing documentation`. An added,
  deleted or renamed file, any code, a `.txt` (a `requirements.txt` is a
  dependency manifest) and any decision record under `adr/` still run the
  check. It is pre-commit only; on a `pre-push` line it is a parse error.
  The cost is stated in `docs/custom-checks.md`: a documentation edit that
  adds a link to a file that does not exist passes commit time and is caught
  by CI.

### Upgrading

- A manifest that uses either feature needs amont 1.49.0 on every machine
  that commits to it. An older amont reads `docs-skip` as the program to run
  (`could not run docs-skip`, which warns and does not block, so the check
  silently stops running) and refuses a directory scope as unusable. Bump the
  pin or reinstall before adopting them.

## v1.48.0

A commit gate that survives a loaded machine (ADR-0009).

### Changed

- **A tool waiting on a lock is no longer killed as stuck.** cargo prints
  `Blocking waiting for file lock on build directory` while another cargo
  holds it, then says nothing and uses no CPU, which the silence budget
  read as a hang: a healthy clippy was killed at two minutes on a machine
  running several worktrees. That exact line, and uv's `Waiting to acquire
  … lock for …`, now pause the silence clock; the wait answers to the new
  `amont.lockWait` (ten minutes), the progress line says
  `· cargo lock 1m30s/10m00s`, and a check that passes after a wait says how
  long it waited and for what. Only stderr is read for these lines.
- **An unmeasured CPU no longer falls back to the two-minute rule.** One
  incomplete process-tree snapshot used to throw the measurement away, and
  the check was then judged on silence alone exactly when the machine was
  busiest. A partial snapshot is now skipped and spanned by the next
  complete one, the walk's deadline is 500 ms, and while the CPU cannot be
  measured the check answers to the extended budget, `amont.idleTimeout ×
  amont.idleLoadScale` (eight minutes), which stays bounded with
  `amont.timeout 0`.
- **The silence budget stretches with the host's load**, by the one-minute
  load average over the core count, up to `amont.idleLoadScale` (4). The
  region, the heartbeat and the kill message name the stretched budget and
  the load.
- **Pre-commit clippy judges the staged packages**, in each package root
  without `--workspace`. A staged manifest, lockfile, lint config or
  toolchain pin, or `--all-files`, still judges the whole workspace. Lints
  a change provokes in a dependent crate are left to CI's workspace clippy.

### Added

- **Host-wide slots for heavy checks.** Clippy, `go vet`, pyright and the
  test suites take one of `amont.hostSlots` slots (a quarter of the cores,
  at least one) before their first tool runs, so several worktrees and
  agents stop thrashing one machine; the wait shows as
  `· queued 42s (slots 2/2)` and does not count against the check. The
  slots live in `/tmp/amont-slots-<uid>`, refused unless it is a 0700
  directory you own. A slot that never frees runs the check anyway, with a
  note.
- **One retry after a wait-like kill.** A built-in check killed by the
  silence budget while its last line read like a wait runs once more
  under what is left of the same ceiling. Declared checks are never
  retried.
- **Host keys.** `amont.idleLoadScale` and `amont.hostSlots` describe the
  machine, so they are read from `--global` or `--system` config, or from
  `AMONT_IDLE_LOAD_SCALE` / `AMONT_HOST_SLOTS`; a repository value is
  ignored with a warning. `amont.lockWait` is settable from `amont.conf`.

## v1.47.3

### Fixed

- **The Rust, Go and Python audits run where each lockfile is.** They ran
  at the repository root only, so a project whose `Cargo.lock` lives in a
  subdirectory — a Tauri app's `apps/ui/src-tauri` — got cargo-audit's
  "entity not found" and a "could not complete" with no reason, over a tree
  with 19 known vulnerabilities (#305). Each directory holding the lockfile
  is now audited on its own; a finding from a subdirectory is labelled with
  it, and a repository with its lockfile at the root reads exactly as
  before. `cargo tree`, for a release's shipped-only check and the
  attribution, runs in the same directory. Python's requirements mode is
  per directory; its virtualenv mode is unchanged. `audit-js` already
  worked this way.
- **"Could not complete" says why.** A directory the tool could not answer
  for is named with the tool's own last error line, and still keeps the
  result from reading clean or being waived.
- **A killed amont takes its tree gates with it.** A tree gate runs in its
  own process group, so a signal sent to amont — `kill`, a tool's timeout,
  the `git push` that ran the hook — never reached it: fifteen `uv run
  pyright` groups from killed pushes were found alive days later (#302). On
  SIGHUP/INT/QUIT/TERM amont now TERMs every running gate group, KILLs what
  survives the usual grace, then restores and dies by the signal as before.
  SIGKILL of amont itself is not covered: no handler runs.

## v1.47.2

### Fixed

- **A new ref that brings no new commits runs no scope-gated check.**
  Seeding a fork (`git remote rename origin upstream`, add the fork as
  `origin`, push `main`) pushes a new ref whose every commit is already on
  `upstream/*`. The empty `rev-list --not --remotes` result fell through to
  the "no remote to compare against" fallback, which diffs the tip commit
  alone, so whatever upstream's last commit touched selected its checks — a
  full JS suite ran for 40 minutes over code the push did not bring (#301).
  "Nothing new" and "no remote" are now separate cases: the first gates
  nothing, the second keeps the tip-diff fallback.

## v1.47.1

### Fixed

- **A Go module with no package is no longer vetted or tested.** `go vet
  ./...` and `go test ./...` exit 1 with "matched no packages" in a module
  that holds no Go code, such as a `tools/` module that only pins a tool
  with a `tool` directive (`go get -tool`). The go-vet and go-test gates now
  run only in module roots with a package, skipping what `./...` skips
  (nested modules, `vendor/`, `testdata/`, `.`- and `_`-prefixed
  directories).
- **A push snapshot never rebakes the hooks.** A snapshot's dependency
  install runs `prepare` → `amont init`, which used to bake every hook shim
  to a binary inside the temporary snapshot. The snapshot now marks its own
  git admin dir and `init` writes nothing there; when it cannot tell, `init`
  fails without writing. Both the rehearsal runner and the pushed commit's
  pinned amont need this release.

## v1.47.0

### Changed

- **A release refuses only what it ships.** On a push carrying a `v*` tag,
  the dependency audits used to refuse any known vulnerability in the
  lockfile, including ones only a build script or a test runner pulls in,
  which nobody installing the release ever gets. They now ask what ships:
  JS findings are audited again with `pnpm audit --prod` /
  `npm audit --omit=dev`; a Rust crate must be reached by one of the
  workspace's own crates through normal or build edges
  (`cargo tree -i <crate>@<version> -e normal,build --target all --all-features`);
  a Python virtualenv is matched against `uv export --no-dev --all-extras`;
  Go's `govulncheck ./...` already reported only reachable non-test code. A
  dev-only finding is named on the push and does not block. Anything that
  cannot be attributed — a tree that errors, a project the audit could not
  check, a finding without an id — still refuses the tag.

### Added

- **Expiring audit waivers.** An advisory that ships but has no fix anywhere
  can be let through a release by a committed `.amont-audit-waivers` line —
  `<id> <expires YYYY-MM-DD> <reason>` — reviewed like code, named on every
  push it touches (a branch push says the tag will pass while it holds), and
  void once expired, when dated more than 90 days ahead, or without a
  reason. It never covers an unchecked project or a finding it cannot name.
  See `docs/checks.md`, "The dependency audits".

## v1.46.1

### Fixed

- **A cold tree gate now says so under `amont.quiet`.** On a commit whose
  tree gate was cold, the background warm-up ran, but the line
  `tree lint cold: <gates> — warming ($GIT_DIR/amont-warm.log)` was not
  printed whenever quiet applied. That includes the default `auto` whenever
  output is captured (an agent's tool result, a CI log). The same was true
  of "could not start the warm-up". Quiet swallows success lines only, and
  a cold gate is why the commit carries no `tree:` stamp, so both lines now
  print under every setting.

## v1.46.0

### Added

- **Tree gates: lint that CI can skip because it was proven on the exact
  tree** (ADR-0024 in the fleet's decisions). A `tree` line in `amont.conf`
  declares a whole-tree lint or format command, the one CI runs:

  ```text
  tree  eslint  eslint  *  attest  npm run lint -- {cache}
  ```

  It runs beside the pre-commit checks and **never decides the commit**.
  When it passes on exactly the committed tree, the commit and its tree are
  stamped `tree:eslint`. The push attests `tree-eslint`, and CI's step
  skips on it. See `docs/custom-checks.md` ("Whole-tree gates") and
  `docs/ci.md` ("Skipping lint: tree gates").
  - **Signed only when warm.** A gate starts at commit only when its cache
    already completed a full run in its current namespace. The namespace
    hashes the command, the tool version, every lockfile and config-like
    file, and `inputs=`. Otherwise `amont warm --worker` warms it in the
    background, and the next commit can prove it. A gate gets at most
    `amont.treeLintSlack` (default 2 s) after the commit's own checks, then
    it is cancelled, its whole process group with it. A gate whose last run
    would not fit this commit's expected check time plus the slack is not
    started at all. On a docs-only commit with no test run in scope, lint
    costs nothing and CI lints.
  - **Proof or nothing.** No stamp, and no gate starts, when:
    - tracked files have unstaged edits;
    - an untracked file is present;
    - an ignored file is present outside `snapshotPrepareOutputs` (tool
      caches are allowed by default);
    - an operation is in progress.

    A tool pin that disagrees with the version the gate runs, an npm or
    pnpm install that differs from its lock (yarn and bun cannot be
    verified), or a drifted uv environment withholds too. None of it ever
    blocks a commit.
  - **Rebases.** The rehearsal (`amont.rehearseOnCommit`) re-proves a
    rewritten tree in its snapshot. A push waits for that at most
    `amont.treeLintWait` (default 30 s). `snapshotPrepare` cannot forge the
    tree: tracked content must be unchanged, with nothing untracked and
    nothing ignored outside the allow-list.
- **`pre-commit-tree-parity` and `amont tree-parity`.** Every tree gate's
  CI step must run exactly the gate's normalized command. The reader fails
  closed on anything it cannot read with certainty: block scalars, anchors,
  `${{ }}`, and step or inherited `env:`/`defaults:`. The one exception is
  an inherited `shell: bash` for a simple command.
- **`amont warm`** fills cold tree-gate caches in the foreground.
- **Evidence:** `gate_evidence` records each tree gate's outcome per tree:
  `pass`, `fail`, `cold`, `busy`, `skew`, `withheld`, `cancelled` or
  `slow`. That
  gives the hit rate, and why it missed.

### Fixed

- **A background warm-up no longer remembers eslint as untyped from an
  unstaged config.** The cache namespace is keyed on the staged tree. When
  any config-like file differs from the index, the typed-eslint answer
  describes another namespace, so it now reads typed and records nothing
  (#290).
- **A push no longer waits `amont.rehearsalWait` for a rehearsal that only
  proves tree lint.** The general wait applies only when the push has test
  gates for the rehearsal to vouch for. Lint waits under its own
  `amont.treeLintWait`.
- **Tree-lint messages fit 80 columns:** one header naming the
  consequence, then one line per gate, with a tool's own summary cut to
  fit. The warm-up log path is shown relative to the repository.

## v1.45.0

### Changed

- **`amont attest covered` follows origin, as attest 1.4.0's verifier does.**
  The local `refs/notes/amont-attest` is origin's mirror: fetched through a
  throwaway ref and swapped in, **deleted** when origin no longer has it (so
  revoking an attestation on origin finally reaches persistent clones — the
  deletion is announced with the command that undoes it), and **not judged**
  when origin does not answer or its copy cannot be written. Before, a
  best-effort fetch was ignored and whatever the local ref held was judged.
- **Remote calls never prompt and are bounded**: no terminal prompt, no
  askpass (`GIT_ASKPASS` set empty, which also skips `core.askPass`), no
  interactive credential manager, ssh in batch mode unless you configured
  your own, curl's low-speed limit, and a 15 s deadline per call. Every
  "nothing covered" now says why on stderr.

### Added

- **Optional paths in the attest input spec.** A leading `?` marks a path
  that may be absent and whose appearance must re-run the gate (`?build.rs`,
  `?clippy.toml`), as attest 1.4.0 specifies. amont rejected the marker as a
  wildcard, so on a spec using it (attest's own) pre-push wrote no input
  fingerprints at all; it now writes the same fingerprints attest computes.

## v1.44.0

### Changed

- **A silent check that is busy on CPU is no longer killed as stuck.**
  `amont.idleTimeout` used to kill any check that printed nothing for two
  minutes; a test runner that prints only its summary (vitest without a
  terminal) was killed with every test passing. On Linux and macOS amont now
  also measures the CPU of the check's process tree — descendants included,
  and the work of children they already reaped — and kills only when the
  check is silent **and** under 0.1 of a core for the whole budget. A quiet,
  working suite runs on to `amont.timeout`. The progress line says so
  (`· quiet 2m10s · ~3.9 cores`, `busy ~3.9 cores` in piped runs), and kill
  messages claim only what was measured. `amont.idleCpuCredit false` restores
  the silence-only rule; Windows keeps it. A silent *spinning* hang now
  answers to the ceiling instead — the trade-off is recorded in ADR-0008.
- The live region assumes 80 columns when `COLUMNS` is unset (was 100).

### Added

- `AMONT_CPU_TRACE=<file>` logs what each CPU sample saw, for when a check
  was kept alive or killed and you want to know why.

## v1.43.0

### Changed

- **A snapshot prepares only the units the push touches.** The root unit,
  plus each unit that is the nearest enclosing lockfile directory of a file
  changed since the tip forked from its upstream; the rest are named and
  skipped. website-builder's seven `spikes/*` projects were each installed
  on every snapshot; now none are unless the push changes them. With no
  upstream, everything is prepared as before.

### Fixed

- **`snapshotDeps reuse` refuses a tree edited in place.** pnpm's own check
  does not look at installed file contents, so a hand-patched package was
  cloned into the snapshot and stamped. amont now rejects any file newer
  than pnpm's install record (`node_modules/.modules.yaml`), naming it, and
  installs instead. Found on a real checkout: two `@duro-app/ui` files
  edited eighteen hours after its install.

## v1.42.0

### Added

- **amont prepares a snapshot's JavaScript dependencies itself.** A
  rehearsal or `testPushedTree` checkout has no `node_modules`, and until
  now every repository needed its own `amont.snapshotPrepare` script to
  install one. Each directory with a tracked `package-lock.json` or
  `pnpm-lock.yaml` — read from the pushed commit, not your index — is now
  prepared with `npm ci` / `pnpm install --frozen-lockfile`
  (`amont.snapshotDeps install`, the default). `reuse` (pnpm only) clones
  your installed `node_modules` instead, root and workspace members, and
  keeps the clone only when it has pnpm's isolated layout and a frozen
  offline install accepts it against the commit's manifests and lockfile;
  any refusal removes the whole clone and installs. It cannot see a package
  edited in place without a version change, which is why it is opt-in. npm
  always installs: `npm ls` fails fresh installs of real graphs with
  peer-range conflicts, so it cannot vouch for a clone.
- **`amont.snapshotCarry`** copies untracked files (`.env`, `.npmrc`) into
  the snapshot before the install. Tracked content, `..`/`.git`/absolute
  paths and symlinks are refused — all of them, in one message — so a
  carry can never put your uncommitted copy where the commit's belongs.
- **A rehearsal registers before it prepares.** An install can take
  minutes; `--status` now says `preparing`, a push waits for it, and a
  newer commit cancels it, installer included. A preparation that fails is
  recorded with its reason and fails the rehearsal (exit 2), which the
  next push reports.

### Changed

- **A JS repository using `testPushedTree` or rehearsals without
  `snapshotPrepare` now installs in the snapshot** where it used to fail
  there and fall back. `git config amont.snapshotDeps off` restores the old
  behaviour. A repository that sets `snapshotPrepare` is unchanged: that
  command owns the dependencies, and amont's install stands down.

## v1.41.0

### Added

- **A rebase re-earns its stamps in the background.** A stamp vouches for
  one commit, so after `git rebase` nothing covers the branch, and the next
  push ran the whole suite with git's connection to the remote held open —
  application-landscape's four-minute suite outlived the forge's idle
  timeout and the push failed after passing. A new `post-rewrite` hook
  (installed by `amont init`, so re-run it) starts one rehearsal of the
  rebased tip, under the same opt-in as `post-commit`
  (`amont.rehearseOnCommit`). `post-commit` already stood down mid-rebase,
  and still does; an amend needs nothing new.
- **`amont.unstampedPush refuse`.** A push carrying commits with no record
  of a check declared at both stages is turned away at once, with the way
  out (`amont rehearse --wait`, then push again), instead of running the
  suite while the remote waits. The default, `run`, is unchanged.
- **`amont.snapshotPrepare` learns where the snapshot came from**, in
  `$AMONT_SOURCE_WORKTREE`, so a preparation can clone the working tree's
  installed dependencies copy-on-write instead of installing from scratch.

## v1.40.2

### Fixed

- **`pre-push-audit-js` audits pnpm projects.** It only ever ran `npm
  audit`, and only opted in on a `package-lock.json` — so a pnpm workspace
  was never audited and nothing said so: `amont list` did not even show the
  check. Measured 2026-09-28, website-builder's workspace carried 28
  vulnerable versions (107 advisory findings, 2 critical) through every
  push. The check now opts in on `pnpm-lock.yaml` too and runs `pnpm audit`
  in each directory that tracks one; the summary (`107 vulnerabilities
  found`, with its `Severity:` line) decides, labelled with its directory,
  exactly as npm's does. A standalone pnpm project nested inside a workspace
  (a spike, an example) is audited on its OWN lockfile (`--ignore-workspace`)
  — without that, pnpm reported the workspace root's findings under its
  name — while a directory that tracks `pnpm-workspace.yaml` is audited as
  the workspace, members and all.

## v1.40.1

### Fixed

- **`pre-push-audit-js` audits every npm project, not just the root.** It ran
  one `npm audit` at the repository root; a repository whose packages live in
  subdirectories (cluster-vision's `web/` and `mcp/`) has no lockfile there,
  npm answered ENOLOCK, and the check reported "could not complete" — which
  never blocks. So those trees were never audited: measured 2026-09-27,
  cluster-vision's `web/` carried 17 known vulnerabilities (9 high, including
  a react-router stored XSS) through every `v*` tag. The audit now runs in
  each directory that tracks a `package-lock.json`; any finding, labelled
  with its directory (`web: 17 vulnerabilities …`), counts, and a project
  npm cannot answer for is named and keeps the result from reading clean.


### Added

- **`pre-commit-manifest-trust`: a commit that changes `amont.conf` is gated
  by it.** Trust is keyed on the file's content, so editing `amont.conf` made
  every check it declares "could not run" until somebody ran `amont trust` —
  and a "could not run" never blocks. For a pulled manifest that is the
  point. For the commit that CHANGES it, it was a hole: the new checks stood
  down for exactly the commit introducing them, and everything else in that
  commit went through ungated. Measured 2026-09-24: an `.adr.yaml` its own
  `aval check` would have refused was committed in duro-design-system while
  that check sat untrusted in the same commit's `amont.conf`. That commit is
  now blocked, naming the fix: review with `amont trust`, commit again. The
  check trusts nothing itself, so the threat model is unchanged; it is quiet
  during a merge, rebase, cherry-pick or revert, where a manifest arriving
  from another branch stays a gap; and it downgrades like any check
  (`git config amont.severity.pre-commit-manifest-trust warn`).

## v1.39.0

### Changed

- **The Rust checks run the toolchain the repository pins, and say so when
  they cannot.** `fmt`, `clippy` and `cargo-test` resolved `cargo` with a bare
  `which` — the first one on PATH. On a machine with a second cargo ahead of
  the rustup shim (Homebrew's `rust` formula in `/usr/local/bin`, measured
  2026-09-21) that ignored every `rust-toolchain.toml`: clippy 1.98 judged a
  repository pinned to 1.94.1 and blocked a commit on a lint CI never runs,
  and a green run on the wrong toolchain meant nothing. With a pin in
  place, cargo is now resolved through `rustup which cargo` from the
  manifest directory (rustup applies the pin); and whatever cargo answers is
  held against a version pin — `1.94` or `1.94.1`; channel names are left to
  rustup — and a mismatch FAILS the check with the two fixes named, instead
  of running. `rust-toolchain.toml` and `rust-toolchain` now count as Rust
  paths: a pin bump changes which clippy judges the same source. The
  invocation is `rustup run <pin> cargo …`, not the toolchain's cargo by path:
  run directly, cargo spawns each `rustc` through the PATH proxy with cwd
  inside the crate being compiled, and a dependency shipping its own
  `rust-toolchain` (`convert_case` 0.10 pins 1.83.0) was built by that
  toolchain inside a 1.94.1 build — `E0514`, found on this release's own
  push gate. A pin rustup cannot serve fails with the install command.

## v1.38.0

### Added

- **`amont-fleet fix --aval-hook` / `install --aval-hook` keeps aval's session
  hook current across every repository that keeps an `.adr.yaml`.** `aval hook
  install` writes `.claude/hooks/aval-heads.sh` and a `SessionStart` entry in
  `.claude/settings.json` so an agent session opens with the decision heads in
  front of it — and the script's bytes are its version, so every aval release
  left every corpus behind until somebody re-ran the command in each one (nine
  repositories, by hand, on 2026-09-21). The fleet now asks `aval hook install
  --check` per corpus, reads only its exit code, plans `aval hook install` for
  the stale ones and re-asks at the moment of writing; it never renders the
  script itself. Opt-in per invocation, like `--agents-md`, because it writes
  tracked content. A corpus with no `aval` on `PATH` is reported as *not
  judged* rather than as current, and a `.gitignore` that would drop the
  hook's files is named — with the negations to add — rather than edited. The
  scan's JSON and the TUI detail pane carry the new `aval_hook` state; a
  repository without `.adr.yaml` shows nothing and spawns nothing.

## v1.37.0

### Added

- **The push gate now records how long each check took and how it ended, and
  `amont-fleet gates` reads it back.** A gate that has quietly stopped
  checking anything passes faster than one that works, and nothing inside the
  hook can see that: the exit code is 0 and only the clock changed. Every
  push now appends a `run <when> <gate> <outcome> <milliseconds>` line to the
  note it already writes in `refs/notes/amont-gate`, keyed by the tree the
  gate ran on — failures included, which the stamp deliberately never records.
  The new `amont-fleet gates` reports, per repository and gate: runs in the
  window, pass and fail counts, median and last duration, last-run age, and
  three flags — `no-op suspect` (the last run collapsed below 10% of a median
  of 30 s or more, or it passed in under a second from a gate that never once
  did), `flaky` (two runs against the same tree disagreed), and `stale` (ten
  later trees were judged by other gates and not by this one, or thirty days
  went by while others ran). Under five verdicts it says `insufficient
  history (2 verdicts)` and flags nothing. Every threshold is a command-line
  flag and is printed at the top of every report; `--json` carries them too.
  Nothing is pushed anywhere and nothing is skipped on the strength of it:
  the stamp — line one of the note, untouched — is still the only thing that
  can let a check be skipped, and an older amont reads the note exactly as it
  did before. Upgrading writes the first lines on your next push; the report
  is honest about having no history until then.
- **`amont.order evidence` attempts the push gates in the order your own
  record justifies.** Pre-push stops at the first blocking failure, so the
  order decides how long a push that is going to fail takes to say so — and
  the built-in order is a guess made once for every repository. With this key
  set (by `git config`, or `set order evidence` in a committed `amont.conf`),
  the gates that actually failed in the last ninety days are attempted first,
  ordered by failures per unit of time, so a five-second audit that catches
  one push in six goes before a twenty-minute suite that catches one in
  three. It is an order and nothing else: every check still runs, nothing is
  assumed to pass, and the push-shaped checks — branch-protect,
  branch-pattern, secrets, pull-rebase — never move, because finding a
  protected branch after a test suite is the waste this removes. With no
  history the declared order is kept exactly, and the default is unchanged.
  See the new [gate evidence](https://github.com/fredericrous/amont/blob/main/docs/gate-evidence.md)
  page.

## v1.36.2

### Fixed

- **`audit-js` now reads what npm actually prints, so a v\* tag no longer
  ships over known vulnerabilities.** npm 6 closed its report with `found N
  vulnerabilities`; npm 7 and later — every npm shipped since 2020 — dropped
  the verb: `17 vulnerabilities (8 moderate, 9 high)`, `1 vulnerability (1
  high)`. The parser knew only the old sentence, so on a modern npm a tree
  with real findings read as *audit-js could not complete — the dependency
  tree was NOT checked*, which warns and lets the push through: the JS audit
  was fail-open precisely when it had something to say, on branches and on
  release tags alike, while a clean tree (still `found 0 vulnerabilities`)
  read correctly and hid the gap. A digit-led summary is now the finding it
  is; a `v*` tag pushed over one is refused, as the check always promised.
  Found on a push that printed the warning with `node_modules` present and
  `npm audit` itself reporting 17.

## v1.36.1

### Fixed

- **An inert check no longer runs and then complains.** `amont list` said
  `audit-go — inert here — needs go.sum`; `git push` in that same
  repository ran it anyway, found no `govulncheck`, and warned on every
  push that *audit-go could not run — the dependency tree was NOT
  checked*. Three such lines per push of a Rust repository, each reading
  like a gap. The push gate now asks the registry's own opt-in question
  before running a check — does the index carry the marker that turns it
  on? — and a check whose answer is no is inert: not passed (nothing is
  stamped or attested for it), not a gap (nothing is announced). The
  rehearsal asks the same question, so what it stamps is what the push
  would run. The audits answer it for themselves too, so `amont run
  pre-push-audit-go` in a repository without Go says nothing rather than
  "could not run". Two consequences worth knowing: `audit-python`'s
  registry scope now names `pyproject.toml` alongside `requirements.txt`,
  which is what its runner has audited since v1.15 and what `amont list`
  had been calling inert; and `pytest`'s documented contract — a
  `pytest.ini` or a `conftest.py` anywhere in the index, a bare
  `pyproject.toml` is not a promise to test — is now enforced at push
  time instead of merely documented.

## v1.36.0

### Added

- **A commit-time gate is not repeated on the same tree.** pre-commit has
  always recorded the gates that ran clean, bound to the tree the commit is
  about to seal, for post-commit to stamp. When the commit never reached
  post-commit — `commit-msg` refused a subject three characters too long, an
  editor closed on an empty message — the next attempt on the identical tree
  replayed the whole suite (measured: ten minutes, for nothing). pre-commit
  now reads that record, and the tree stamp post-commit wrote, before running
  a blocking declared gate, and skips it out loud in the push gate's words:
  `✓ run-tests-js passed on this exact tree earlier — not repeating it here`.
  A changed byte, a changed declaration or a gate that failed still run it.
  `git config amont.commitStamps false` turns the reuse off.


### Fixed

- **Restoring unstaged work no longer writes through a symlink.** When the
  index held a symlink and the working tree held a regular file in its
  place, pre-commit's checkout put the link back for the checks and the
  restore then wrote the held bytes to that path — through the link, so
  they landed in its target, a file anywhere on the machine, and the link
  stayed. The restore now removes the link and puts the regular file back
  where it was; the target is never opened.
- **A commit-time pair with an opt-in marker can no longer hide an
  unchecked commit.** A declaration scoped `*.txt+marker` was judged per
  pushed commit against that commit's changed files, so any commit that
  left `marker` alone — every ordinary commit — read as one the pair would
  never fire on, was not counted, and the push-side twin was skipped as
  "gated at commit" with no stamp behind it. Opt-in is now judged once
  against the repository, as the commit-time run judges it, and each commit
  only against whether it touched the scope.
- **A declared pre-push gate tests what is pushed, and a stamp names only
  the gates that did.** With `amont.testPushedTree true` the built-in
  suites ran in a throwaway checkout of the tip, but a declared `amont.conf`
  gate still ran in the working tree — where an uncommitted fix made a
  broken commit pass — and the stamp, written from the config rather than
  from what happened, vouched for the tip on its behalf, so the next push of
  that commit skipped it. Declared pre-push gates now run per pushed ref,
  in that ref's snapshot when the flag asks for one, and a tip is stamped
  per gate from the record of which gates actually ran in its checkout;
  a gate that ran anywhere else vouches for the tip only when the working
  tree was the tip. The "testing the WORKING TREE" notice is printed once
  per push rather than once per gate.

## v1.35.0

### Added

- **Attestations that survive unrelated changes.** With a committed
  `.github/attest-inputs` (attest 1.3.0) naming the paths each gate reads,
  the pre-push hook now signs an `input <gate> <fingerprint>` line per
  declared gate and files the block under that fingerprint in a second notes
  ref, `refs/notes/amont-attest-inputs`. A verifier on any tree whose
  declared inputs are byte-identical — a docs commit on main, another
  package in a monorepo — then skips the gate. The fingerprint is the one
  attest's `SPEC.md` defines, computed with git alone; an absent or invalid
  spec leaves the note exactly as before. Each ref is published on its own,
  so a push whose inputs ref failed repairs it next time.

## v1.34.1

### Fixed

- **A pushed attestation no longer erases, or is no longer lost to, anyone
  else's.** The pre-push hook wrote its note with `git notes add -f` and
  pushed the local notes ref blind. Since attest 1.2.0 CI signs the same
  tree on its own platform and appends its block to the same note, so the
  next laptop push either overwrote CI's block or — when the remote ref had
  moved since the laptop last saw it — was rejected as non-fast-forward and
  silently attested nothing. The hook now fetches the remote's notes ref
  into a temporary ref, appends its block beside whatever is there (unless
  that exact block already is), pushes that, and retries a push that lost a
  race with another producer. The local notes ref is never consulted for
  what the remote holds and never left half-updated. `amont attest covered`
  still reads the first block of a note; the CI templates verify with
  `fredericrous/attest`, which reads them all.

## v1.34.0

### Fixed

- **The release that v1.32.0 and v1.33.0 were meant to be.** Both were
  tagged, both built, and neither was ever published: v1.31.0 stayed the
  latest release for the life of both tags. The audit gate could not pass a
  clean tree — it looked for advisory ids in `cargo audit`'s output and, on
  a tree with no advisories, `grep` found none, exited 1, and `pipefail`
  plus `-e` aborted the step before the branch written for exactly that
  case could report success. A clean audit was the one input that failed
  it, so the gate blocked hardest when there was least reason to.

  A tag-triggered run executes the workflow as of its own commit, so
  neither existing tag can be re-run into a release and neither is worth
  force-pushing. This version carries both of them: **everything described
  under v1.32.0 and v1.33.0 below ships here**, and an upgrader coming from
  v1.31.0 should read those two sections as part of this one.

## v1.33.0

### Added

- **A repository can declare how to prepare a snapshot.** `set
  snapshotPrepare <command>` in `amont.conf`, alongside the
  `set testPushedTree true` that asks for the snapshot in the first place.

  Those two belonged together and only one of them was settable. A
  repository could commit "run the gate on a checkout of the commit" and
  then had no way to say how to make that checkout runnable — which for a
  pnpm or npm workspace is the entire question, because a worktree git
  just created is a checkout, not a workspace, and a suite started there
  fails on `Cannot find module` having tested nothing. Every clone had to
  discover `git config amont.snapshotPrepare` by hand, and a clone that
  did not got a rehearsal that failed instantly.

  ```
  set testPushedTree true
  set snapshotPrepare pnpm install --offline --frozen-lockfile
  ```

  Consent is unchanged in shape. Policy binds only on a TRUSTED manifest,
  so an untrusted file supplies no command and it reaches no config read;
  the trust prompt prints the command beside the checks; editing the line
  revokes that consent. A local `git config` still outranks the committed
  value. `fix` remains unsettable for its own reason — a committed file
  must not change what already-trusted commands may DO to a working tree —
  and this command runs in a throwaway snapshot, never in that tree.

### Changed

- **A `set` value runs to the end of the line.** Every key settable before
  took a single word — `true`, `72`, a version — so splitting on
  whitespace and splitting once were indistinguishable, and a shell
  command is not expressible the first way. Single-word values parse
  exactly as before.

## v1.32.0

### Fixed

- **The fleet dashboard's dependency advisories are cleared.** `ratatui`
  0.29 → 0.30 and `crossterm` 0.28 → 0.29, which drops `paste`
  (RUSTSEC-2024-0436, unmaintained with no patched version — only removal
  helps) and carries `lru` 0.12.5 → 0.18.4, past both RUSTSEC-2026-0002 and
  RUSTSEC-2026-0253. `cargo audit` now exits 0.

  No narrower fix existed: `lru`'s repairs land in 0.16.3 and 0.18.2 while
  ratatui 0.29 pins `^0.12`, so nothing short of the bump reaches them. No
  source change was needed either — the dashboard compiles unmodified.

  None of this was ever on the commit path. `cargo tree -p amont` carries
  no `ratatui`, `lru`, `paste` or `amont-fleet`; the advisories lived
  entirely in the opt-in dashboard, which is the asymmetry its `Cargo.toml`
  already documents. The build graph grows 59 → 77 crates. The lock file
  grows further, to 186, but those extra entries are ratatui's `termwiz`
  backend — recorded, never compiled, and `cargo audit` reads the lock file
  rather than the build graph.

- **CI's advisory job no longer fails when the tree is clean.** It went red in
  exactly one case — no advisories — because GitHub's default shell is
  `bash -e`, which survives a `set -uo pipefail` that does not mention it, and
  the `grep` that collects RUSTSEC ids exits 1 when it matches nothing. `-e`
  then killed the step before any of the exit-code handling it exists for
  could run. Found by this very change: fixing the advisories turned the job
  red, while the branch that still had all three stayed green.
### Changed

- **`audit-rust` names the crate an advisory is against, and which of your
  crates reach it.** The warning was a list of ids — `RUSTSEC-2026-0002,
  RUSTSEC-2026-0253` — which says nothing about whether it matters. It now
  reads `RUSTSEC-2026-0002 (lru → amont-fleet)`. A finding in an opt-in tool
  is a different Monday from one on the commit path, and telling them apart
  meant running `cargo tree --invert` by hand every time.

  `(<crate>, not in the build graph)` is a real verdict, not a fallback.
  `cargo audit` reads `Cargo.lock`, which records the resolved dependency set
  with no edge kinds — no dev, no optional, no per-feature — so it flags
  crates nothing compiles. An optional dependency of an unused feature gets
  an advisory, and this says so rather than implying you ship it.

  A clean audit spawns nothing extra, which is every run that matters. The
  `cargo tree` calls happen once per affected crate, only once there is
  something to say, and a call that fails still leaves the advisory reported.

### Added

- **Vault tokens are a recognised shape.** `pre-commit-secrets` and
  `pre-push-secrets` now block a staged or pushed `hvs.` service token, and
  the `hvb.` batch and `hvr.` recovery forms with it. A Vault root token is
  the credential whose leak is least recoverable — it is the key to every
  other secret the cluster holds — and until now it passed both hooks
  untouched.

  The floor is 40 token characters after the prefix. Real tokens run about
  ninety, but a repository that *talks* about Vault is full of shorter
  lookalikes: prefix constants, `strings.HasPrefix(t, "hvs.")`, paste-here
  placeholders and test fixtures. Measured against a live homelab, the
  longest such run was 29, and all seventeen occurrences there stay silent.

  The legacy bare `s.` / `b.` / `r.` forms are deliberately not gated. `s.`
  is a method call on any receiver named `s`, which is most Go files ever
  written — gating it would make the check unusable in exactly the
  repositories that manage Vault.

## v1.31.0

### Added

- **`amont.quiet` — say it once, or once per check.** A passing hook prints a
  line per check, and on a clean run that is the entire output. At a terminal
  those lines are the reassurance that the gate ran; captured into an agent's
  tool result or a CI log they are re-read on every later turn and say no more
  the tenth time than the first. `never` (the default) keeps today's output,
  `always` swallows the success lines everywhere, and `auto` swallows them
  only when stderr is not a terminal — verbose for a person, quiet for a
  capture. Failures, warnings, checks that could not run, repaired files and
  the blocked summary print under every setting. In place of the many lines,
  one count: a run that says nothing at all is indistinguishable from a gate
  that never ran, so quiet gets quieter and never silent.

## v1.30.0

Two checks that were quietly not checking. `kubeconform` refused to build any
kustomization that reaches above its own directory — which kustomize-controller
renders happily — so a directory Flux applies every ten minutes could not be
committed to at all, while the repository's CI had learned to skip it. And
`amont.trusted` held one value in config that every worktree shares, so
checkouts on different branches took turns switching each other's declared
checks off.

### Fixed

- **`kubeconform` now renders with `--load-restrictor LoadRestrictionsNone`.**
  kustomize's CLI refuses a `../` reference that leaves the kustomization root;
  kustomize-controller does not, because it loads relative to the SOURCE root.
  So a directory Flux applies every ten minutes failed the check with
  `security; file ... is not in or below ...`, and since a build failure fails
  the check, **no commit touching such a directory could be made at all**. Found
  in a repository where one app is built almost entirely from `../<sibling>/*.yaml`:
  its CI had grown a whitelist for that exact error string, so the directory was
  validated by nothing while every local commit to it was blocked. The relaxation
  is what the controller already does with the same files.
- **`amont.trusted` now holds every accepted manifest, not just the last one.**
  `--local` git config is shared by all of a repository's worktrees, so a single
  value made them evict each other: accepting one checkout's `amont.conf`
  reported every other checkout on a different branch as `TRUSTED ONCE, AND
  CHANGED SINCE` — with its declared checks silently not running — until somebody
  re-accepted there, which broke the first one. With a worktree per task the
  record never settled. Consent has always been keyed on CONTENT rather than on
  place, so a set is the shape that was always meant: two worktrees with the same
  manifest need one acceptance between them, `--revoke` still clears all of them,
  and the list is capped at sixteen. **Reverting to a manifest you accepted
  earlier no longer prompts again** — those bytes were reviewed, but it is a
  weaker guarantee than before and the cap bounds it.

## v1.29.0

Gates that quietly stopped gating. A stamp is a promise that the gate ran on
exactly this content, and one path could write one without that being true;
a rebase that had finished paused every push gate for the life of the
checkout; and a push waiting on a background rehearsal could hold its
connection to the remote open for an hour.

### Fixed

- **A pushed-tree snapshot that could not be made no longer stamps its
  tip.** `amont.testPushedTree` runs the suite against a throwaway checkout
  of the pushed commit, and falls back to the working tree — saying so —
  when `git worktree add` fails or `amont.snapshotPrepare` exits non-zero.
  The stamping step read the *config key* and concluded the suite had run on
  the tip, so a gate that passed on a dirty working tree vouched for content
  it had never seen: the next push of that exact tip — a retry after a
  dropped connection, or a tag on the merged commit — skipped it. What
  actually happened is now recorded per tip and consulted. `gate_stamp`'s
  contract is that no path there can let an unchecked commit through; this
  was one.
- **A gate can no longer disqualify its own stamp.** The working-tree
  cleanliness test ran *after* the gates, so a check that modified a tracked
  file — a formatter, a suite that updates a snapshot fixture — made the
  tree dirty and lost the stamp for work it had just done. The state is
  captured before any check runs now: what a stamp needs to know is what the
  suite could READ.
- **A finished rebase is no longer read as a rebase in progress.**
  `REBASE_HEAD` counted as a marker, and git does not remove it when
  `rebase --continue` completes — it is a convenience ref naming the commit
  the rebase last stopped on. Every other marker (`MERGE_HEAD`,
  `CHERRY_PICK_HEAD`, `REVERT_HEAD`) is cleaned up by the operation that
  wrote it. The cost was silent and permanent: in any worktree that had ever
  hit a rebase conflict, `pull-rebase` and all four push test gates paused on
  every push from then on, announced only by a line that reads as a passing
  condition ("5 check(s) paused during a rebase"). The two rebase
  DIRECTORIES are the honest answer and are what git's own prompt scripts
  read. Found in this repository, by the branch that fixes it.
- **`amont rehearse --wait` no longer recurses into itself.** A worker
  answering "another rehearsal already has this tree" re-entered the command
  from inside itself, one stack frame per lost race with no ceiling. It is a
  loop now, and gives up after the second pass rather than spinning on a
  churning state file.

### Added

- **`amont.rehearsalWait`** (default 300s, `0` for no limit): how long a
  push may wait for a rehearsal of its own tree that is still running.
  That wait happens *after* git has opened its connection to the remote, so
  it is the same idle connection the whole feature exists to keep short —
  and it was bounded only by the worker's own `amont.timeout`, an hour by
  default and unbounded at `0`. Five minutes is under every idle timeout we
  have measured; Forgejo's git timeout is six. When it expires the gate runs
  in the push, and the rehearsal is left alone to finish and stamp the tree
  for next time. `amont rehearse --wait` still has no budget: nothing is
  connected there.

### Changed

- **The untracked-file gap in working-tree stamps is now documented rather
  than closed.** An untracked file was there while the suite ran and is not
  in the tree the stamp vouches for, which is a real gap — but counting it
  is worse: gates leave artefacts nothing cleans up, so a repository with
  declared gates would stop earning stamps permanently after its first
  commit, putting the suite back inside the push. `amont.testPushedTree true`
  closes the gap properly, by running the suite in a checkout of the commit.
  `an_untracked_file_does_not_block_a_stamp` pins the trade so it cannot be
  flipped by accident.
- `main` settles `AMONT_REHEARSAL` before anything else runs. Reading it
  removes it from the environment — deliberately, so a spawned suite cannot
  inherit it — and `remove_var` is not thread-safe, while the first reader
  could be a check running on one of `dispatch`'s threads. It was correct
  only by an ordering nothing stated and nothing tested.

## v1.28.0

The push gate runs itself, in the background, on a snapshot of the commit
you just made — so `git push` finds the stamp already there.

### Added

- **`amont rehearse`, and `amont.rehearseOnCommit`.** v1.27's `amont run
  pre-push` moved the suite off the wire but left it a four-minute
  foreground wait somebody had to remember to start. Now `post-commit` (with
  `git config amont.rehearseOnCommit true`) spawns a detached worker that
  checks `HEAD` out into a throwaway worktree, runs the test gates there —
  the push-shaped checks wait for the push — and stamps the tree. The
  snapshot is what makes it safe while you keep editing: the suite reads a
  tree nobody is touching, and the stamp is for exactly that tree. Latest
  wins: a newer commit cancels a rehearsal of the older tree, process group
  and snapshot included, so committing often queues nothing. A push that
  arrives mid-rehearsal waits for the verdict rather than starting the suite
  over; a rehearsal that failed or died is said, with the log's path, and
  the gate runs again in your terminal — a failed rehearsal is never
  honoured. `amont rehearse` by hand starts one; `--wait` follows it or runs
  it in the foreground if none is running (the shape an agent wants before
  `git push`); `--status` and `--stop` do what they say. Off by default:
  every commit then costs a suite's worth of CPU in the background. The
  detached worker is Unix-only for now — on Windows a child holds its
  parent's pipes, so the hook says so and `--wait` runs in the foreground.
- **`amont.snapshotPrepare`.** A worktree git just created is a checkout,
  not a workspace — a pnpm monorepo has no `node_modules` there. This
  command runs inside every snapshot before any suite does, for the
  background rehearsal and for `amont.testPushedTree` alike; a preparation
  that fails tests nothing and stamps nothing.

### Changed

- The generated AGENTS.md guidance now tells an agent to run `amont rehearse
  --wait` before `git push` (it follows a running rehearsal, or runs one),
  where it used to say `amont run pre-push`. `amont agents-md` refreshes the
  block.

## v1.27.0

The test suite can run before git opens a connection, and a push that died
on the wire after its gate passed no longer pays for the gate twice.

### Added

- **Push stamps.** A push-time gate that passes now stamps the pushed tips in
  `refs/notes/amont-gate` — the same tree-keyed record the commit-time gates
  earn — and the next push of the same content skips it, saying
  `✓ pre-push-run-tests-js passed on this exact tree earlier — not repeating
  it here`. Two things fall out of one record. A retry after a dropped
  connection is instant: git opens its connection to the remote *before*
  calling pre-push and holds it idle while the suite runs, and a remote that
  drops idle sessions killed the push after a four-minute gate had passed —
  measured on a Forgejo behind a cloud front door, twice in an afternoon.
  And the suite can run before git connects at all: `amont run pre-push`
  drives the same dispatcher with no push in flight and stamps `HEAD`, so
  the `git push` that follows holds the connection for the seconds the
  transport takes. Only scoped gates (test suites) are stamped or skipped;
  `branch-protect`, `secrets` and the other unscoped checks always run. A
  stamp is written only for content the suite actually tested: the tip
  under `amont.testPushedTree`, otherwise `HEAD` with no tracked file
  modified. `git config amont.pushStamps false` turns it off. Push-time
  tokens are full ids and commit-time ones are script names, and a note
  that already carries the one is merged with, not overwritten by, the
  other.
- **`amont run pre-push` on a branch that has never been pushed.** The
  rehearsal used to refuse without an upstream — which is exactly the
  branch about to be pushed for the first time. It now measures against
  `origin/HEAD`, `origin/main` or `origin/master`, in that order, and says
  which it could not find only when none exist.

### Changed

- The generated agent guidance (`amont agents-md`) now tells an agent to run
  `amont run pre-push` before `git push`, and why.

## v1.26.0

The fleet dashboard can now repair a repository without leaving the screen,
and its table scrolls the same way in both directions.

### Added

- **`f` in the fleet dashboard syncs the selected repository's hooks.** A row
  reading `drifted` or `missing` used to send you out to
  `amont-fleet fix --apply`. Now `f`, from the fleet table or a repository's
  detail view, builds the same `FixPlan` the CLI preview prints and puts it on
  screen — what would be removed, what would be written, which shims are
  already current, and anything worth noting. `y` (or Enter) applies exactly
  that plan; `Esc` discards it. The apply step re-verifies every refusal at the
  moment of writing, so a tree that changed underneath the preview is refused
  rather than acted on. Only the safe defaults apply: repair, no `AGENTS.md`
  write, nothing deleted that this tool did not create — `--agents-md` and
  `--remove-unrecognized` stay command-line only. A repository that is not
  ours is refused in place with a one-line reason, no modal. The row is re-read
  from disk afterwards, so the table shows what is now true rather than what
  was intended.

### Fixed

- **Scrolling up in the fleet table now mirrors scrolling down.** Going down,
  the cursor reached the bottom line and each press revealed one more row.
  Going up, the cursor stayed pinned to the bottom line while the rows slid
  under it, instead of climbing to the top of the window first. The table's
  scroll offset was rebuilt from zero on every frame; it is now carried
  between frames, so the cursor roams the visible window and the list scrolls
  only when it passes either edge.

- **A footer notice no longer hides the key sheet for the rest of the
  session.** The first `s` toggle used to replace the footer's key list with
  its notice permanently. The next keystroke now dismisses the notice.

## v1.25.1

One fix, and it is the kind worth reading: a feature shipped in 1.25.0 has not
been running at all.

### Fixed

- **A declared check's `+` opt-in asked the wrong question, so gated checks
  never ran.** The scope column's two halves are about two different things —
  the trigger asks what the CHANGE touches, the `+` opt-in asks what the
  REPOSITORY carries — and the gate answered both from the staged file list.
  Asking "does this repository have a `pom.xml`" of a commit can only answer no
  unless that commit happened to stage `pom.xml`. So `*.java+pom.xml` fired
  when you edited the build file and never when you edited only `.java`, which
  is the ordinary case and the entire point of the gate. Builtins were never
  affected: their scope is metadata for `amont list` and attestation, and each
  checks its own preconditions itself.

- **Upgrading will start running checks that have been quiet since 1.25.0.**
  That is the point, but it may be the first time you see what they have to
  say — every pack that followed the documented rule to gate its rows was a
  pack that never ran, silently, looking like it worked.
  `amont run --all-files` shows what they will say before a commit does, and
  `amont.severity.<check> warn` is the escape hatch if one repository turns out
  to be a mess.

- **A row with nothing on the left ran everywhere.** An `is_unscoped()` guard
  skipped the opt-in entirely for those, so the documented `+Gemfile` form
  ("any change, in a repository that carries a Gemfile") applied in every
  repository rather than only a bundler one.

### Changed

- The pack documentation's worked example is now
  [`fredericrous/amont-pack-java`](https://github.com/fredericrous/amont-pack-java),
  a real repository you can `amont add`, and there is a new section on
  publishing a pack of your own. The old example had drifted into a pack headed
  `rust-strict` whose rows were Terraform and actionlint — residue of
  `hadolint` becoming a builtin, which had made the original example an illegal
  manifest line.

## v1.25.0

Three checks chosen by measuring a real fleet rather than a market, a way to
ship a check to somebody else, and a gate that was quietly running the wrong
interpreter.

### Added

- **Three built-in checks: `shellcheck`, `helm lint`, `hadolint`.** Picked by
  counting what 61 repositories actually contain: 19 with a `Dockerfile`, 13
  with Helm charts, 11 with shell — and zero Ruby, PHP, JVM, .NET or Terraform,
  which is where the usual "amont needs more checks" list points. `helm lint`
  runs **once per chart directory** the commit touched, resolved by walking up
  to the nearest `Chart.yaml`, not once per file. `hadolint` matches the
  basename `Dockerfile` exactly; `Dockerfile.dev` does not, because scope name
  tokens are exact basenames and a prefix match here would put two answers to
  "what is a filename" in one tool.

- **`amont add <source>` — a check that can be shipped.** A *pack* is any git
  repository carrying an `amont.pack` of `amont.conf` rows; `add` vendors them
  into your manifest between markers, with the pack's **commit id** recorded
  beside them. What ships is TEXT, not execution: pre-commit's model clones a
  repository and runs it, which is exactly what [the trust
  model](https://fredericrous.github.io/amont/trust.html) refuses. The append
  changes the manifest's content, so every declared check — the pack's and your
  own — is inert until you `amont trust`. Editing a vendored row by hand
  revokes consent like editing any other line; a pack's rows are not
  privileged. `@v2` is resolved to a commit **before** anything is fetched, and
  whatever arrives is refused unless it hashes to that commit.

- **A scope can name what the REPOSITORY must carry.** `*.rb+.rubocop.yml`
  means "a staged `.rb`, **and** this repository has a `.rubocop.yml`" — the
  courtesy every built-in has had (`clippy` stays inert without a
  `Cargo.toml`) and no declaration could express. The separator is the one
  `amont list` already prints between the halves. Without it a packaged
  `rubocop` fires on every `.rb` in a repository that never wanted it.

- **`amont list` leads with the checks that run here.** Even in a repository
  amont serves well about half the checks are inert; in one built on a stack it
  does not cover yet, two thirds — and every one of those rows names somebody
  else's language. They now collapse to a count and the ecosystems they belong
  to; `--all` brings them back. Skipped (`⊘`) and unusable (`✗`) rows are never
  collapsed, because a count is the wrong shape for something you must act on.

- **A ledger of problems that did not block.** When a check fails but the
  severity says `warn`, that is now recorded. Set `amont.severity.pre-commit
  warn`, work for a fortnight, and `amont list` tells you what a rollout would
  actually have cost before you impose it on anybody. Local only — never a ref,
  never pushed. `amont.recordDowngrades false` stops it.

### Fixed

- **`pre-push-pytest` ran whatever `pytest` was first on `PATH`.** It was the
  only Python check resolving with a bare `which`; `ruff` and `pyright` beside
  it already went through the resolver that tries `uv run --no-sync`, then
  `.venv/bin/`, then `PATH`. A project's tests import the project, so a `PATH`
  pytest cannot see a `src/` layout at all — the gate reported
  `ModuleNotFoundError` **as a test failure** and blocked pushes in a
  repository whose suite passes 1296 tests. A gate that cannot tell "your tests
  broke" from "I ran the wrong interpreter" teaches `--no-verify`.

### Changed

- The clock-sensitive tests moved to their own binary, so they no longer
  compete with two dozen neighbours for a scheduler slot. Nothing was
  weakened — same budgets, same assertions.

## v1.24.0

Two additions, both about letting a result travel: a finding now says *where*
so an editor can jump to it, and CI now verifies a push's attestation with a
single-purpose action instead of a copy of shell it could not test.

### Added

- **`amont check <paths…>` — what is wrong with these FILES.** The content
  checks only (ban-terms, secrets, merge-conflict, large-files), with no index,
  no staging and no commit involved, reported as
  `file:line:col: severity: message [check]` — the shape every editor's error
  parser and every modern terminal already understand. `--stdin-filename
  <path>` checks one unsaved buffer on stdin; `--format json` emits the same
  findings as a machine-readable list. Exits 1 if anything blocking was found.

  This is deliberately not a flag on `run`: `run` rehearses a commit — it is
  index-aware, it parks unstaged work, and `restore` exists to undo that. A
  question about content, which may never have been saved, should not inherit
  a stash.

- **Findings carry a position.** The line was always known — `ban-terms`
  blanks comments while preserving offsets precisely so they stay valid, and
  the secrets scanner has returned line numbers from the start — but the
  hook's five-variant outcome had nowhere to put it, so the report could only
  name the file. A new `Finding` type is that place. Positions are a
  reporting concern and never a decision input: a check passes or fails
  exactly as before; where a match cannot be pinned to one offset (a
  whole-file judgement like `large-files`) the report degrades to naming the
  file, as it did for everything until now.

### Changed

- **The eight CI templates verify attestations with
  [`fredericrous/attest`](https://github.com/fredericrous/attest)** instead of
  the ~30 lines of inline shell each of them carried. amont still does not run
  in CI; the action needs nothing but `git` and `ssh-keygen`, lives in its own
  repository with a conformance suite both implementations answer to, and
  explains itself in the job log when it does *not* skip — a non-skip used to
  be silent. Read its `gates` output with
  `contains(fromJSON(steps.attest.outputs.gates), 'pre-push-go-test')`: an
  element match, where the older `covered` string matched substrings.

  The producer half — signing at `pre-push` — stays here, unchanged. amont's
  copy of the consumer (`amont attest covered`) keeps working and is now
  frozen to bug fixes; new verifier work happens upstream. The new docs
  [coding-flow](docs/coding-flow.md) and
  [index fidelity and run modes](docs/index-fidelity-and-run-modes.md) walk
  one commit through every hook, and explain what a fixing check may touch.

## v1.23.0

The two fixes below compound, and neither works without the other. A stamp
that survives a squash-merge lets the tag push skip the local gate; an
attestation findable by tree lets CI skip the same work for that merged tree.
Both were written for the same failure: work is verified on a branch, the
forge rewrites the commit, and every proof was keyed to the object that
rewriting destroys.

### Fixed

- **An attestation is now findable by the tree it signs.** The note was keyed
  by COMMIT while the payload — and the signature — covered the tree, so the
  verifier had to hunt: `HEAD`, then `HEAD^2` for a pull request's merge
  commit. That hunt has a floor it cannot reach past. A squash-merge onto a
  `main` that has moved produces a commit carrying neither the note nor a
  parent that has one, while a valid attestation for that exact tree sits in
  the ref: signed for the content, findable only by the container.

  The note now goes on the tree as well, and `covered` looks there first.
  Demonstrated on a rewritten commit — the commit-keyed hunt finds nothing,
  the tree lookup returns the full gate list. The eight CI templates do the
  same, keeping `HEAD` and `HEAD^2` behind it for notes written by an older
  amont.

  Nothing is loosened, and the same two refusals still decide: the payload's
  tree must equal the checked-out tree, and the signature must verify against
  `allowed_signers`. A note attached to the wrong tree fails the first; a
  forged one fails the second.


- **A gate stamp now follows the content, so a squash-merge does not throw it
  away.** The stamp was written to the COMMIT, and the commit that reaches
  `main` is made by the forge — a squash-merge produces an object this
  machine never saw, carrying no note. So a `git push` of a tag on that
  commit re-ran every gate the branch had already proved. Measured here: the
  branch push took 13 seconds, and the tag push that followed ran the whole
  suite and died on a reset connection.

  The stamp is now written to the tree as well. Identical trees are identical
  content, which is the only thing a test suite reads — the argument `attest`
  already makes for signing the tree rather than the commit, and this
  module's marker has been tree-bound since it was written. This carries the
  binding through to the note. Across five squash-merges in one afternoon in
  this repository, the tree was identical every time.

  Both notes, not either: the commit note is what `git log --notes` shows,
  and dropping it would hide the stamps where people look for them.

  Nothing is loosened. A commit whose tree was never stamped still gets
  nothing, and every other failure — no note, an unparseable one, a git that
  will not answer — still means "no stamp", which runs the gate.

## v1.22.0

### Added

- **The GitHub CI templates carry the `attest` step.** All four forgejo
  templates have had it since attest shipped; none of the GitHub ones did, so
  most people could not adopt the feature even if they wanted to. The step is
  the same one, verbatim, with `.forgejo/allowed_signers` reading
  `.github/allowed_signers` — and the js template carries the long
  explanation the other three point at, as its forgejo twin does.

  Verified by running the step's actual shell against a real signed note:
  it fetched the notes ref, checked the version line, the platform and the
  tree, verified the signature with stock `ssh-keygen`, and emitted
  `covered=… pre-push-cargo-test` — which is what makes the template's
  `cargo test` step skip. With no `allowed_signers` it exits 0 with `covered`
  empty and every gated step runs, which is the only failure mode it has.

- **Every release now proves `brew install` works.** `publish-tap` verified
  that the formula parses and that its checksums match the release, and
  neither is the question a user asks. amont's own formula kept a
  `bin.install` line for a binary that had left the archive three releases
  earlier, so `brew install` failed outright the whole time while every
  release went green. A macOS job now installs from the tap with no
  checkout — seeing only what a stranger sees — asserts the version, and
  runs `brew test`, which is the only place the installed artifact is
  exercised at all.

### Fixed

- **An attestation now vouches for the gate worth skipping CI for.**
  `attestable` filtered on `Scope::matches`, which also asks whether the
  repository has *opted in* — whether a `Cargo.toml` exists. Asking that of a
  push DIFF can only answer no unless the push happened to touch the marker,
  so `pre-push-cargo-test` was vouched for by a push that edited `Cargo.toml`
  and never by one that edited only `.rs` files. Which is to say: never, on
  the ordinary Rust push, and precisely the gate a CI run most wants to skip.

  Measured on the same push, before and after:

  ```text
  1.21.0   attested … pull-rebase audit-rust
  fixed    attested … pull-rebase audit-rust pre-push-cargo-test
  ```

  Opt-in is a fact about the repository, settled when the dispatcher decided
  the check runs here at all. `Scope::touches` asks only about the change,
  which is what a caller holding a diff means. A push in another language
  still vouches for nothing — that guard is what `touches` keeps, and it is
  why this is not simply dropping the scope test.

  It remains a proxy, and the module says so: no gate reports whether it
  actually ran, so scope is the closest available stand-in. It is now a good
  one. Closing the last of the gap means an outcome that distinguishes "ran
  and passed" from "found nothing to do", which is a change to every gate and
  to `Outcome` itself.

## v1.21.0

### Added

- **A built-in push gate can be moved to commit time with one declaration.**
  Gate-pairing has always been documented, and until now it only worked for
  checks declared in `amont.conf` at *both* stages — the pairing looked
  exclusively at declared externals, and built-ins are never among them. So
  `pre-push-cargo-test`, `pre-push-pytest`, `pre-push-go-test` and
  `pre-push-run-tests-js` were structurally excluded from a feature this
  project ships and writes about. Adopting it for a Rust repository meant
  declaring `cargo test` at both stages *and* adding `hook.skip
  pre-push-cargo-test`, or running the suite twice.

  Now the commit-time half is the whole of it:

  ```text
  # stage       name        scope   severity  command
  pre-commit    cargo-test  *.rs    block     cargo test
  ```

  `pre-push-cargo-test` defers to the per-commit stamps that earns, saying
  `✓ cargo-test gated at commit instead`. The name must be the built-in's
  short one — `cargo-test`, not `pre-push-cargo-test`.

  Unchanged: a `--no-verify` commit carries no stamp and brings the gate
  back, out loud. Every failure in the stamp path still means "run the
  check", which is the only safe direction and the reason this was a small
  change rather than a risky one.

- **A push gate that runs long says what it is sitting on.** `git push`
  opens its connection to the remote, reads the remote refs — which is where
  `pre-push`'s own stdin comes from — and only then calls the hook. The
  connection is already open and goes idle for exactly as long as the gate
  runs, and a remote may close it first. git then reports `Connection reset
  by peer`, which reads as a network fault and says nothing about the wait
  that caused it.

  On the first heartbeat of a push gate — a check that has already run a full
  minute — amont now names that, once, and never at commit time where no
  connection is waiting.

  It deliberately does **not** recommend `ServerAliveInterval`. That setting
  was already in force on the machine where this was diagnosed and the remote
  reset the connection anyway; whatever it measures, it is not packets. The
  note says keepalive does not help and points at gate-pairing above, which
  does.

### Fixed

- **Per-file relevance in gate-pairing no longer asks the opt-in question.**
  It used `Scope::matches`, which also checks a scope's opt-in files — and
  asking "is there a `Cargo.toml`" of a single `.rs` path can only answer no.
  Harmless while pairing was declared-only, since `amont.conf` scopes carry
  no opt-in, and fatal the moment built-ins could pair: every changed file
  was judged irrelevant, so every push in every Rust repository would have
  reported "not paired" and silently run the suite anyway. Opt-in is a fact
  about the repository, settled when the dispatcher decided the check runs
  here at all.

### Note

Attestation is unchanged and now documented in a test: a gate with an opt-in
file is not vouched for by a push that did not touch that file, so a
`.rs`-only push does not attest `cargo-test` whether the gate ran or was
paired away. That predates this release and errs the safe way — CI re-runs a
suite rather than skipping one nobody proved on that tree.

## v1.20.1

### Fixed

- **The npm package could never run.** `amont@1.20.0` — and every version
  back to whenever `bin/native.js` was split out — shipped `bin/amont.js`
  without the `bin/native.js` it requires, so `npm i -D amont` installed
  cleanly and then died on first use:

  ```
  Error: Cannot find module './native.js'
  ```

  `package.json`'s `files` named `bin/native.js` the whole time. But `files`
  narrows what ships from a staged directory — it cannot conjure a file that
  was never put there, and `scripts/npm-pack.sh` copied only `amont.js`. npm
  does not warn about a `files` entry matching nothing, so a green release
  produced a package that could not start, four times over.

  Nothing else was affected: Homebrew, cargo, the shell installer and the
  release binaries never went through that wrapper. The npm route is the one
  that was broken, and it was broken completely rather than subtly.

### Added

- **Two guards, because the release was green every time this shipped.**
  `npm-pack.sh` now asserts that every file `package.json`'s `files` names is
  actually staged, and the release workflow packs the ROOT package and greps
  its tarball for both wrappers. It already did that for a platform package —
  checking only those is precisely what let the root ship broken.
  `tests/npm_packaging.rs` cross-checks the same thing statically.

## v1.20.0

### Changed

- **The six platform packages moved under the `@amont-hooks` npm scope.**
  `amont-darwin-arm64` and friends are now
  `@amont-hooks/darwin-arm64`, `@amont-hooks/linux-x64-gnu`, and so on.

  **`npm i -D amont` is unchanged** — the package people depend on keeps its
  bare name. Only the six build artifacts it resolves moved, and npm resolves
  them by `os`/`cpu`/`libc` exactly as before.

  The reason is a failure in the sibling project. `amont-agent`'s release
  tried to publish an unscoped `amont-agent-win32-x64` and npm refused it:
  *"Package name triggered spam detection"* — on the name alone, while
  `amont-agent-linux-x64-musl` beside it went through. Which unscoped name
  trips that heuristic is not something you can predict or appeal quickly, so
  every new target was a coin flip: adding aarch64-musl or aarch64-windows
  would roll it again. Names under a scope you own are not subject to it.

  It also stops six build artifacts squatting six unscoped top-level names,
  and makes plain that they are not packages to install directly. This is the
  same move esbuild made (`esbuild-linux-64` → `@esbuild/linux-x64`), and the
  shape rollup, swc and biome all ship.

- **The npm publish loop names its packages explicitly** instead of globbing
  `dist/npm/amont-*`. That glob now matches *nothing*, since scoped packages
  lay out under `dist/npm/@amont-hooks/` — it would have published zero
  platform packages and then published `amont` against six dependencies that
  do not exist, which npm's immutability makes a version bump to recover
  from. `tests/npm_packaging.rs` asserts the loop and `npm-pack.sh`'s table
  name the same six.

- The platform manifest now declares `publishConfig.access: public`. Scoped
  packages default to **restricted**; the workflow already passed
  `--access public`, and saying it in the manifest too means a hand-run
  `npm publish` from `dist/` cannot quietly publish six private packages the
  root then cannot resolve.

### Note for anyone who pinned a platform package directly

You should not have, and there was never a reason to — but if you did, the
old unscoped names stop receiving updates at 1.19.0 and are deprecated with a
pointer to the new ones.

### Fixed (recorded late)

These shipped in 1.20.0. Their entries sat under "Unreleased" through two
releases, so neither this release's notes nor 1.21.0's mentioned a change
both contained — the changelog said less than the tag did.

- **`pre-push-branch-protect` no longer refuses the push that creates a
  branch.** git sends 40 zeros as the remote oid when the branch does not
  exist on the remote yet; the check never read that field, so it treated
  the first push of a new repository — always a push to `main` — exactly
  like a direct push over shared history.

  That was the worst possible failure for this check in particular. The
  advice it prints, "Open a Pull Request", cannot be followed when there is
  no base branch to open one against, so the only way past was
  `git push --no-verify` — which switches off every other pre-push gate too,
  and having been taught once, gets reached for again. A guard that can only
  be satisfied by the blanket bypass has taught the bypass.

  Protection is unchanged from the second push onward, and a creation
  alongside a real update in the same push still fails.

- **`pre-commit-branch-protect` is quiet on a branch that has never been
  pushed.** Its whole content is "pushing it will be refused", which after
  the above is false in a repository whose first commit has not been pushed
  anywhere — and it would have sent somebody to `git switch -c` to escape a
  refusal that was not coming. It now speaks only when the branch actually
  exists on a remote.

## v1.19.0

### Removed

- **`amont-agent` has moved to its own project:**
  <https://github.com/fredericrous/amont-agent>. It is no longer bundled with
  amont — not in the release tarball, not in the `amont` npm package, and not
  in `install.sh`/`install.ps1`.

  **Your installed copy keeps working and is not removed by this upgrade.** To
  keep getting updates, install it from its own project:

  ```sh
  brew install fredericrous/tap/amont-agent
  # or
  curl -fsSL https://raw.githubusercontent.com/fredericrous/amont-agent/main/install/install.sh | sh
  ```

  Then `rm ~/.local/bin/amont-agent` is safe once the new one is on `PATH`, and
  `amont-agent doctor` will confirm which binary Claude Code is running.

  Nothing about the guard's behaviour changed in the move: same config keys
  (`amont.agent.*`, `$AMONT_AGENT_OFF`), same journal path, same decisions. Its
  first release from the new home is `v2.0.0` — the major bump marks that it
  must now be installed separately, and keeps the two version streams
  independent so `amont 1.19` and `amont-agent 2.0` never look like they must
  match.

  Why: it targets a different audience, needs none of this project's
  constraints — it is not on the commit path and takes dependencies happily —
  and nothing here ever depended on it. Bundling meant a stranger could only
  find it by first adopting a git-hook manager.

- `docs/agent-guard.md` moves with it, and is replaced by
  [a book of its own](https://github.com/fredericrous/amont-agent/tree/main/docs).

## v1.18.2 — 2026-08-25

- **`graduate` on an installed binary can see its evidence.** The reviewed
  corpus was looked up at the path of the machine that BUILT the binary — a
  CI runner, for every release — so every installed copy reported "0
  reviewed cases" and refused every promotion, while the evidence sat in the
  repository. Each rule's corpus is now compiled into the binary at the
  version it was reviewed for; a checkout's file still wins when present, so
  a line just appended counts. The refusal names a path that exists.

## v1.18.1 — 2026-08-25

- **A rule's question is asked in the directory the command moves to.**
  A third of real commands begin `cd /somewhere && …`, and `stale-base` and
  `bare-stash-pop` answered their "is this checkout behind / shared" question
  in the SESSION's directory instead — so a branch created in an up-to-date
  clone was advised as stale because the terminal happened to sit in a
  checkout that was. The last `cd` before the git command now decides where
  the question is asked; a `cd` nobody can resolve without running the shell
  (`cd $(mktemp -d)`, `cd -`) falls back to the session, never a guess.


- **A stale `AGENTS.md` is named before it is believed.** The generated
  block is what an agent reads at the start of a session and follows for the
  rest of it, and a release that changes the block — 1.17.0 changed what it
  says about timeouts — left every repository's copy quietly wrong until
  `amont-fleet` happened to run. Now `amont-agent` says at session start that
  the block is behind, and the thirty-fourth check, `pre-commit-agents-md`,
  says it again at the commit — warn-only, and under `amont.fix true` it
  regenerates and re-stages the file instead. Both are silent for a
  repository that never opted in, and the commit check stays out of merges,
  rebases and cherry-picks.

- **Two findings reach the model as two paragraphs.** `amont-agent`'s
  emitter escaped every control byte, newline included, so a command that
  tripped two rules — or a session notice with two things to say — arrived
  as one paragraph with a literal `\x0a\x0a` in the middle. The newline is
  now the one control character the text may carry; everything else is still
  escaped.

## v1.17.0 — 2026-08-25

- **A check is judged stuck by its silence, not by a wall clock.** One
  ten-minute `amont.timeout` had to answer two questions — "is this tool
  hung?" and "is this suite slow?" — and could only be right about one of
  them: a laptop under load ran the push gate's `cargo test` past it, twice
  in one evening, and the kill message arrived after the wait. Now a command
  that writes nothing for `amont.idleTimeout` (default 120s) is killed as
  stuck — faster than before for a real hang — and the wall clock becomes a
  ceiling, `amont.timeout`, that can afford its new default of an hour. The
  kill message says which clock fired and what that means: silent → look at
  the tool; still printing → raise the ceiling.

  The wait is no longer blind, either. On a terminal the live region shows
  `· quiet 45s/2m` once a check has been silent for half a minute and
  `· 50m/1h` once it nears the ceiling. Piped — an agent, CI — one plain line
  a minute per running check says it is alive, when it last printed, and,
  the first time, both budgets. The generated AGENTS.md now states this
  repository's actual budgets and tells an agent whose tooling caps a
  foreground command to run it in the background rather than pick a number.

- **A commit landing on `main` is told, at commit time, that its push will
  be refused.** `pre-push-branch-protect` fires at the first moment a push to
  `main` exists — right for `git push feature:main`, late for the other way
  it happens: a checkout left on `main`, commits stacked there, the refusal
  after the work is done, and `--no-verify` as the answer. The thirty-third
  check, `pre-commit-branch-protect`, is the same contract said at the
  commit, when the fix is one `git switch -c` and the commit comes along. A
  warning, never a block; quiet on a detached head and in a remoteless
  repository; `hook.skip branch-protect` silences both voices.

- **A session that opens in a stale checkout is told so.** Nothing fails when
  you build on code the remote has moved past; the feature just turns out to
  exist already, a day later. The `SessionStart` entry `amont-agent` already
  installs now refreshes `origin/main` (one branch, killed at 5s, skipped when
  `FETCH_HEAD` is under ten minutes old) and, when `HEAD` is behind, states
  the count and the newest commit it is missing. It never pulls: moving
  `refs/remotes/origin/*` is safe in every worktree at once, moving `HEAD` is
  not.

  A sixth rule, `stale-base`, catches the moment that gap is about to be
  inherited — `git worktree add`, `git checkout -b`, `git switch -c` from
  `HEAD` or a local branch that is behind. It ships advising, refuses
  nothing, and stays silent for the remedy (`… -b feat/x origin/main`).
  `git config amont.agent.fetch false` keeps the guard off the network;
  `checkout.defaultRemote` picks which remote counts.

## v1.16.0 — 2026-08-21


- **A guard that reads a shell command before Claude Code runs it.** `amont`
  gates commit and push; it cannot see a defect that lives in the command
  string and never reaches a git hook. `git push … | tail -5` reports the
  pipe's exit status, so a rejected or killed push reads as success and the
  error text is discarded with it. `amont-agent` is a Claude Code hook that
  refuses that command and says why, and it ships in the release archives, the
  npm packages and both installers alongside `amont` and `amont-fleet`.

  Install it with `amont-agent install --write`, check on it with
  `amont-agent doctor`, and turn any rule off with
  `git config --global amont.agent.<rule>.stance observe`. Five rules ship;
  only `pipe-to-tail` blocks, and only because seven weeks of measurement
  showed it was the one habit not correcting itself. The other four observe.

  Nothing here is asserted: `amont-agent backtest` replays your own transcripts
  and reports firings per 1,000 tool calls per week, and `amont-agent corpus
  check` replays reviewed judgements so a rule that regresses is a red build
  rather than a metric nobody is watching. See
  [The agent guard](https://fredericrous.github.io/amont/agent-guard.html).

- **`bare-stash-pop` sees the round-trip, and stops firing on its own remedy.**
  Asked whether the rule could move from `observe` to `deny` and tested it
  first: it missed the very shape it exists to catch, because a bare `git
  stash` earlier on the line abandoned the whole scan — so `git stash; …; git
  stash pop` went unseen. It also fired on `git stash pop stash@{2}`, the fix
  its own advice recommends, because the shell lexer ended a clause at `{` and
  truncated the reference; and on `refs/wtstash/<worktree>`, the namespace
  people adopt precisely to stop sharing `refs/stash`. `stash@{0}` still
  fires in every spelling — it names the shared top of stack, which is what a
  bare pop takes. The corpus grew 22 → 32 reviewed judgements, 9 → 14 of them
  negative, one per defect.

## v1.15.0 — 2026-08-20

- **The Windows build stopped shipping CRLF hooks.** This repository tracked
  no `.gitattributes`, so every checkout obeyed its own `core.autocrlf` —
  and Git for Windows defaults that to true. The consequence was not
  cosmetic: `install::SHIM` is an `include_str!`, so the Windows runner's
  CRLF checkout was compiled INTO the binary. v1.14.0's `amont.exe` carried
  `#!/bin/sh\r\n`, its archive shipped an 82-CR `pre-commit`, and every
  `amont install` there wrote a POSIX shell script with a carriage return in
  the shebang. Git for Windows tolerates it — its CI runs a real commit
  through those shims, which is exactly why nothing caught it — but a
  release artifact that differs by BUILD HOST is not a thing to leave
  standing. `.gitattributes` now pins both copies of the shims (the
  installable set and the one the crate embeds, which a root-anchored
  pattern would have missed) plus every `.sh` to `eol=lf`, and a test
  asserts the compiled-in bytes carry no `\r` — checked from the side that
  actually ships, on the Windows job that could regress it.
- **The gate-stamp flake is fixed, and it was a lock with half a
  contract.** `TEST_CWD` serialised the tests that MOVE the process cwd —
  but not the ones that merely depend on it, and production code spawns git
  without `-C`. So while `gate_stamp` held the cwd inside its fixture,
  `restage_distinguishes_nothing_from_failure` ran `git add` there, took
  that repository's `index.lock`, and the fixture's own `git commit` failed
  128; the panic then landed three lines later on a missing gate stamp.
  Roughly one run in forty. The cwd-reading test now takes the same lock and
  the lock says what it covers. Verified: 2 reproductions in 85 runs before,
  0 in 60 after.
- **The fixtures report git's exit status**, which is what made the above
  findable at all — `gate_stamp` and `attest` discarded it, turning a setup
  command that never ran into a product-shaped failure further down. Same
  rule the checks themselves obey: git failing is not git answering.

## v1.14.0 — 2026-08-20

- **`amont list --json` says which contract it is, and the field names are
  pinned to the page that documents them.** The document now opens with
  `"format": "amont-list-v1"` — every other machine-readable thing this tool
  writes carries a version and refuses what it does not recognise, and its
  most public one carried none. Bump it when a field's meaning changes or a
  field goes; adding a field does not, which is what the object shape was
  always for. `docs/checks.md` gained the envelope list and a table of every
  `checks[]` field, and a test now fails if the code emits a field the page
  does not name **or** the page promises one the code does not emit. The
  failure this closes is quiet by nature: a reader who guesses a field name
  gets `null` back, not an error, and `null` reads as a plausible answer —
  "nothing is skipped", "no override". That happened while verifying a
  release, and the wrong number looked entirely right.

## v1.13.3 — 2026-08-20

- **`audit-python` understands uv projects, instead of never running.** It
  invoked `pip-audit -r requirements.txt` and nothing else, so a PEP-621 /
  uv project — which has `pyproject.toml` and `uv.lock` and no
  `requirements.txt` — reported *"the audit did NOT run"* on every push,
  forever. Found across a whole fleet: six Python repositories in that
  state, one of them carrying 53 known vulnerabilities in 8 packages that
  nobody had been told about. Installing `pip-audit` did not help and could
  not have; the invocation was the bug.
  It now audits the INSTALLED tree (`pip-audit --path <venv>/site-packages
  --skip-editable`) when there is no requirements file. Exporting one is
  not an option: `uv export` emits workspace members and private-index
  dependencies, and pip-audit resolves a requirements file in a throwaway
  venv that can reach neither, dying on "No matching distribution found".
  The installed tree also happens to be the truer question — those are the
  versions actually imported. `$VIRTUAL_ENV` wins over `.venv`, the python
  version directory is discovered rather than guessed, and the Windows
  `Lib/site-packages` layout is handled. With neither a requirements file
  nor a virtualenv it still reports Unavailable, now naming both places it
  looked.

## v1.13.2 — 2026-08-20

- **The generated block is Prettier-clean, so amont stops contradicting
  itself.** amont ships `pre-commit-prettier`, and its own `AGENTS.md` /
  `CLAUDE.md` failed it: Prettier wants a blank line after an opening HTML
  comment, `_emphasis_` rather than `*emphasis*`, and a blank line before a
  closing one. Every JS repository was therefore stuck between two amont
  checks — and `prettier --write` on a generated file is exactly what
  `agents-md --check` then reports as drift, so satisfying one check
  created the drift the other exists to prevent. The generator now emits
  what Prettier wants; a unit test pins all three rules, and the real
  `prettier --check` was run against both files to confirm.

## v1.13.1 — 2026-08-20

- **`amont agents-md` now writes a CLAUDE.md signpost beside AGENTS.md.**
  Claude Code loads `CLAUDE.md`; the tool-neutral convention is
  `AGENTS.md`. A repository carrying only the latter was handing an agent
  no guidance at all — including this repository, whose block had sat in
  `AGENTS.md` since August and drifted unnoticed. The guidance still has
  ONE home; the signpost is a generated, marker-delimited pointer to it,
  so `--check` reports a stale signpost exactly as it reports a stale
  block, and `amont-fleet fix --apply --agents-md` writes both. A
  hand-written "see AGENTS.md" line would have been the one part able to
  rot in silence; this cannot.
- The block's timeout paragraph gained one sentence: run `git commit` and
  `git push` **bare** and check the effect, because trimming their output
  with `| tail` reports the pipe's exit status and a killed or rejected
  run then reads as success.

## v1.13.0 — 2026-08-20

- **"git could not answer" stopped reading as "nothing is stamped".** Four
  paths in the gate-stamp machinery treated a failed git call exactly like
  a clean negative answer: no tree to record, no stamp to bind, no stamps
  to find. The verdict was already the safe one — the gates re-run, never
  skip work on a question that could not be asked — but it was silent, so
  a single transient git failure was indistinguishable from an ordinary
  unstamped commit. Each now says which happened. (An absent notes ref is
  NOT one of these: `git notes list` answers 0 with empty output there, and
  a test now pins that, because the whole distinction rests on it.)
- **One test no longer swaps the whole process's `PATH` out from under the
  others.** The Windows extension-order test set `PATH` to a temp directory
  for the length of one call, while ~340 tests ran in parallel around it —
  any git spawned in that window failed with "not found", which is a hard
  error nothing retries, and the caller read it as git's answer. `which`
  gained a `which_on(path, tool)` seam so the test passes its path instead
  of installing it; `which` itself is unchanged for every caller.

## v1.12.1 — 2026-08-20

- **An attestation no longer vouches for a gate that had nothing to do.**
  Caught on a real note in the wild: a JS-only push minted
  `gates … pre-push-cargo-test pre-push-go-test pre-push-pytest`, because a
  language gate with no files of its language finds no crate/module root and
  returns `Passed` having run NOTHING. Right for a push gate — there was
  nothing to object to — and wrong for an attestation. Harmless in a
  single-language repository, unsound in a mixed one: CI would skip a suite
  nobody had run on that tree. The attestation now lists only gates whose
  declared `scope` the push actually touched; unscoped checks (secrets,
  branch-protect) still count, because they really do run every time, and a
  push whose changed files cannot be computed vouches for nothing scoped —
  the direction that makes CI run the suite.
- **Uninstall forgets what it wrote — everywhere.** `amont uninstall` swept
  its own repository's bookkeeping but left the `amont.conf` trust record
  behind, so a reinstall silently re-honoured consent given to a file
  somebody reviewed once, long ago; `amont-fleet uninstall` removed shims
  from every repository and swept none of them, leaving a stamp ref, a
  ledger and a trust record in each. Both now call one shared list — gate
  stamps, attestation notes, bypass ledger, skew marker, known-identity
  memo, trust — and say out loud which parts they forgot. Trust is revoked
  on purpose: consent defaults to no everywhere else here, and re-granting
  is one `amont trust`, which shows you the file again. `hook.skip` and
  `amont.severity` stay untouched, as always, and so does uncommitted work
  — parked changes in `$GIT_DIR/amont-held` survive any uninstall, because
  `amont restore` has to keep working after the hooks are gone.

## v1.12.0 — 2026-08-20

## v1.11.1 — 2026-08-20

- **`amont attest covered` found no signers from a subdirectory, and said
  nothing about it.** It resolved `.forgejo/allowed_signers` relative to the
  working directory, so a workflow step carrying a `working-directory` — a
  monorepo running its matrix inside `packages/<x>` — found no signers file,
  printed nothing, and fail-opened *forever*: the suite still ran, CI stayed
  green, and no output anywhere said the gate was dead. The path is now
  anchored to the repository root. Fail-open is the right behaviour for a
  failure; it is the wrong behaviour for a permanent misconfiguration, and
  silence made the two indistinguishable.

## v1.11.0 — 2026-08-20

- **A repository can say which amont it means.** `set minVersion 1.11.0`
  in a trusted `amont.conf` (or plain `amont.minVersion` config) puts a
  version floor in the repository itself: a binary older than the floor
  says so once per stage, naming both versions. Warn-only — a binary one
  release behind used to lack the team's newest checks *silently*, and
  nothing committed could even say so.
- **The push path's network verbs have deadlines.** `pull-rebase`'s
  reachability probe and `branch-pattern`'s initial-push check are killed
  at min(`amont.timeout`, 30s); the sync itself and `kustomize build` run
  under the full `amont.timeout`. Offline now reads as "could not reach
  the remote — skipping sync" instead of the wrong diagnosis "upstream no
  longer exists" (ls-remote's exit codes 2 and 128 are finally kept
  apart), and a remote that accepts the connection and then says nothing
  can no longer hold a push hostage. `amont.timeout 0` still disables
  every deadline.
- **Windows gets the safety-critical paths.** `amont trust` can be granted
  interactively (the prompt reads `CONIN$`, the console's `/dev/tty` —
  before this, Windows always declined, so declared checks stayed
  politely disabled), and Ctrl-C mid-check restores parked unstaged
  changes before dying, via `SetConsoleCtrlHandler` — same contract as
  the unix signal handler, same lock against the mid-park race.

## v1.10.0 — 2026-08-20

- **An attestation says where it ran, and a matrix leg only skips its own
  platform's work.** The note gained a `platform` line (`aarch64-macos`,
  `x86_64-linux`, …) and the format is now `amont-attest-v2`;
  `amont attest covered` defaults to requiring it to match the verifier's
  own platform, so a laptop's `cargo test` retires the macOS leg of a
  matrix and leaves the Linux and Windows legs untouched — with no per-leg
  configuration, since every leg runs the same one-liner. A suite whose
  result really is platform-independent says so in the committed workflow
  with `--platform any`, which is a claim about the suite and therefore
  belongs where the suite is defined, not on the machine holding the key.
  The version bump is the safety: a v1 verifier cannot know a v2 note ran
  somewhere else, so it reads it as no attestation and runs the tests.
- **`amont attest covered` — the attestation's verifying side as a CLI
  verb.** CI's step collapses from a 30-line sh block to
  `echo "covered=$(amont attest covered)" >> "$GITHUB_OUTPUT"`: fetch the
  notes ref, find the note on `HEAD` (or `HEAD^2` for a PR merge
  checkout), insist on the format version and on tree equality with the
  checkout, verify via `ssh-keygen -Y verify`, print the covered gate
  names. Empty output and exit 0 on every failure — fail-open is the
  contract, not the workflow author's option. `--signers`/`--principal`
  default to the committed `allowed_signers` (`.forgejo/` then `.github/`)
  and the first principal it names. The public templates keep the portable
  sh and mention the one-liner.

## v1.9.0 — 2026-08-20

- **The manifest carries the team's policy.** A trusted `amont.conf` can now
  say `severity clippy warn`, `skip yamllint`, and `set commit.subjectMax 50`
  — committed, reviewed lines instead of sixty people running the same
  `git config` incantation. Trust-gated like everything else in that file:
  untrusted policy is inert and says so once per run, and the trust prompt
  shows the policy you are consenting to. Precedence is a specificity
  ladder per key — default < system < global < **policy** < local <
  worktree < command — so the team's decision beats your global
  preferences and your local config in that repository still beats the
  team. Skips union across all sources and announce their origin
  separately ("by hook.skip" vs "by amont.conf"). `set` reaches an
  allowlist only (thresholds, commit style, `autoRebase`, `timeout`,
  `testPushedTree`) — never `amont.fix` or the trust decision itself,
  because a committed file must not change what already-approved commands
  may DO. `amont list` (and `--json`, additively) now names each
  severity's source; the fleet dashboard shows policy rows with origin
  `amont.conf`, folded into the same ladder the dispatcher uses. On a git
  too old for `--show-scope` (< 2.26) precedence degrades fail-safe: all
  git config beats policy.

## v1.8.0 — 2026-08-19

- **Signed test attestations: CI can skip what pre-push already proved.**
  With `git config amont.attest true`, a push whose block gates all passed
  leaves a signed note (`refs/notes/amont-attest`) on each pushed tip and
  sends the ref along to the remote. The note binds the **tree hash** (the
  content the gates actually ran against — a reword or tree-preserving
  rebase keeps its attestation, a single changed byte loses it), the names
  of the gates that PASSED (`Warned`/`Unavailable` never appear — "could
  not run" is not "passed"), and the amont version, signed with
  `ssh-keygen -Y sign` (key: `amont.attestKey`, default
  `~/.ssh/amont-attest`). CI verifies with stock git + ssh-keygen against a
  committed `allowed_signers` file and skips a test step only when the
  attested tree is exactly the tree it checked out AND the step's gate is
  named — amont itself still does not run in CI. Fail-open in one direction
  only, same doctrine as the gate stamps: any failure anywhere means CI
  runs the tests; an attestation can only ever save a redundant run. The
  four Forgejo CI templates now carry the verify step. Off by default.

## v1.7.4 — 2026-08-19

- **v1.7.3, delivered** (that tag's builds died on the runners' apt mirror
  three times; like v1.7.0 it published nothing). The install step now
  rewrites `/etc/apt/apt-mirrors.txt` — the runner routes apt through
  `mirror+file:`, so v1.7.2's rewrite of the sources files alone still let
  every fetch start at the Azure mirror.

## v1.7.3 — 2026-08-19

- **Linters run at zero warnings.** eslint exits 0 under any number of
  warning-level findings, yamllint under warning-level rules, pyright under
  warning diagnostics — so those findings accumulated into a list nobody
  was forced to read: a human scrolls past it, an agent reads "passed" and
  moves on. The three now get `--max-warnings 0`, `--strict` and
  `--warnings` respectively (clippy always had `-D warnings`), the CI
  templates say the same thing, and a repository that wants the old
  behaviour has the existing per-check downgrade:
  `git config amont.severity.lint-js warn`.

## v1.7.2 — 2026-08-19

- **The CI backstop, stated and shipped.** amont deliberately does not run
  in CI — CI wants the real tools, called directly. Eight copyable
  workflow templates (`templates/ci/{github,forgejo}/{rust,js,python,go}.yaml`)
  express amont's local policy in native steps, each annotated with the
  check it mirrors, audits keeping their branch-warns/release-blocks
  split. The amont-only checks (ban-terms, secrets, large-files,
  conventions) stay deliberately local. New docs chapter: *The CI
  backstop*.
- **`amont run` accepts short names.** `amont run ban-terms` now resolves
  exactly as `hook.skip ban-terms` always did; an ambiguous short name
  (`branch-pattern` names two checks) lists both full ids instead of
  guessing, and a short-named pre-push check still gets its synthetic
  refs.
- Two messages lost their accidental mid-line whitespace runs (the
  conventions held-back line and the gate-pair "running it here" line).

## v1.7.1 — 2026-08-19

- **v1.7.0, delivered.** Same features as below; the v1.7.0 tag never
  shipped because the release runners' apt mirror hung the Linux
  cross-builds for their whole 30-minute budget, three attempts in a row.
  The install step now uses the canonical archive, bounds and retries every
  fetch, and carries its own five-minute budget — a mirror outage costs a
  cheap rerun, not the release.

## v1.7.0 — 2026-08-19

- **The team-rollout story.** Hooks only protect the machines that
  installed them, and only npm repositories could self-install on clone.
  Three pieces close the gap:
  - **`amont enroll`** — the machine-level standing grant as one command:
    binary, template directory, and `init.templateDir`, refusing to
    overwrite a template dir that already belongs to something else, and
    idempotent. Every future `git clone` and `git init` arrives with the
    hooks; onboarding is two lines, once per machine.
  - **`amont.conventions declared`** — what makes that grant safe on a
    machine that also clones other people's projects. The house rules
    (commit shapes, branch names, lint/format gates, suites, audits,
    auto-rebase, the `commit-msg`/`prepare-commit-msg` hooks) run only in
    repositories that commit an `amont.conf` — an empty file declares,
    and presence executes nothing, so no trust decision is needed. The
    safety net (`merge-conflict`, `secrets` at both stages,
    `large-files`, `ban-terms`) runs everywhere. Held-back stages say so
    in one line; `amont list` reports the state, `--json` carries
    `"conventions_apply"`. The default, `everywhere`, changes nothing.
  - **[Rolling out to a team](https://fredericrous.github.io/amont/team-rollout.html)**
    — the doc chapter: the recipe, and honesty about what stays
    unsolved (hooks are advisory; the backstop belongs in CI).
- `amont.largeFileWarn` / `amont.largeFileBlock` are now in the
  configuration page's key table, where the other keys already were.

## v1.6.10 — 2026-08-19

- **The Go language track.** Four new checks give Go repositories the same
  lane Rust has had: `pre-commit-gofmt` (handed exactly the staged files;
  repairs and re-stages under `amont.fix true`), `pre-commit-go-vet`
  (`go vet ./...` per touched module — a `go.mod` dependency bump alone
  still vets), `pre-push-go-test` (`go test ./...` per touched module,
  against the pushed tree, per ref), and `pre-push-audit-go`
  (`govulncheck`, opted in by a `go.sum`; informational findings warn,
  code-affecting vulnerabilities block a `v*` tag push like the other
  audits). All scoped: a repo without Go never invokes the toolchain.
  Thirty-two built-in checks.

## v1.6.9 — 2026-08-19

- **Debug leftovers are caught in every language, not just JS.**
  `pre-commit-ban-terms` — until now JS/TS-only (`describe.only`, `fit(`,
  `debugger`) — learns Rust and Python: a staged `dbg!(…)`, `breakpoint()`,
  `pdb.set_trace()` or `ipdb.set_trace()` refuses the commit the same way.
  Each language gets its own comment/string blanker, so a term named in a
  doc comment, a raw string `r#"…"#`, or a docstring stays discussion,
  while a call inside an f-string interpolation (`f"{breakpoint()}"`) is
  still code and still caught. Same check, same `hook.skip ban-terms`
  escape, no new configuration.

## v1.6.8 — 2026-08-16

- **The large-file guard.** Git history never forgets a megabyte: a staged
  file over `amont.largeFileWarn` MB (default 10) is named at commit — a
  large asset can be deliberate, and this is the moment to decide — and
  one over `amont.largeFileBlock` MB (default 100, GitHub's own refusal
  line) blocks with the remedy named: git-lfs, or keep it out of history,
  because deletion later does not remove the bytes.
- **The Python test gate.** `pre-push-pytest` closes the parity gap: JS
  had a push-time suite from the start, Rust gained `cargo-test`, and now
  a repository declaring a pytest setup (`pytest.ini` or `conftest.py`)
  runs its suite against the pushed tree, per ref, for pushes that change
  Python. Twenty-eight built-in checks.

## v1.6.7 — 2026-08-16

- **Secrets never leave the machine.** Two new checks, one leak, both
  moments: `pre-commit-secrets` blocks a staged credential (private key
  headers, AWS access key ids, GitHub/Slack/Google/Stripe-live/npm/
  OpenAI/Anthropic token shapes) while it is still a ten-second fix, and
  `pre-push-secrets` scans every line every pushed commit adds — a
  `--no-verify` commit, another tool's commit, a secret added and removed
  within the pushed range — because the push is the last moment a secret
  is recoverable and after it the remedy is rotation, not history editing.
  Curated token shapes, no entropy heuristics, no network; per-line
  `amont:allow-secret` pragma for legitimate fixtures; reports are
  redacted (the kind and the place, never the matched text). Twenty-six
  built-in checks now.

## v1.6.6 — 2026-08-16

- **Dependency audits, with the severity the push deserves.** Three new
  pre-push checks — `audit-rust` (`cargo audit`, opted in by `Cargo.lock`),
  `audit-js` (`npm audit`, by `package-lock.json`), `audit-python`
  (`pip-audit`, by `requirements.txt`) — bring the release workflow's
  policy to the machine where the push starts: known vulnerabilities are a
  named WARNING on a branch push and a REFUSAL on a push carrying a `v*`
  tag, because a tag is a release and immutable registries take nothing
  back. Warning-class advisories (unmaintained/unsound) are named and never
  block; a missing tool or unreachable advisory database is loud and never
  blocks — the offline case must not teach `--no-verify`. The tools' output
  decides, never the exit code alone. Twenty-four built-in checks now.

## v1.6.5 — 2026-08-16

- **The fleet's defaults stopped being one person's laptop.** `--binary`
  defaulted to `~/.local/bin/amont` — on a machine whose amont had moved to
  homebrew's prefix, every correctly-baked shim read as a stale bake. It now
  defaults to the `amont` on PATH (what a shim's own fallback would
  execute — probing reality, not guessing), with the install path kept as
  fallback. `--root` still defaults to `~/Developer` when it exists; a home
  without one is refused with the remedy named (`--root <dir>`) instead of
  presenting one machine's layout as a fact about every machine.

- **A gate is a name, not an npm script.** The commit-time gate was keyed to
  the push gate's three package.json scripts (`typecheck`, `test:unit`,
  `test`) — the moment a Rust or Python repository wanted a gated
  `cargo test`, the seam showed. Now ANY name declared at both stages pairs:
  the `pre-commit … block` side earns per-commit stamps, and the same-named
  `pre-push` declaration is skipped for fully-stamped pushes (`✓ test gated
  at commit instead`), runs for unstamped ones with the same warning the npm
  gate gives, and its dodges land in the bypass ledger under their own name.
  Warn-severity, skipped, or scope-uncovered pairs vouch for nothing,
  exactly as before. The npm push gate keeps its vocabulary; it is now one
  consumer of the machinery instead of its definition.

## v1.6.4 — 2026-08-15

- **The release publishes its own homebrew tap.** The formula bump was the
  one manual step left in a release — copy a version, copy four sha256
  lines, push — done by hand four times in three days, each a transcription
  error waiting for its moment. A new `publish-tap` job reads the published
  release's own SHA256SUMS, rewrites the formula through an assert-heavy
  script (`scripts/bump-tap.py` — wrong-version checksums, missing targets,
  and stale version strings all refuse loudly; `ruby -c` proves the result
  is a formula before anything moves), and pushes to the tap with a deploy
  key that can write to that one repository and nothing else. Idempotent,
  so a resumed release run no-ops. This release exists to prove the loop:
  if you installed it with `brew upgrade`, no human touched the formula.

## v1.6.3 — 2026-08-15

- **A shim newer than its binary is absorbed, not erred.** Shims and binary
  upgrade separately: a refreshed template bakes its full shim set into
  every `git init`, while the binary on PATH can lag releases behind — and
  the day `post-commit` shipped, every machine with an older binary printed
  `unknown hook` at exit 2 on every commit. In hook mode an unknown name is
  a shim passing its own filename, so it now reads as what it is — a
  message from a newer template: warn once per binary version per
  repository (a versioned `$GIT_DIR/amont-skew` marker, removed by
  `uninstall`), name the fix, exit 0. A hook the binary does not know is a
  hook that does not exist yet; fail-open here is the gate's own safe
  direction, and blocking commits over binary age would teach exactly the
  `--no-verify` habit this project exists to unteach. An unknown verb
  typed interactively stays a loud usage error.

## v1.6.2 — 2026-08-14

- **The apply report earns its scrollback.** `amont-fleet fix --apply` used
  to print one `-0 +5` line per repository — eighty-six identical successes
  burying the one FAILED line at equal weight — then spell out each husky
  refusal as its own four-line paragraph, twice. On a terminal, successes
  now collapse into the live `applying n/m` counter and scrollback keeps
  only the exceptional; redirected-hooks refusals group by owner (the cause
  once, the repositories packed onto wrapped lines, the remedy once);
  failures repeat just above the summary — the place the eye lands — with
  the path said once instead of three times; and the final counts lead with
  a verdict glyph (`✓`/`!`/`✗`). Piped and CI output keeps the stable
  line-per-repo stream, and `--json` is untouched.

## v1.6.1 — 2026-08-14

- **The planning pass shows its work.** `amont-fleet fix` and `install`
  follow the scan with a per-repository planning pass — git is asked whether
  each hook path is tracked before anything may be written — and on a fleet
  that was several seconds of dead air between the scan report and the first
  apply line: silence indistinguishable from a hang, one phase after the
  scan bar fixed exactly that. The pass now draws the same in-place status
  line with the one thing the scan cannot have — a denominator:
  `⠹ planning 42/185 · 1.2s  Perso/some/repo`. Same terminal gate, same
  width and escaping guarantees, gone without a trace when the phase ends.

## v1.6.0 — 2026-08-13

- **The fleet sees the bypasses.** `amont-fleet` reads each repository's
  bypass ledger (through the runtime's own parser — the dashboard cannot
  form its own opinion) and shows it: a `BYPASS` column in the overview,
  tinted only when the newest event is recent; a per-script block in the
  repo detail pane; a fleet aggregate in the header and the text report,
  spoken only when non-zero. `scan --json` carries the per-repo objects and
  the fleet totals.

- **A dodged gate is counted.** post-commit always knew when a commit
  arrived without its commit-time gate having run — `--no-verify`, a blocked
  attempt retried with it, a missing tool — and discarded the signal on the
  spot. It now appends one line per dodged script to a local ledger
  (`$GIT_COMMON_DIR/amont-bypasses`, versioned `amont-bypass-v1`), silently,
  and `amont list` reports the tally as "unverified commits" (with a
  `bypasses` object in `--json`). Local-only, never pushed, no telemetry;
  `amont.recordBypasses false` opts out, `amont uninstall` erases it. An
  ungated repository pays zero extra git spawns — pinned by a budget test.

- **The hooks show their work.** While the concurrent stage runs, an
  interactive terminal now gets a live region under the finished blocks:
  one line per running check — braille spinner, name, elapsed seconds —
  repainted ten times a second, shrinking as checks finish, erased without
  a trace when the stage ends. Pre-push gets the same treatment, so a long
  `cargo test` is a ticking clock instead of a frozen prompt. Std-only, on
  stderr, strictly TTY-gated (pipes, redirects, `TERM=dumb`, and CI logs
  never see a control code); captured tools get `FORCE_COLOR`/
  `CLICOLOR_FORCE`/`CARGO_TERM_COLOR` so their blocks keep their colors.
  `amont.progress false` turns it off with the rest of the machinery.

- **One check, one block.** Twenty concurrent pre-commit checks used to
  print straight to the shared terminal from their own threads, shuffling
  two failing linters' lines together — the dispatcher's roll-up existed
  partly to apologise for it. Every check now writes into its own buffer
  (its helper lines and its tools' captured stdout/stderr alike) and lands
  on the terminal as one contiguous block when it finishes, in completion
  order. `amont.progress false` restores raw streaming. Two small side
  effects: ban-terms' header moved from stderr to stdout with the rest of
  its report, and a captured tool sees a pipe instead of a terminal (the
  live display in the next change re-enables tool colors where it matters).

- **A declared check's scope can name files, not only extensions.**
  `pre-commit lockcheck package.json block ./check-lock.sh` finally parses:
  bare tokens in the scope column are exact filenames, basename-matched (so
  `not-package.json` cannot counterfeit them), mixing freely with `*.<ext>`.
  Directories stay out; the grammar has no globs to mis-guess. The `files`
  marker, `$AMONT_FILES`, the push-gate coverage rule and the dashboard's
  "fires when" column all understand the new tokens.
- **The manifest stopped being a process global.** `externals()` and
  `tool_pins()` were `OnceLock`s keyed on the working directory at first
  call — safe in a hook, which handles one repository and exits, and a
  documented trap for anything that walks many. They are now one owned
  `Manifest`, parsed and trust-gated once by each entrypoint with the
  repository named explicitly, and lent down through `Ctx` exactly like the
  push refs. The `pub(crate)` quarantine and its warning comments retire
  with the trap; behavior is unchanged.

- **`pre-push-pull-rebase` stopped testing ghosts, and learned to stand
  down.** A successful auto-rebase used to fall through to the test suite —
  which then judged packages selected from the pre-rebase oids git handed the
  hook, at a HEAD those oids no longer describe, before the server refused
  the stale objects anyway. A successful sync now stops the push immediately
  and asks for a second one. And `amont.autoRebase false` turns the check
  into a pure advisor: no network round-trips on the push path, no rebase you
  did not type — a behind branch stops the push with the command to run.
- **`amont.conf` can pin tool versions.** `tool ruff 0.6.` checks — once per
  hook run, at both stages — that `ruff --version`'s first line contains the
  substring, and warns naming both sides when it does not (or when the tool
  will not run at all). Warn-only, always: skew never blocks a commit, it
  just stops masquerading as a flaky hook. Pins are trust-gated like every
  declaration — verifying one executes a program the repository named — and
  a malformed pin nags like any other broken line.

- **An editor save that lands while the checks run is no longer destroyed.**
  The index-fidelity restore used to write the held (pre-commit) bytes over
  whatever was on disk — including a save you made mid-check, silently. The
  restore now compares each held file against what its own checkout put
  there: a file that changed mid-run is kept, and the held version is parked
  in `$GIT_DIR/amont-preserved/` with a printed pointer. With `amont.fix` on
  the guard stands down — a repo-wide fixer rewrites held files as its job,
  and that opt-in's contract ("the tree returns to your unstaged version")
  holds unchanged. The hold's checkout is also scoped to exactly the held
  paths (`:(literal)` — a file named `*.rs` is a name, not a glob), so a
  dirty commit costs a walk of the changed files, not the whole tree — and
  file watchers stop seeing untouched files flap.

- **A git failure while listing staged files is announced, not read as
  "nothing staged".** The stage still proceeds — its plumbing must never
  block a commit — but it says it judged an empty, unverified set. Third
  member of the `repo_hooks` / push-gates bug family, closed the same way.
- **The suite now tests its own claims.** kube-linter and kubeconform —
  blocking checks that had never executed their tools in any test
  environment — run for real in CI on both platforms (pinned installs;
  kustomize rides along), with block-and-pass cases each. The gate stamp's
  linked-worktree and `git commit -a` behaviors, previously comments, are
  pinned by tests — both claims held. And the Ctrl-C restore test is
  marker-driven instead of guessing with a 300ms sleep that flaked under
  load twice in one day.

- **Every command a check spawns now runs under a wall-clock budget.**
  `amont.timeout` (seconds; default 600, `0` disables). One hung tool — a
  linter deadlocked on a lock file, a plugin doing network I/O — used to
  block the commit FOREVER, inside the index-fidelity hold, with your
  unstaged changes parked out of the tree; the learned response to that is
  `--no-verify`, permanently. At the deadline the command is killed and the
  check fails, loudly, naming the config key. The kill reaches the direct
  child; a detached grandchild may survive, orphaned, but the commit is no
  longer hostage to it.
- **The commit path spawns half the subprocesses, and a test now guards the
  number.** The staged file list and the repo root are read from git once
  per stage and lent to every check (the `PushRefs`/`Overrides` pattern,
  applied to the two hottest questions), and `usual-name` stopped running
  `git shortlog --all` — a full history walk — on every commit: an identity
  seen once is memoized in `amont.knownIdentity` (local; removed by
  uninstall). A PATH-shimmed git that counts its own invocations pins a
  one-file commit to a spawn budget, so the o(checks) regression class the
  repo's founding argument is about can no longer land silently.

- **The gate-stamp evidence chain is now adversarially tested**: a
  hand-written wrong-format marker stamps nothing, a foreign note in our
  notes ref is not a stamp, and a BLOCKED commit attempt cannot vouch for a
  `--no-verify` retry of the same tree (pinned end to end through real
  hooks).

- **A declared check is now a real check API, not a cron line.** The command
  runs through the same program resolution built-ins use (so `npx` works on
  Windows, where a bare spawn cannot start a `.cmd` and the check silently
  never ran), and it receives the file list its scope matched: `$AMONT_FILES`
  always (newline-separated, the exact set the gate judged), and appended to
  the argv when the command carries the new `files` marker —
  `pre-commit shellcheck *.sh block files shellcheck` finally does what it
  looks like it does. With `files`, an empty matched set runs nothing instead
  of handing a linter an empty argv. The docs now also state the `amont.fix`
  cliff in bold: a `fix`-declared check does not run AT ALL for members who
  have not set `amont.fix`.
- **The CLI meets the standard its refusals set.** `--help` and `--version`
  are inert in any position and answered with exit 0 — `amont install --help`
  used to RUN THE INSTALLER, and there was no `--version` at all in a binary
  shipped through six channels. Every verb now rejects a flag it does not
  know as a usage error naming it — `amont trust --revok` used to fall
  through the `--revoke` test and grant trust with no prompt. `amont --help`
  finally describes each verb instead of listing nine syntax lines, and
  `amont-fleet` answers `--help`/`--version` with exit 0 too. The shim's
  binary-not-found message now names the reinstall route for each install
  channel instead of a `make install` only contributors can run (the shim
  text changed, so the fleet will show installed repos as drifted until
  `amont-fleet fix --apply` re-bakes them).

- **Messages git itself writes now pass `commit-msg` unjudged.** `git merge`
  invokes the hook (githooks(5)), and "Merge branch '…'", `Revert "…"`,
  `Reapply "…"` and the autosquash shapes `fixup!`/`squash!`/`amend!` all
  carry no conventional type by design — the hook blocked the porcelain that
  produced them, and the workaround it trained was `--no-verify`, which turns
  off everything else too. Exact prefixes only: "Merges: cleanup" and "fixup
  the parser" are still judged.

- **The docs stopped denying `--no-verify`.** Four pages (and the generated
  AGENTS.md block) claimed commit-msg "cannot be bypassed with --no-verify" —
  githooks(5) says the opposite, and the pages inverted prepare-commit-msg,
  the hook the flag genuinely does not skip. Corrected everywhere; the
  "adjustable in itself" argument now stands on the true leg (`hook.skip`
  and `amont.severity` really cannot reach it).

- **The push gates stopped reporting green when git itself fails.**
  `run-tests-js` and `cargo-test` returned `Passed` when `rev-parse` or
  `ls-files` failed — silently, nothing run, nothing said. They now report
  `Unavailable` with a "git would not answer — the gate did NOT run" line:
  loud, and non-blocking, the same split `init` got in v1.5.1.

- **`defines_script` reads the top-level `"scripts"` object, not the first
  `"scripts"` substring.** `{"files":["scripts"],"dependencies":{"test":…}}`
  used to hand the brace-matcher the dependencies object — a dependency named
  `test` answered as a script (blocking the push) while the real scripts
  object was never read. The scan now tracks depth and requires a real
  top-level key. Also: the `gated_at_commit` rustdoc example is now a
  manifest line the parser accepts, and ban-terms' most-printed line learned
  to spell "were".

- **A fifth hook, `post-commit`, closes the `--no-verify` hole in commit-time
  gating.** Moving a gate entry to commit time (v1.5.0) skipped the push-time
  script on the strength of a declaration — a promise on paper. A commit made
  with `git commit --no-verify`, from a client that runs no hooks (libgit2
  IDEs), or on a machine without amont was never judged by the moved check,
  and the push gate waved it through with a green "gated at commit instead"
  line anyway.

  Now the event is recorded, not assumed: when the moved check runs at
  commit time, `post-commit` — which `--no-verify` does NOT skip — stamps the
  commit in a local notes ref (`refs/notes/amont-gate`; never pushed,
  invisible to `git log`, GC'd with its commits, removed by `amont
  uninstall`). The push gate skips a script only when every pushed commit in
  the declaration's scope carries its stamp; an unstamped commit brings the
  gate back with a line saying why. Every failure mode points the same
  direction — no marker, a rewritten hash, a merge or cherry-pick (which run
  no `post-commit`) — all mean "no stamp", and a missing stamp only costs a
  redundant run, never a skipped check. Moving a gate entry earlier now
  trades latency, never safety.

  Installing the fifth shim needs one `amont install` (or the next
  `npm install` via `prepare`, or `amont-fleet fix --apply`) per repository;
  until then pushes simply stop trusting commit-time gating and run the gate,
  announcing it. **Upgrade `amont-fleet` together with `amont`**: a fleet
  binary older than this release reads the new `post-commit` shim as a
  retired stale file and removes it.

## v1.5.1 — 2026-08-10

- **The push gate only defers to a commit check that covers the push.** Moving
  a gate entry to commit time (v1.5.0) skipped the push-time script whenever a
  matching `pre-commit` declaration existed — on its name alone. Four ways
  that let a push report a green gate having run nothing are closed: a `warn`
  declaration (or one downgraded by `amont.severity.*`) no longer stands in
  for a blocking push check; a push whose JS changes fall even partly outside
  the declaration's scope runs the full gate for that ref; a monorepo
  sub-package's gate is never skipped on the root declaration's account; and
  the `✓ … gated at commit instead` line is only printed when the skip is
  actually applied. The one gap that cannot be closed from push time —
  `git commit --no-verify` — is now stated plainly in the docs instead of
  being implied away.

- **A deliberate `core.hooksPath` is serviced again, end to end.** The
  husky-refusal work (v1.5.0/v1.5.1) over-reached in four places, each now
  fixed: stale leftover shims in `.git/hooks` no longer mark a repository
  hostile when our shims also sit at the redirect destination (amont is
  running there — the leftovers are history, not a takeover, and the stranded
  case's message now offers `amont uninstall` alongside unsetting the
  redirect); `amont-fleet fix --apply` no longer refuses at apply time the
  benign-redirect plans it had just previewed; a repair no longer skips
  restoring a missing or drifted dispatcher in an npm-managed repository — it
  restores it into the repository's own `node_modules` bake instead of either
  hijacking or ignoring it; and a husky repository that never ran amont is
  filed as unmanaged (silence) under repair instead of being printed with a
  `git config --unset core.hooksPath` remedy that would disable the hooks it
  intends.

- **`amont init` is silent only where git itself says "not a git repository".**
  Every other git failure — dubious ownership in a container bind mount, an
  unreadable `.git/config`, a corrupt gitfile — used to take the same silent
  exit 0, so `npm install` logged success while no hooks were written and
  commits from that environment ran no checks. Those now fail loudly with
  git's own reason; `install` does the same, and `uninstall` stays forgiving
  (loud, but still able to finish its cleanup).

- **`amont-fleet fix` no longer offers to undo an npm install.** A repository
  that carries `amont` as a dev dependency has its binary baked inside
  `node_modules`, by `amont init`, from its own `prepare` script — deliberate,
  and the whole point of that route. The fleet read the path as `stale`
  ("points somewhere other than the binary we install", which is literally
  true) and planned to rewrite all four shims.

  On the machine that installed amont normally that is only churn: the fleet
  re-bakes one way, the next `npm install` the other, forever. On a
  teammate's machine it is a break — the npm route exists precisely so nothing
  has to be installed first, so `~/.local/bin/amont` is the one path that is
  not there, and a fleet-wide repair would leave those repositories with shims
  resolving nothing.

  There is now a `self_managed` bake state, reported as `npm` in the dashboard,
  and repair leaves it alone. Activation is unaffected: turning hooks on in a
  repository still writes the first shims. Nothing else changes state — across
  a 163-repository sweep, every entry that had been reading `stale` was one of
  these.

- A comment in `install::init` claimed that using `absolute()` rather than
  `canonicalize()` kept the baked path off pnpm's versioned store directory.
  It does not, and never did: the JS wrapper resolves the binary through
  `require.resolve` before this code runs. It is harmless — `prepare` re-bakes
  on every install, and the shim falls through to `~/.local/bin` and then
  `PATH`, failing loudly rather than skipping a check — but the comment said
  otherwise, which is worse than saying nothing.

- **The npm wrapper tries the next binary when a spawn fails.** With a package
  manager that ignores the `libc` field — yarn classic, or the wrapper's own
  suggested `npm install --force` — both linux-x64 packages get installed, and
  on a musl host the glibc build was picked because it merely *existed*, then
  failed at exec on the missing loader, taking every hook with it while the
  right binary sat installed one candidate over. The wrapper now loops over
  spawns rather than paths: only a spawn-level failure falls through, a real
  exit code is forwarded as before (a binary that ran has answered), and the
  no-candidate message names what it tried.

## v1.5.0 — 2026-08-10

- **A gate entry can be moved to commit time.** `typecheck` sits in
  `pre-push-run-tests-js`'s gate because nothing checks it sooner, and for
  some repositories that is too late: a type error is cheapest to hear about
  at the commit that caused it, not an hour later at push. Declare it in
  `amont.conf` under the name of the script —
  `pre-commit  typecheck  *.ts,*.tsx  block  npm run typecheck` — and the push
  gate drops it, saying `✓ typecheck gated at commit instead`. The same
  argument already keeps `lint` out of that gate, so this is that rule made
  available rather than a new one, and it is not `typecheck`-specific.

  Only a declaration that **would actually run** counts: an untrusted
  manifest, an unusable line, a `hook.skip`, or a declaration on the wrong
  stage all leave the push gate exactly as it was. The failure that shapes
  the test suite is the one where a repository declares `pre-commit
  typecheck`, is never trusted, and has types checked at neither end while
  both ends report green.

## v1.4.1 — 2026-08-07

- **The npm packages v1.4.0 promised.** That release published to GitHub and
  crates.io and then failed one step short of npm, in its own verification:
  `tar tzf … | grep -q` looks harmless, but `grep -q` exits at the first
  match and closes the pipe, tar takes EPIPE, and under `set -o pipefail`
  that is a failed step — reported, unhelpfully, as `tar: stdout: write
  error`. BSD tar tolerates the closed pipe and GNU tar does not, so it
  passed on a Mac and failed on the ubuntu runner. Nothing was published, so
  npm starts cleanly at this version; `^1.4.0` resolves to it.

- `prepare` also runs on `npm ci --omit=dev` — the usual second stage of a
  Dockerfile — where a **dev** dependency is by definition absent, so the
  command does not exist and the install fails with it. The npm section now
  says to write `"prepare": "amont init || true"` where a project installs
  that way, and says where not to: a repository with no production-install
  path keeps the bare form, so a hook it may not overwrite stays loud rather
  than swallowed.

## v1.4.0 — 2026-08-07

- **A repository whose hooks another tool owns is now refused, by name.**
  `git rev-parse --git-path hooks` honours `core.hooksPath`, so in a
  repository running husky it answers `.husky/_` — inside the repository,
  plausible, and wrong. `install` baked four shims there, husky's own
  `prepare` regenerated the directory on the next `npm install`, and the
  repository went back to running nothing. Eleven repositories on the
  author's machine were in that state; the fleet called them "drifted", and
  a direct push to a protected branch went through unchallenged for as long
  as it lasted. Both `install` and `amont-fleet` now say what happened and
  what to type, and `--force` does not move it. This is not a blanket
  objection to `core.hooksPath`: a repository deliberately keeping its hooks
  in `tooling/hooks` is installed into exactly as before. The refusal needs
  evidence — a destination belonging to a manager that regenerates it, or
  our shims already sitting in the repository's own hooks directory.
  `uninstall` deliberately does not refuse, since it has to reach shims
  earlier versions put there.

- **`npm i -D amont` + `"prepare": "amont init"`.** For a JavaScript project
  the binary can now travel with the repository rather than with the
  machine, so a teammate who clones it and runs `npm install` gets the hooks
  with no install step of their own. Six prebuilt platform packages are
  declared as `optionalDependencies` with `os`/`cpu`/`libc`, and there is no
  `postinstall` — this survives `npm ci --ignore-scripts`, an offline cache
  and a pull-through registry. The binaries are the ones this release
  already publishes and checksums.

- **A new verb, `amont init`**, is what that `prepare` calls: it wires up one
  repository and does nothing else. `install` could not serve — it copies a
  binary into `~/.local/bin`, populates the XDG template directory, and
  prompts through `/dev/tty`, which in a terminal would hang `npm install`
  on a question about a manifest nobody has read. `init` never prompts,
  writes nothing outside the repository, and exits 0 in silence where there
  is no `.git`, because `npm install` legitimately runs from a tarball and
  inside a Docker build.

- A refusal that had never rendered. `Refusal::explain` was sanitized as one
  assembled string, which escapes `\n`, so `TrackedUnknown` printed its
  `git config --add safe.directory` remedy as a literal `\x0a` — the one
  refusal whose entire purpose is telling you what to type.

## v1.3.1 — 2026-08-07

- `amont-fleet` now shows the walk while it walks. `scan`, `fix`, `install`
  and `uninstall` all begin with the same pass over every repository under
  the root; it announced itself once and then went quiet for the whole seven
  seconds, which from the outside is indistinguishable from a hang. There is
  now a live line: the clock, how many directories and repositories have been
  counted, and the path being looked at right now — the last being the one
  that matters when a scan stalls, since a frozen count says something is
  slow and only the path says what. It erases itself before the report
  prints, and it appears only when stderr is a terminal, so piped, redirected
  and CI runs emit exactly the bytes they did before.

## v1.3.0 — 2026-08-04

- The branch contract is now knowable BEFORE the branch exists, three ways.
  `amont list --json` carries `branch_style` (shape, pattern, prefixes)
  beside `commit_style`; the AGENTS.md block renders the same contract so a
  coding agent reads it before its first `git checkout -b`; and a new
  twenty-first check, `pre-commit-branch-pattern`, says at the FIRST commit
  what pre-push would refuse at the last - with the `git branch -m` fix,
  while renaming costs nothing. A warning, never a block, and quiet on a
  detached head, in a remoteless repository, and on any branch a remote
  already has. All three render from the same `BRANCH_PREFIXES` table the
  push check enforces: there is no second copy to drift. Re-run
  `amont agents-md` to refresh committed blocks.

## v1.2.1 — 2026-08-04

- `amont-fleet` says what it is doing while it does it. The scan announces
  itself the moment it starts (on stderr, only when a person is watching),
  and `install`/`fix --apply` print each repository's line as it is
  applied instead of holding every line until the end - a fleet-sized run
  used to be silent for its whole duration, which read as a hang.

## v1.2.0 — 2026-08-04

- The committed manifest is now **`amont.conf`**, undotted. A file whose
  whole story is "review me before you trust me" should not be hidden by
  the shell's dotfile convention. If you created a `.amont.conf` under
  v1.1.0, rename it — the trust record is keyed on content, so an
  already-trusted manifest stays trusted under its new name.
- The AGENTS.md block written by `amont agents-md` now warns coding agents
  that `git commit` and `git push` run their checks first and can
  legitimately take minutes — pre-commit can mean clippy building a
  workspace, pre-push a test suite — so a shell tool's default two-minute
  timeout kills the command mid-check and reads its own impatience as
  failure. Re-run `amont agents-md` to refresh the block.
- `amont list | head` no longer panics with a backtrace when the pipe
  closes early: both binaries restore SIGPIPE's default disposition and
  die quietly, like every other Unix filter.

## v1.1.0 — 2026-08-04

**The project is now amont** — French for upstream: catch it *en amont*,
before it flows downstream. The old name, githooks, lost every search it
entered to the githooks(5) man page, git's own documentation and half a
dozen namesakes.

This is a clean rename, deliberately without a compatibility layer:

- Binaries: `amont` and `amont-fleet`; crates `amont`, `amont-runtime`,
  `amont-fleet` on crates.io. The `githooks` crates stay at 1.0.2 and get
  no further releases.
- Config keys: `amont.severity.*`, `amont.commit.*`, `amont.testPushedTree`,
  `amont.trusted`. Old `githooks.*` keys are not read — re-state what you
  had tuned. `hook.skip` is unchanged.
- The committed manifest is `.amont.conf` (rename yours, then re-run
  `amont trust` — the record moved with the key). The `agents-md` span
  markers are `<!-- amont:start/end -->`.
- Installer env vars: `AMONT_BIN_DIR`, `AMONT_VERSION`. The runtime
  override `GIT_HOOKS_BIN` keeps its name.
- Installed shims from the githooks era resolve the old binary, not the
  new one: re-run `amont install` per repo, or `amont-fleet fix --apply`
  across a tree.

Also in this release:

- The README opens with the argument instead of an essay, states outright
  that the binary makes no network calls, and finally *shows* the fleet
  dashboard — `docs/assets/fleet-demo.sh` rebuilds the recording against a
  synthetic fleet, real binaries throughout.
- A test now ties the "twenty checks" prose on every user-facing page to
  `registry::CHECKS`, so the twenty-first check cannot ship with the pages
  quietly understating the count.
- Questions and ideas have a home: GitHub Discussions is on, and the issue
  templates point there.

## v1.0.2 — 2026-08-03

These releases shipped under the project's original name, githooks; the
entries keep it, because they describe what was actually released.

- `cargo install githooks` and the Homebrew tap
  (`brew install fredericrous/tap/githooks`) are live and documented.
- `githooks install` no longer copies a binary a package manager owns. A
  brew-, cargo- or distro-installed binary is baked where `PATH` exposes it
  and copied nowhere, so `brew upgrade` now reaches every repository instead
  of refreshing one file while the shims stay pointed at a frozen copy. A
  build directory on `PATH` is still copied — `cargo clean` makes it the one
  path guaranteed not to be there tomorrow.
- `githooks install` now warns when an unbaked-template setup
  (`init.templateDir` pointing at a checkout) is combined with a custom
  `$GITHOOKS_BIN_DIR`: the shims would look in `~/.local/bin` and the binary
  went elsewhere. Install names both paths and the two ways out.
- The release workflow no longer polls the crates.io index that cargo
  already waits on — the rate-limited poll could fail a publish that had
  succeeded.

## v1.0.1 — 2026-08-03

- Publishing to crates.io happens from the tag, in CI, in dependency order,
  with the credential held by the repository.
- Windows has a first-class install path: `install.ps1`, exercised in CI on
  a real Windows runner against a real published release.
- The documentation became a published book, and the repository grew its
  community files: issue templates, a PR template, a code of conduct, and a
  security policy.

## v1.0.0 — 2026-08-03

The first Rust release, ending the zsh era.

- Twenty built-in checks across four git hooks, in one std-only binary —
  commit-message conventions, merge-conflict markers, per-language linters
  and formatters, branch rules, test gates — each inert until the repository
  carries the files its tool keys on.
- The trust model: a repository declares its own checks in a committed
  `.githooks.conf`, and a clone's declarations are inert until reviewed and
  accepted with `githooks trust`, keyed on content rather than path.
- `githooks-fleet`: bulk install, fleet report, fix planning with a
  dry-run/`--apply` split, and the TUI dashboard.
- `hook.skip` and `githooks.severity` with exact matching — and every
  skipped check announced on every commit.
- An installer that verifies its download against published checksums, and
  an uninstall that removes exactly the four shims it wrote.
- v1.0.0 followed a full security review; every finding landed with a
  committed reproduction.
