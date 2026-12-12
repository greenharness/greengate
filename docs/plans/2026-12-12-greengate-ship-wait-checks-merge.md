---
status: active
branch: feat/ship-verb
repos: [greengate]
adrs: [ADR-0001]
plan-id: p-01M9MSTT8K5DEJRZ3DNC9G6D1B
---
# greengate ship: wait for checks, merge, fast-forward the live checkout

## Review panel

📄 Full reviews: [2026-12-12-greengate-ship-wait-checks-merge.reviews.md](2026-12-12-greengate-ship-wait-checks-merge.reviews.md)
Round 1 ran on the renamed body, all six seats (architect, backend, lang:rust, po, tui, unix), each approve-with-changes. Accepted findings are applied in the body. Round 2 is backend's delta on the revised body: approve-with-changes, 5 medium or low findings, carried into implementation as the body rule requires. Carried: a concurrent `ship` on one PR (a losing merge PUT re-reads the PR first), a PR closed unmerged (exit 12), the `backend` profile on Code review, the docs-only test only when step 2 is built, and the exit 11/13 split for failed rounds (applied as 11 before the merge request, 13 after it). Also carried: forge split of the 1,270 merges, and Windows process-tree termination (non-goal, flagged for the PR's platform review).
👉 **Decide:** none — approved by the person; implementation starts now.
📍 greengate · 3 phases · 1 PR · next: Phase 1, the `ship` verb.

## Picture

```
 today (agent, by hand)            after this plan
 ----------------------            ---------------
 gh pr checks  x6 polls            greengate ship <pr>
 read result                         |
 gh pr merge                         +-> poll to deadline
 git fetch / ff live checkout        +-> decide (pure code)
 (4+ steps, prose rules)             +-> merge, pinned to sha
                                     +-> verify landed
 red check: agent diagnoses          +-> ff live checkout
                                     |
                                     `-- red: print check, stop
```

A PR used to cost the agent four or more hand steps and many polls; after this plan one `greengate ship` call waits, decides, merges, verifies and fast-forwards, and stops on a red check for the agent to diagnose.

## Context

Candidate 1 of /tmp/detaudit/ranked.md. Agents merged PRs by hand 1,270 times in 14 days, polled `gh pr checks` 1,047 times, and spent about 9,700 calls waiting for CI. The totals are not split by forge yet; that split is the first step below. The `merge-when-green` skill is ~130 lines of prose for a fixed procedure, and advisory prose on mechanical steps is followed at 6-18%. A verb does the whole procedure; the agent keeps the PR text and the diagnosis of a red check.

The binary is `greengate`: the package in `crates/greengate/Cargo.toml` is `greengate`, and CLAUDE.md, AGENTS.md and the docs all say `greengate agents-md`. ADR-0001 (still marked accepted, naming `amont`) is stale on the binary name; the new ADR records the rename and marks ADR-0001 partially superseded.

## Behaviour

`greengate ship [<pr>] [--wait SECONDS] [--json]`. Run from any worktree of the repo. With no `<pr>`, use the PR of the current branch. The agent runs it as a background task, or passes `--wait` below its Bash tool timeout.

0. Before Phase 1: split the 1,270 hand merges and 1,047 polls by forge from the audit, and record the split in Context. If Forgejo is over half, the Forgejo merge becomes a first-release must-pass rather than a later gate.
1. Identify the PR, its head sha and base. A PR already merged skips to step 7 and prints `already merged #<n> <sha7>; live: …` on stdout, exit 0, so a re-run after exit 13 or an interrupted fast-forward is safe.
2. Docs-only exemption (cut from the first release unless the audit shows docs-only PRs are over 10% of hand merges): no workflow file (`.github/workflows/`, `.forgejo/workflows/`) AND every changed file (read with pagination) under `docs/` or a root `*.md`. Skip polling, print one line naming the exemption; the forge's own mergeable check still applies.
3. Poll the head sha's checks with a deadline (default 3600 s, `--wait` overrides, poll every 15 s). The first stderr line is `waiting on N checks for <sha7>, deadline <HH:MM:SS+offset> (<s>s)` and `next: if this call is cut off, re-run: greengate ship <pr>`. Then one line per state change and a heartbeat line every 60 s, TTY or not. Every child call is bounded (30 s per call); a failed read is a missed round, and 5 consecutive failed rounds end in exit 13 (merge unread) or 11 (nothing merged), never 10. Zero checks reported: read mergeStateStatus first; DIRTY or CONFLICTING is exit 12, UNKNOWN is re-read after about 10 s.
4. Decide in one pure function. All checks pass after per-forge normalization (GitHub `success`, `neutral` and `skipped` pass, queued or running is pending, failure, cancelled, timed out, action required or an unknown value is red or blocks; Forgejo: `skipped` passes; dedupe by context taking the newest status, a terminal status winning only a timestamp tie; ambiguous ordering (missing timestamp, or a tie between non-terminal statuses) blocks the merge as exit 11 naming the context; read `status`, not `state`). Anything red is exit 10: print failing check names and URLs and stop.
5. Merge with a merge commit, never squash, pinned to the judged head sha (GitHub: `gh api --method PUT repos/<o>/<r>/pulls/<n>/merge -f sha=<sha> -f merge_method=merge`, an immediate merge that never enqueues; Forgejo `{"Do":"merge","head_commit_id":"<sha>"}`). A policy rejection is exit 12. Never `--auto`, never `merge_when_checks_succeed`.
6. Verify: the PR reads as merged and its head is the judged sha. A merge by someone else at another head is exit 12; an unreadable outcome is exit 13 and is never retried blindly.
7. Fast-forward the live checkout, ff-only, by merge-when-green step 6. It is left alone when on another branch, with tracked changes, mid merge or rebase, or unable to ff, with `live: left alone (<reason>); run: git -C <path> pull --ff-only`; exit stays 0. An untracked `AGENTS.md` or `CLAUDE.md` that blocks the ff is renamed `<name>.greengate-bak`, the ff retried; on success the backup is removed, on failure it is renamed back so no file is lost; an existing backup name means `live: left alone (stale backup)` and is never overwritten. A signal during step 7 renames any backup back before exit.

