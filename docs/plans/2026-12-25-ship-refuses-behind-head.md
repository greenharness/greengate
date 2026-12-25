---
status: done
branch: prog/follow-ups/f394-greengate-ship-refuses-behind-head
repos: [greengate]
adrs: [ADR-0030, ADR-0032]
ticket: decisions:follow-ups/f394-greengate-ship-refuses-behind-head
plan-id: p-01MAQAZMHV9AZ2B3C6B5VT73V5
---
# Ship refuses a head that is behind its base

## Review panel

👉 **Decide:** none — approve if a behind head must never merge through `ship`, even after a lost race.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6); ⚠ codex: usage limit.
**Changed by review:** real-git `base_check_in` tests; signal checked after the git calls; pasteable `next:` lines with `land --force`.
**Verdicts:** round 2 2 approve, 2 approve-with-changes; 1 carried; words 795 → 1079 (×1.36, fixes of wrong statements exempt); remove 0, merge 0.

## Picture

```
ship ─ poll ─ green ─► re-read PR (state, head, base)
                         │
                         ▼
          git fetch origin <base>
          (head not local → fetch refs/pull/<n>/head)
          git merge-base --is-ancestor origin/<base> <head>
             rc 0  ─► merge request (as today: pinned, read back)
             rc 1  ─► exit 12 `behind`, nothing merged; next:
                      rebase onto origin/<base>, land, re-run ship
             other ─► exit 11 `unreadable` (12 `rejected` after a
                      refused request), nothing merged
  every merge round asks again: a sibling merge that made the
  forge refuse the last request usually leaves the head behind
```

Each merge round asks git whether the judged head contains its base's
tip before it asks the forge to merge.
## Goal

From the follow-ups map (Destination: each follow-up an agent noticed outside
its own task is either done or ruled out). Ticket f394 asks that `greengate
ship` re-run merge-when-green step 1d's ancestor check after its poll and
before its merge, and refuse (no merge, clear message) when the head is behind
its base. Done when `ship` asks git before every merge request and a test
shows a head that falls behind during the poll is not merged.

## Decisions

- **Strict ancestor, as step 1d.** The ticket asks for 1d's check:
  `git merge-base --is-ancestor origin/<base> <head>`. Land's no-overlap
  acceptance (greengate ADR-0031) is not carried over: merge-when-green 1d
  still refuses every behind head, and ship follows the skill it serves.
  decided-by: agent (ADR-0080).
- **Before every merge request, not once.** The check runs inside each merge
  round, after the re-read and before the request. A `Raced` refusal means a
  sibling merge moved the base, so the next round usually finds the head
  behind and ends exit 12 `behind`: ADR-0030's retry still merges a
  transient refusal whose base did not move. This narrows ADR-0030, so a new
  greengate ADR-0032 replaces it for `cli.ship-verb`. decided-by: agent
  (ADR-0080).
- **Exit 12, status `behind`.** Not mergeable as it stands, like
  `conflicting`; JSON `state` is `blocked`. An answer git did not give (a
  failed fetch, a missing head, rc other than 0 or 1, no base name in the
  pull request) is exit 11 `unreadable` before the first merge request, and exit 12
  `rejected` after a refused one: never a merge on an unread answer.
- **Only when a merge would be asked.** With Forgejo merging off
  (`greengate.ship.forgejo-merge` unset) the flow judges the checks and
  merges nothing, so the check is skipped there and that exit is unchanged.
- **Where the base comes from.** `PrView` gains `base_ref`: GitHub
  `baseRefName` (added to `gh pr view --json`), Forgejo `base.ref`. A missing
  field reads as empty and is not a parse error, so `ci wait` is unaffected.
