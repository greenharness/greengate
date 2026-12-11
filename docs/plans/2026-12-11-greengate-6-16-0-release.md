---
status: done
branch: prog/host-slot-admission/t42-release-slot-run-detach
repos: [greengate]
adrs: []
ticket: greengate:host-slot-admission/t42-release-slot-run-detach
plan-id: p-01M9JHR92ZYYZV4EM8EX9N18VB
---
# Greengate 6.16.0 release

## Review panel

📄 Full reviews: [`2026-12-11-greengate-6-16-0-release.reviews.md`](2026-12-11-greengate-6-16-0-release.reviews.md)

👉 **Decide:** none — approve if a release of `origin/main` as 6.16.0, tagged after 6.15.2's Release run ends, is what t42 asks.
📍 greengate · 4 phases · 2 PRs · 1 release · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** Phase 2 gates read from commands, on a named merge sha; brew update, PATH check and a UTC install time; the live check polls its log.
**Verdicts:** round 1, 4 approve-with-changes; round 2, 4 approve; codex approve-with-changes; 5 carried; words 770 → 931 (×1.21); remove 0, merge 0.

## Picture

none: a version bump and its release notes, no mechanism changes.

## Goal

`greengate slot run --detach` and the `why` key on `slot run` timeout rows merged in #684 after v6.15.1 and are in no release: v6.15.2 was tagged on its pull request's head, which does not contain #684. This plan releases them as greengate 6.16.0 (a minor: a new flag), installs that version on this machine, and live-checks the flag, so that the recount ticket t41 has an install time to count from.

## Non-goals

- No code change: the release carries `origin/main` as it is.
- No change to v6.15.2, its `CHANGELOG.md` section or its Release run; 6.16.0 is tagged only after that run has concluded.
- No edit to t41 or to the map: the driver folds the install time into t41 from this ticket's Resolution.
- No relais or greenbelay release.

## Code review

- greengate: none — the diff is the version strings in `Cargo.toml` and `greenharness.toml`, the lockfile cargo rewrites from them, one `CHANGELOG.md` section collected from a fragment, and a ticket's Resolution; the release workflow's guard job checks the three version files against the tag

## Behaviour

- `Cargo.toml` (`[workspace.package] version` and the three `version =` beside a `path =` dependency), `Cargo.lock` and `greenharness.toml` (`[extension] version`) read 6.16.0.
- `CHANGELOG.md` has a `## v6.16.0` section holding the text of `changes/slot-run-detach.md`, written by `amont changelog collect 6.16.0`; the fragment is deleted and `## Unreleased` is empty.
- Tag `v6.16.0` is on the merge commit of this branch's first pull request. Its Release run concludes `success`; the GitHub release has its assets; crates.io carries `greenharness-slots`, `greenharness-quiet`, `greengate-runtime` and `greengate` 6.16.0; npm carries `@greenharness/greengate` 6.16.0; the Homebrew tap's formula names 6.16.0.
- On this machine `greengate --version` prints `greengate 6.16.0`, and `greengate slot run --detach -- sleep 1` prints a log path whose file ends `slot run exited 0`.

## Phases

- [x] Phase 1 — bump (the lockfile rewritten by `cargo update -w --offline`, never by hand) and collect, one commit `chore(release): 6.16.0`, first pull request, merged on green: `Cargo.toml`, `Cargo.lock`, `greenharness.toml`, `CHANGELOG.md`, `changes/slot-run-detach.md`
- [x] Phase 2 — once three things hold, each read and none taken on another session's word: v6.15.2's Release run has a `conclusion` (`gh run list --workflow release.yaml`), the CI runs on this pull request's merge commit have concluded `success` (the release guard waits for their evidence and refuses without it), and that commit contains #684 (`git merge-base --is-ancestor 73a9e6fb <merge sha>`). Then tag that merge sha, named explicitly so a later commit on main changes nothing, as `v6.16.0`, push it with `amont land --tag v6.16.0` from a clean worktree at that commit, read the Release run's `conclusion`, and check each published artifact; the results are recorded in `docs/plans/2026-12-11-greengate-6-16-0-release.md`
- [x] Phase 3 — `brew update`, `brew info fredericrous/tap/greengate` names 6.16.0, `brew upgrade fredericrous/tap/greengate`, `command -v greengate` resolves under the brew prefix, `greengate --version`, and the live check. A version other than 6.16.0 stops the phase with the observed version recorded and no install time. The install time is `date -u +%Y-%m-%dT%H:%M:%SZ` taken right after the upgrade that `--version` confirms. All recorded in `docs/plans/2026-12-11-greengate-6-16-0-release.md`
- [x] Phase 4 — the ticket's Resolution with `status = "closed"` and its `gist:` line, and this plan `done`, second pull request (docs only), merged on green: `docs/programmes/host-slot-admission/t42-release-slot-run-detach.md`

## Decision log