Bot mode (homelab, `greengate.ship.mode`) is a later release: the key is reserved, and any value other than unset exits 2 until that release builds it.

**Exit codes:** 0 merged; 10 a check is red; 11 timeout or pending, or ambiguous status order (nothing merged); 12 not mergeable, head moved, policy rejection or foreign merge; 13 outcome unknown; 1 environment or credential failure (no `gh`/`curl`, auth refused, missing cert key, no PR for the branch, Forgejo merge gate off); 2 usage; 130 and 143 interrupted by SIGINT or SIGTERM before any merge request. Every non-zero exit prints `why:` and `next:` lines with the exact command (exit 11 names the pending checks and `--wait`; exit 13 the read-only command; a missing key `git config greengate.ship.client-cert <path>`; 130 and 143 `next: greengate ship <pr>`, safe because step 1 skips a merged PR). With `--json` every exit prints the object, with `status` and `exit` set.

**Streams:** progress and diagnostics go to stderr. Without `--json`, stdout is empty on every non-zero exit; on exit 0 it carries one last line, `merged #<n> <sha7>; live: fast-forwarded to <short>` (or `live: left alone (<reason>)`, reason truncated to fit, or `already merged …` for step 1), no colour, at most 79 columns. The full reason and the `git -C '<path>' pull --ff-only` command (path shell-quoted) are on stderr and in the `live` field of `--json`. With `--json` stdout is one object (`status`, `exit`, `pr`, `sha`, `checks[]`, `live`) and the plain line is not printed. `ship` ignores SIGPIPE so the post-merge steps finish even when stdout is closed; every stdout and stderr write is fallible and EPIPE is swallowed, with the exit code unchanged. SIGINT/SIGTERM during the poll exit 130/143 without merging; once the merge request is sent, a signal is held until step 6 ends (exit 0 if landed, 13 if unread, with a note that a signal arrived). `--wait` must be a non-negative integer, else exit 2; `--wait 0` reads once and exits 11 if pending.

## Phases