- **The git calls** run in the working directory (`ship` already resolves the
  forge from its `origin`), with `git::remote_env(git::configured_ssh())` and
  not the gateway's `live_ff::never_prompt`, which would override the user's
  `GIT_SSH_COMMAND` or `core.sshCommand`, under one shared call deadline: `git fetch -q
  origin +refs/heads/<base>:refs/remotes/origin/<base>` (tried once more on
  failure, inside the same deadline: sibling `ship` runs in one clone contend
  for that ref's lock); if
  `git cat-file -e <head>^{commit}` fails, `git fetch -q origin
  refs/pull/<n>/head` (both forges publish it); then the ancestor check.
  The time arithmetic is unchanged: `request_merge` already re-checks the
  room for the merge and its read-back after this call.

## Phases

### Phase 1 — the check, its tests and its docs

- [x] `crates/greengate-runtime/src/ship_run.rs`: `enum BaseCheck { Contains, Behind, Unread(String) }`;
      `Gateway::base_check(&self, base: &str, head: &str) -> BaseCheck`;
      `ShipStatus::Behind` (exit 12, `behind`, state `blocked`);
      `merge_rounds` runs it before `request_merge` when merging is enabled,
      after a stderr note `checking <sha7> contains origin/<base>`, and calls
      `stopped_between_rounds` right after it, before acting on the answer: a
      signal during the git calls ends 130/143 (12 after a refused request)
      and no merge is asked.
      `Prior::ended` takes the `next:` lines from its caller (today it
      hardcodes `greengate ship`). After an earlier `Raced` request, `behind`
      ends 12 `behind` and `unread` ends 12 `rejected` (as a failed re-read
      does there: 11 means no merge request was sent), both through it so the
      why also names the refusals.
      `behind` says `why: head <sha7> does not contain origin/<base>; nothing
      was merged; run these on the pull request's branch`, then one pasteable
      command per `next:` line: `git rebase origin/<base>` (quoted with
      `land::shell_word`), `greengate land --force`, `greengate ship <pr>`.
      `unread` names the git step that failed, git's stderr through
      `one_line`, and `next: greengate ship <pr>`.
- [x] `crates/greengate-runtime/src/ship_gateway.rs`: `base_ref` parsed for both forges; `CliGateway`
      implements `base_check` with the git calls above.
- [x] `crates/greengate-runtime/src/forge.rs`: `baseRefName` in `gh_pr_view_argv`'s fields.
- [x] Tests in `crates/greengate-runtime/src/ship_run.rs` (the `Script` gateway gains a scripted
      `base_checks` queue, default `Contains`): a head green at the poll
      whose base check says behind is not merged (exit 12 `behind`, zero
      merge requests); an unread answer exits 11 with zero merge requests; a
      `Raced` refusal followed by a behind round is not merged again; merging
      off never asks git; the status table test gains `behind`; a signal
      raised during the base check ends 130 with zero merge requests, and 12
      after a `Raced` one; `Raced` then an unread answer ends 12 `rejected`;
      the `behind` `next:` lines after a `Raced` round. Parse tests for
      `base_ref` on both forges. `CliGateway::base_check` delegates to
      `base_check_in(dir, base, head, pr)`, tested in `ship_gateway.rs`
      against a real bare origin and clone: contains gives `Contains`, an
      advanced base `Behind`, a head present only under `refs/pull/1/head`
      is fetched and judged, an unreachable origin `Unread`.
- [x] `docs/ship.md`: the check, exit 12 and 11 rows, the `behind` status,
      and the race section's new limit. The Forgejo timing paragraph says the
      base check can bring the "about 240 s" window down to about 215 s. `adr/0032-ship-refuses-a-head-behind-its-base.md` replacing ADR-0030;
      `greentopo heads --write` for `adr/HEADS.md`. A `CHANGELOG.md`
      Unreleased line.

Verification: a head behind at the merge round ends exit 12 `behind` with
zero merge requests, and the real-git `base_check_in` cases give the answers
above. Run `cargo test -p greengate-runtime ship`, then the repository's
own checks (`make check` or what `relais.toml`'s default profile runs).

Observed (2026-12-25): relais run `run-6637a9e3a901e-240a` accepted the
candidate after the default profile (`make attest-inputs`, 3735 s) passed,
with the Script, real-git `base_check_in`, parse and end-to-end `behind`
tests added; `cargo test -p greengate-runtime ship` passed again after the
review fixes (118 ship unit tests), with `cargo test -p greengate --test it
ship` (49) and workspace clippy clean on the final tree. Not run: a live `ship` on a pull request whose base moved
during the poll (filed as a follow-up).

Observed after the rebase onto origin/main (2026-12-25):

- Input: the real `greengate` binary, `ship` on a pull request whose checks
  are green and whose base on a real bare origin advanced past the head
  (`a_head_behind_its_base_exits_12_behind_without_a_merge_request`).
- Expected: exit 12, status `behind`, the rebase / `land --force` / re-run
  `next:` lines, no merge call.
- Actual: exit 12, `"status":"behind"`, the three `next:` lines, zero merge
  calls in the fixture's call log; the test passed on the rebased tree.

Added by the implementation review: on a `behind` answer the pull request
is read once more (merged meanwhile at the judged head ends 0, a moved or
closed one 12 `head-moved`, a failed read says so in the why), and a signal
during that read ends 130/143.

## Non-goals

- merge-when-green step 1d's "On the One call it is a pre-check only"
  sentence lives in the skills repository and changes once a greengate
  release carries this: a follow-up, not this ticket. The same follow-up adds
  `behind` (rebase, land, ship again) to that skill's exit 12 row.
- The release itself.

## Code review
- greengate: backend, lang:rust, unix (tui, architect left out: one new exit status in an existing verb, no new module or output layout)

## Full reviews (reference)

- backend (sonnet, 51k, 78 s): approve-with-changes. 1 high real-git tests; 2 medium unread after a refusal; 3 medium signal during git; 4 medium retry the base fetch; 5 medium `land --force` in next; 6 low skill exit 12 row. All accepted. Round 2 (60k, 14 s): all resolved; 7 low Picture shows only exit 11 for unread: carried into implementation.
- lang:rust (sonnet, 48k, 51 s): approve-with-changes. 1 high real-git tests; 2 medium `Prior::ended` hardcodes next and the unread status; 3 medium signal; 4 low Forgejo window in docs. All accepted. Round 2 (50k, 15 s): approve.
- tui (sonnet, 34k, 36 s): approve-with-changes. 1 high next lost through `Prior::ended`; 2 high pasteable next lines; 3 medium progress note; 4 medium signal. All accepted. Round 2 (37k, 10 s): approve; 1 low Picture (same as backend 7).
- unix (sonnet, 43k, 39 s): approve-with-changes. 1 high unread exit after a refusal; 2 medium signal; 3 medium `remote_env` instead of `never_prompt`. All accepted. Round 2 (46k, 13 s): approve-with-changes; 1 low Picture (same as backend 7), carried.
- codex: not run, usage limit until 2026-12-26.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=4599e6167dea -->