- 2026-12-11 — Two pull requests, because the tag goes on the merge commit of the bump (as v6.15.0 and v6.15.1 did) and the Resolution needs the install time, which exists only after the tag's Release run.
- 2026-12-11 — The version is 6.16.0, because `origin/main` reads 6.15.2, `git ls-remote --tags origin v6.16.0` is empty, and `greenbelay board --repo greengate --fetch` shows no other branch that bumps the version files; the one live release session (6.15.2, follow-ups f81) was told and asked 6.16.0 to wait for its Release run.
- 2026-12-11 — A failed Release run is not repaired by moving the tag: a partial release is resumed by re-running its failed jobs, and a guard refusal or a wrong artifact is fixed in the next version, 6.16.1.
- 2026-12-11 — t41 is not edited here although this ticket's "Answer looks like" names it, because the driver forbids a ticket session to touch another ticket; the install time goes in this ticket's Resolution and report.
- 2026-12-11 — The branch opens with `chore(adr): refresh the fleet pack` (`.adr/packs/decisions.pack`, `adr/HEADS.md`, both generated), because the vendored decisions pack was behind its source and the worktree-task start step refreshes it on the task's branch.
- 2026-12-11 — `publish to npm` was re-run five times and not replaced by a 6.16.1, because each failure was a Sigstore 500 on a package not yet published (or one npm had accepted but did not list yet), and each re-run published more; the workflow's "release the next patch version" message covers a 409 on an absent package, which never occurred.
- 2026-12-11 — The task worktree was recreated on this branch after the merge: another session's sweep had removed it as merged and released.

## Verification

- Phase 1: `grep -c 'version = "6\.16\.0"' Cargo.toml` → 4; `grep -c '^version = "6\.16\.0"' greenharness.toml` → 1; `grep -n '6\.15\.2' Cargo.toml Cargo.lock greenharness.toml` → empty; `grep -n '^## ' CHANGELOG.md` → `## v6.16.0` directly under `## Unreleased`; `ls changes` → no `slot-run-detach.md`; `cargo metadata --locked --format-version 1` exits 0 → observed 2026-12-11 on 69fa1188: 4; 1; the `6\.15\.2` grep printed nothing (exit 1); headings `## Unreleased`, `## v6.16.0`, `## v6.15.2` at lines 9, 11, 15; `changes/` holds only `.gitkeep`; `cargo metadata` exit 0; the commit's pre-commit gate printed `27 check(s) passed`
- Phase 2: `git ls-remote --tags origin v6.16.0` → the merge commit's sha; `gh run view <id> --json conclusion` → `success`; `gh release view v6.16.0 --json assets` → the tarballs of each target; crates.io's API for each of the four crates → 6.16.0; `npm view @greenharness/greengate@6.16.0 version` → 6.16.0; the registry reads retried for up to 5 min, a timeout meaning not yet published → observed 2026-12-11: the tag reads `63e63e979b20a2b8a7aa94b32ff72534ae415a9a`; run 48789419842 `success` on attempt 6 (five `publish to npm` attempts met a Sigstore 500, see the Decision log); 14 assets (six targets under both names, `greenharness.toml`, `SHA256SUMS`); crates.io answers 200 for 6.16.0 of all five published crates (`greengate-fleet` too); the six npm platform packages read 6.16.0 and the root's publish printed `+ @greenharness/greengate@6.16.0`
- Phase 3: `greengate --version` → `greengate 6.16.0`; `log=$(greengate slot run --detach -- sleep 1 2>/dev/null)` → exit 0 and `$log` one line, a path; `tail -n 1 "$log"` polled for up to 10 s (the child outlives the command) → `slot run exited 0` → observed 2026-12-11T13:16:57Z: `brew info` named 6.16.0, `command -v greengate` is `/usr/local/bin/greengate` under prefix `/usr/local`, `greengate 6.16.0`; the detached run, run as `log=$(greengate slot run --detach -- sleep 1 2>slot-run.err)` (stderr kept, as the tui reviewer asked: it held the `detached, pid 6333; follow: tail -f …` hint), exited 0, its log `/tmp/greenharness-slots-501/detached/1796995024-6308.log` ends `slot run exited 0`
- Phase 4: `relais programme check docs/programmes/host-slot-admission` → exit 0 → observed 2026-12-11 on 5a17eb35 (the ticket closed): exit 0, one warning printed, `map.md:1: warning: map has no status` (the map is a legacy one with no front matter)

## Implementation review

- implementation-review (opus), Phase 1 push (#686): approve-with-changes; fixed: Phase 1 ticked with its observed results; fixed: a Decision-log line for the pack refresh (54k, 34 s).
- implementation-review (opus), closing push: approve-with-changes; fixed: Phase 4's observed result recorded; fixed: Phase 3 names the command run (46k, 30 s).
- deliberate: Phase 4 is ticked in the pull request's last commit, before its merge; merge-when-green merges it only on green checks.

## Outcome

greengate 6.16.0 is released on every channel and installed on this machine since 2026-12-11 14:16 +0100; the live check of `slot run --detach` passed. Not done here: t41's Question still lacks the install time, which the driver writes. Surprise: Sigstore's transparency log answered 500 to five of six npm job attempts, and the workflow words that as an unrecoverable 409.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix,codex body-sha=07d1afb602e7 -->