1. **Core, forge and wiring.** `crates/greengate-runtime/src/bounded_child.rs` (new: process-group spawn, bounded capture, kill and reap; used by `forge.rs` and `live_ff.rs`), `crates/greengate-runtime/src/forge.rs` (new: `Forge` trait, `gh` and `curl` impls, credentials, JSON via the existing `json_read::parse`, where `None` means exit 13, never "no checks"), `crates/greengate-runtime/src/ship.rs` (new: dedupe, docs-only, mergeable decision, all pure), `crates/greengate-runtime/src/live_ff.rs` (new: live-checkout decision and git shell, with no dependency on `ship.rs` or `forge.rs`, so `land` can reuse it later; signals through the existing `posix_signal.rs`, whose handlers only set a flag), `crates/greengate-runtime/src/lib.rs`, and `crates/greengate/src/main.rs` (`Sub::Ship` at index 25, `SUBCOMMANDS` to `[_; 26]`, usage, switches near `Sub::Land`). `Sub::Ship`, `[_; 26]` and the index mapping land in one commit, and the ordering test (~1956) runs red then green; check the other main.rs tests that iterate `SUBCOMMANDS` (~1843-1877, 2030, 2063). Read `land.rs` and `land_outcomes.rs` for the `Status` shape first.
2. **Tests.** `crates/greengate/tests/it/ship.rs` (new) and `crates/greengate/tests/it/main.rs`, with fake `gh` and `curl` on PATH. Poll interval, per-call bound, heartbeat and failed-round count are test-injectable (an env var read only under test) so the hang tests run in seconds.
3. **Docs, ADR, notes.** A page under `docs/` and `docs/SUMMARY.md` (separating `ship` from `land`), a new ADR under `adr/` recording the verb, shelling out, the `greengate.ship.*` keys, the exit codes and the rename from `amont` (greentopo has no decision for `cli.land-verb`; check it before writing), with ADR-0001's status line set to "partially superseded by" it, a `changes/` entry, the stale "amont" description in `crates/greengate-runtime/Cargo.toml`, and `AGENTS.md` by `greengate agents-md`.

## Design decisions

- **Shell out.** ADR-0001's deps budget forbids an HTTP client: GitHub via `gh`, Forgejo via `curl`.
- **Forge detection:** host parsed from https, scp-style ssh and `.git`-suffixed URLs (unit-tested); `github.com` means `gh`, else the Forgejo v1 API; git config `greengate.ship.forge` overrides.
- **Credentials:** `greengate.ship.client-cert` and `greengate.ship.client-key` (git config only, no machine path). curl reads the token itself via `--netrc-file $HOME/.netrc` (exit 1 if missing, no entry for the host, or group- or world-readable), so it is never in argv, output or an error; the JSON body goes by `--data @-`; curl runs `-sS --fail-with-body --max-time`, never `-v`; a curl too old for `--fail-with-body` (7.76) is exit 1 with a `next:` line.
- **Non-interactive:** children run with stdin null (except the Forgejo merge curl: piped, body written and closed before waiting), `GH_PROMPT_DISABLED=1`, `GIT_TERMINAL_PROMPT=0`, `GIT_ASKPASS=true`, `SSH_ASKPASS_REQUIRE=never`, and git's ssh with `-o BatchMode=yes` (ssh prompts on /dev/tty, so a null stdin does not stop it).
- **Child bounds:** spawn, drain stdout and stderr concurrently into bounded captures while polling `try_wait`, with the deadline covering process end and stream EOF (a descendant may hold the pipe); the merge curl's stdin write is bounded and concurrent with the drain. An overflow or truncated output is a failed read, never parsed. Each child is in its own process group (`CommandExt::process_group(0)`). Teardown is in-process: `libc_kill(-pgid, SIGTERM)`, a short grace, then SIGKILL, then reap, through a safe wrapper in `posix_signal.rs` with a SAFETY comment; no `kill` process is spawned, so the pgid cannot be reused. Windows needs an explicit process-tree termination (non-goal, below). No wait-timeout crate.
- **Waits:** CI polling is its own wait kind, a fixed deadline with no stall rule. ADR-0022 governs host-slot queues and does not apply.
- **Precedence:** flag, then git config, then default. Credentials come only from git config and netrc; `GH_*` variables pass through to `gh` unchanged. Merge strategy is fixed at merge commit.
- **Forgejo gate:** `greengate.ship.forgejo-merge` (git config, default off until one real Forgejo merge has run): with it off, step 5 on Forgejo prints `why:` and `next: git config greengate.ship.forgejo-merge true` and exits 1; steps 1-4 still run.

## Acceptance

- A green GitHub PR merges in one call, pinned to the judged sha, and the live checkout is fast-forwarded; the agent spends at most 2 calls on CI and merge for that PR.
- A red PR exits 10 and names the failing check; a timeout exits 11 and merges nothing.
- One real Forgejo PR merges through `greengate ship` (pinned head, verified landed) before `greengate.ship.forgejo-merge` defaults on.
- `~/.claude/skills/merge-when-green/SKILL.md` points at `greengate ship`: a ticket filed in the same fold, run once the release is installed.

## Measurement

Agent-issued calls only, not child `gh` calls inside `greengate ship`, counted over 14 days from when the skill points at `greengate ship`. Targets: `gh pr checks` polls fall at least 80% from 1,047; hand `gh pr merge` calls fall at least 80% from 1,270. Also report the adoption share (merges issued through `greengate ship`) and agent calls per PR. Roll back if polls fall under 30%, if exit 13 exceeds 2% of runs, if exit 11 exceeds 10%, or if any merge lands on an unjudged sha. The exit-13 share comes from the exit status the audit records for each `greengate ship` Bash call.

## Verification

- Unit tests on the pure core: status dedupe (older success with a newer failure exits 10; newer pending never hidden by an older success), docs-only rule, mergeStateStatus table, GitHub normalization (`neutral` and `skipped` pass, unknown conclusion blocks), live-checkout table, forge-URL parsing.
- Integration tests with fake `gh` and `curl`: green merges pinned to the judged sha, recorded as `gh api --method PUT .../merge` with `sha=` and never `gh pr merge`; red exits 10; pending to deadline exits 11 unmerged; `--wait 5` on a pending PR exits 11 with a `next:` line naming `--wait`; moved head and foreign merge exit 12; queue-required rejection exits 12 with no deferred request created; a re-run on a merged PR exits 0 with `already merged`; a hanging `gh` ends in 11 or 13 within its bound with no orphan; a fake `gh` printing over 64 KB is read, not mistaken for a hang; a descendant holding the pipe still ends within the deadline; SIGTERM exits 143 and SIGINT exits 130, each with no merge call and the fake child gone; a signal after the merge request is held to step 6; stdout is exactly one line on exit 0 and empty otherwise; a closed stdout (`| true`, `>&-`) does not kill the post-merge steps and does not change the exit code; an ssh remote with an unknown host key under `setsid` ends in 11 or 13, not a hang; the token is absent from recorded argv, stdout and stderr, also with a hostile netrc.
- Live-checkout ff on real temp repos: clean, wrong branch, dirty, mid-rebase, local commits, a stale untracked `AGENTS.md`, a stale `.greengate-bak`, a signal at each step of step 7 (no orphan, no leftover backup).
- Project checks locally before push (`Makefile`; `greengate land`). After release, one real `greengate ship` on a GitHub PR and one read-only run against a Forgejo PR.

## Process

Per-task worktree from `origin/main` (`worktree-task`); the live checkout holds a gone owner's claim and is left alone. Implementation through relais (write scope `crates/greengate*`). Implementation review before push; PR merged with `merge-when-green` (the verb cannot merge its own first PR); release through `tag-release`.

## Non-goals

- PR text, the plan check (merge-when-green 2b), the Handoff step, reading a failing job's log (candidate 12), `--quiet` (the stdout/stderr split already makes it scriptable), colour.
- Bot mode itself (a later release), and any hold rule or path check for bot-merged repos (homelab decision, 2026-12-08).
- Windows process-tree termination beyond what the Phase 1 tests can exercise on this machine; flagged for the platform review on the PR.

## Code review
- greengate: architect, lang:rust, unix, platform (process groups and descendant cleanup are platform-specific; Windows termination is a flagged non-goal)
<!-- panel: repos=greengate adds=cli,contract reviewers=architect,backend,lang:rust,po,tui,unix body-sha=7e8611c661e5 -->

## Decision log

- Step 0, forge split (audit /tmp/detaudit, 2026-12-11): 868 `gh pr merge` calls (GitHub) and 402 curl `/pulls/N/merge` calls (Forgejo) of the 1,270 hand merges, so Forgejo is 32%, under half: the Forgejo merge stays behind `greengate.ship.forgejo-merge`, as the plan says. The audit has no docs-only count, so step 2's exemption stays cut from the first release.
- Implementation review round 1 (six seats): two rework, four approve-with-changes. Fixed in 0e6c8e09, 381eb3fc, 9216a8d0, 407237e8. deliberate: the time-unit knob is read under `cfg(debug_assertions)`, not `cfg(test)`, because the integration tests drive the compiled binary; a release build never reads it. deliberate: typed error enums, a `ShipStatus` enum and splitting `ship_run.rs` (lang:rust 1-3, architect 2-4) are a behaviour-neutral refactor, filed as a follow-up.

## Implementation review

- Round 1 (six seats, tree b18e89f5): implementation-review rework, backend rework, architect, lang:rust, unix and platform approve-with-changes. Three blocking and six high findings fixed in 0e6c8e09, 381eb3fc, 9216a8d0, 407237e8.
- Delta (tree c48737f0): platform approve; architect, backend, lang:rust, unix and implementation-review approve-with-changes. Fixed in 4344dbe0 (`--help`, `--`, one JSON builder) and 00187179 (Forgejo gate after the checks, no output parameter, argv and status names, refusal enum, missing timestamp blocks, hostile-netrc test).
- deliberate: typed errors, a `ShipStatus` enum and splitting `ship_run.rs`; holds-until: before bot mode (`greengate.ship.mode`) adds a second `fast_forward` caller; filed as an inbox follow-up.
- deliberate: `GREENGATE_SHIP_TIME_UNIT_MS` is read under `cfg(debug_assertions)`, not `cfg(test)`; the integration tests drive the compiled binary and a release build never reads it.
- Manual after release, not automated here: an ssh remote with an unknown host key under `setsid`, and a signal at each step of the live fast-forward; both need a real ssh host or terminal.

## Verification results

- `cargo test --workspace`: 947 passed in the `greengate` binary, 1,093 in `greengate-runtime`, 0 failed (the two `test t ... FAILED` lines are the suite's own fixture crates).
- `cargo test -p greengate ship`: 29 integration cases with fake `gh` and `curl` (pinned merge, red, pending, `--wait 0` and 5, moved head, foreign merge, 4xx rejection, DIRTY with no checks, already merged, closed stdout, SIGINT 130, SIGTERM 143, hanging `gh`, over 64 KB output, netrc and hostile netrc, Forgejo gate off and on, stale `AGENTS.md`); `cargo test -p greengate-runtime ship`: 44 unit cases.
- `cargo clippy --all-targets -- -D warnings` clean; `cargo check --target x86_64-pc-windows-msvc` passes; `make attest-inputs` ok.
- Released as v6.17.0 (PR #704, tag run green, assets and SHA256SUMS checked). Post-release, with the released x86_64-apple-darwin binary: `greengate ship 704` on the merged GitHub PR printed `already merged #704 8d3b2c5; live: fast-forwarded to c3f040c2`, exit 0, and `--json` gave `status` merged, `exit` 0, `pr` 704, `sha` 8d3b2c53… and `live` fast-forwarded to c3f040c2.
- Forgejo read-only (homelab, `--wait 0`, client-cert keys passed as git config, `forgejo-merge` unset): PR 1555 read and judged 30 checks, all pass, printed `merging on Forgejo is off`, exit 1, and the PR stayed unmerged; PRs 1702 and 1620 exited 12 with `the pull request has a merge conflict` at the open-PR conflict check, before any check was read; nothing merged.
- Live GitHub merge observed: `greengate ship 705 --wait 540` (the released 6.17.0 binary) polled 6 to 14 checks, merged f88ed6b pinned to the judged head, printed `merged #705 f88ed6b; live: fast-forwarded to b2c877b4`, exit 0; the PR reads MERGED with a two-parent merge commit b2c877b4.
- Still to observe: one real Forgejo merge before `greengate.ship.forgejo-merge` defaults on; and the two manual checks above (an ssh remote with an unknown host key under `setsid`, a signal at each step of the live fast-forward).
