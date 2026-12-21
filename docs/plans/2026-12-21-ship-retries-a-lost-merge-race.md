---
status: done
branch: prog/follow-ups/f77-ship-lost-race-merges-green-pr
repos: [greengate]
adrs: [ADR-0023, ADR-0026]
ticket: greengate:follow-ups/f77-ship-lost-race-merges-green-pr
plan-id: p-01MACBKPDWC14QKQQQAWJF8G5H
---
# Ship merges again after losing a race with a sibling merge

## Review panel

👉 **Decide:** none — approve if three pinned, read-back merge requests after a 409/405 race refusal is the right bound.
📍 greengate · 1 phase · 1 ADR · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-5), codex.
**Changed by review:** every merge request read back (Codex); ADR-0030 replaces the one-request rule; pause counted in the 595 s deadline.
**Verdicts:** round 2 3 approve, 1 approve-with-changes; delta 1 approve, 1 approve-with-changes; 9 carried; words 1109 → 1557 (×1.40, Codex high fixes exempt); remove 0, merge 0.
📄 Full reviews: [2026-12-21-ship-retries-a-lost-merge-race.reviews.md](2026-12-21-ship-retries-a-lost-merge-race.reviews.md)

## Picture

```
ship A ─ green ─► re-read ─► merge ─► 200 ─► merged (main moves)
ship B ─ green ─► re-read ─► merge ─► 409 PushRejected
                                      or 405 "try again later"
          (or the re-read says mergeable:false: Forgejo rechecks)
before: one try → exit 12, the PR stays open
after:  up to 3 rounds of re-read → merge, 5 s then 7.5 s apart
          open, judged head, mergeable → merge; Raced → next round
          open, judged head, not mergeable → next round
          merged / moved head / closed → as today
        round 3 still refused → exit 12, why names it
```

Two `ship` runs merge into one base; the one that loses the race
re-reads and merges again instead of ending at the first refusal.

## Goal

From the follow-ups map (Destination: each noticed piece of work is closed by a merged change). Ticket f77 asks: when `greengate ship`'s merge request is refused because a sibling merged first, does it merge without a new push? Done when a green PR that loses the race merges through `ship` with no new push, or `docs/` says it does not and names the retry.

## Diagnosis (read 2026-12-21, origin/main f6fa09b98)

- `ship_run.rs` `run_flow` re-reads the PR once, asks once (`gateway.merge(&head)`), then `verify`. `classify_merge_failure` turns any 4xx into `MergeReply::Rejected`; `verify` reads the PR, still open, and ends exit 12 `rejected` with `next: greengate ship`. No retry: the PR stays open until someone runs `ship` again (no push needed). The scripted test `a_rejected_merge_exits_12` covers that path.
- The pre-merge re-read requires `!pr.conflicting`, and ends any other open read as exit 12 `head-moved`, even when the head did not move.
- Forgejo 15 (this host runs 15.0.11), read on codeberg:
  - `MergePullRequest` answers 409 for `PushRejected` (the homelab t162 case, "incorrect old value provided"), `merge push out of date`, merge conflicts and `head out of date` (the `head_commit_id` pin).
  - `CheckPullMergeable` runs first and answers 405 `PR not in mergeable state` / "Please try again later" whenever the PR's status is not `Mergeable`. That includes `Checking`, the state a PR is in while Forgejo re-tests it after its base moved, which a sibling merge does.
  - The API's `mergeable` is `pr.Mergeable()`, false while `Checking`. `parse_view` maps it to `conflicting`. So right after a sibling merge, a Forgejo re-read can look conflicting with no conflict at all.
  - Other policy refusals (not allowed, WIP, protection, signing) are 405 with other messages; a closed PR is 404.
- curl runs with `--fail-with-body`: stderr carries `returned error: <code>`, stdout the JSON body. `classify_merge_failure` already reads the status from stderr and keeps the body as the detail.
- GitHub answers a lost race as 405 `Base branch was modified. Review and try the merge again.`, and a moved head as 409 `Head branch was modified`.

## Behaviour

1. `MergeReply` gains `Raced(String)`: a refusal that a sibling merge explains, retried. Forgejo: curl exit 22 with HTTP 409, or HTTP 405 whose body names `try again later`, `mergeable state` or `conflict checking`. GitHub: HTTP 409, or HTTP 405 naming `Base branch was modified`. The phrases are matched case-insensitively in stdout and stderr both. Every other 4xx stays `Rejected`; 5xx, timeouts and lost calls stay `Unknown`.
2. After green checks, `run_flow` runs up to 3 merge rounds (`MERGE_ROUNDS`). Each round needs room for its pause plus 3 calls (re-read, merge, read-back), else exit 75 through `no_room_to_merge`, which merged nothing. In each round:
   - the re-read (its 5 read failures retried as today);
   - merged at the judged head: exit 0;
   - open at the judged head and mergeable: merge pinned to the judged head, then read the pull request back at once (the verify read; `verify` is split so its decision takes a read already made). Merged at the judged head: exit 0; merged at another head: exit 12 `foreign-merge`; unreadable: exit 13 after an accepted or unknown reply, 12 `rejected` after a refusal. Only a `Raced` reply whose read-back shows the pull request open at the judged head, with a round left, goes on: note `merge lost a race with another merge (n/3); retrying in <s>s` before the pause, then the next round. Every other reply, a `Raced` reply on round 3, and a read-back that shows a moved head or a closed pull request end with `verify`'s verdict as today;
   - open at the judged head but not mergeable: with a round left, note `not mergeable (n/3), forge may be re-testing; retrying in <s>s` before the pause, then go to the next round. On round 3, exit 12 `conflicting`, `why: the pull request still reads as not mergeable after 3 reads: a merge conflict, or the forge is still re-testing it`, `next: greengate ship` (rebase first if it is a real conflict);
   - any other read (moved head, closed, merged at another head): exit 12 `head-moved` as today; an unreadable re-read exits 11 before any merge request, 12 `rejected` after a refused one.
3. Between rounds: check for a signal. Before any merge request it ends 130/143, nothing merged, as today. After a merge request it ends with that request's verified verdict (exit 12 `rejected`, `why` naming the signal), so 130/143 keep meaning "before the merge request". Then pause one jittered interval starting at the first poll interval (5 s) and growing by 1.5. The pause is `Gateway::pause`, which already wakes on a signal; a signal is checked again right after it, before the next re-read, so nothing merges after a signal.
4. `verify` treats `Raced` like `Rejected`; every refusal's `why` carries the forge's answer as one line of at most 120 characters. A PR that still reads open after the round-3 `Raced` reply ends exit 12 `rejected`, `why: the forge refused the merge 3 times with a retryable answer (HTTP 409 or 405): <detail>` (the detail collapsed to one line, at most 120 characters), `next: greengate ship`.
5. `docs/ship.md` names the retry, its bound (a real conflict or a stale head also costs about 12.5 s of retries before exit 12), and what exit 12 means after it. A changelog fragment under `changes/` (patch).

## Non-goals

- No live two-PR race on a forge. The race window is milliseconds wide and needs real CI statuses. The scripted gateway covers the decisions, and a classification test covers the forge's real answer shapes, taken from its source.
- The opening read still ends exit 12 `conflicting` at once on a Forgejo PR that is re-testing when `ship` starts, before any check is read; the follow-up is listed in the report.
- No retry for other policy refusals: they keep their single request and exit 12 as today.
- No change to the checks' poll, the exit codes' meaning or the JSON contract: 130/143 still mean a signal before any merge request. The statuses stay `rejected` and `conflicting`; a same-head unmergeable read now says `conflicting`, not `head-moved`.

## Code review

- greengate: backend, lang:rust (unix, tui left out: the signal check reuses the existing pre-request check, no new flag or exit code, two stderr notes in the existing `greengate: ship:` form)

## Verification

- `cargo test -p greengate-runtime ship_run`: the new tests pass.
  - `Raced` then `Accepted`, with views open, open, open, open, merged (opening read, round 1 re-read, round 1 read-back, round 2 re-read, round 2 read-back): exit 0, 2 merge requests, one race note.
  - `Raced` whose read-back shows merged at the judged head: exit 0, 1 merge request; merged at another head: exit 12 `foreign-merge`.
  - `Raced`, then a signal before round 2: exit 12 `rejected`, 1 merge request, never 130/143.
  - `Raced` three times with views always open: exit 12 `rejected`, 3 merge requests, `why` names the race.
  - A same-head unmergeable re-read, then mergeable: 1 merge request, exit 0.
  - A same-head unmergeable re-read 3 times: exit 12 `conflicting`, 0 merge requests.
  - `Raced` with too little room for another round: exit 75, 1 merge request.
  - A signal between rounds that made no merge request (an unmergeable read): 143, 0 merge requests.
  - A pause that does not fit the remaining deadline: exit 75, nothing merged after it.
  - A multi-line 405 body: the round-3 `why` holds no newline.
  - A 409 `Raced` reply, then a re-read that reads conflicting at the same head: next round, then exit 12 `conflicting` on round 3.
  - Classification (race phrases matched in stdout and stderr, case-insensitively):
    - Forgejo `curl: (22) The requested URL returned error: 409`: `Raced`.
    - Forgejo 405 with body `{"message":"Please try again later"}`: `Raced`.
    - Forgejo 405 with body `{"message":"User not allowed to merge PR"}`: `Rejected`.
    - Forgejo 405 with an unrelated policy body: `Rejected`.
    - GitHub `Base branch was modified ... (HTTP 405)`: `Raced`, also with a JSON body on stdout.
    - GitHub `Not Mergeable (HTTP 405)`: `Rejected`.
- The existing `a_rejected_merge_*`, moved-head and signal tests still pass unchanged.
- `make lint` passes (clippy, fmt, release-version check).

## Verification results (2026-12-21)

- `cargo test -p greengate-runtime --lib ship_run` → expected the new tests pass → 64 passed, 0 failed after the review fixes (14 new, the existing `a_rejected_merge_*`, moved-head and signal tests unchanged and passing).
  - `Raced` then `Accepted`, views open ×4 then merged → exit 0, 2 requests, note `merge lost a race with another merge (1/3); retrying in 4s` (jitter 0 in the script).
  - `Raced` ×3 → exit 12 `rejected`, 3 requests, pauses 4 s then 6 s, why starts `the forge refused the merge 3 times with a retryable answer (HTTP 409 or 405): PushRejected`, next `greengate ship`.
  - `Raced` read back merged at the judged head → 0; at another head → 12 `foreign-merge`; unreadable → 12 `rejected`, not 13; at a moved head → 12, why `the forge refused the merge: PushRejected...`.
  - `Raced`, then an unreadable re-read in round 2 → 12 `rejected`, not 11, why naming the refusal.
  - `Raced` with a signal on the request → 12 `rejected`, why starts `signal 15 received between merge rounds; the forge refused the merge once`; a signal in the pause before any request → 143, 0 requests.
  - Not mergeable then mergeable → 0, 1 request; not mergeable ×3 → 12 `conflicting`, 0 requests; `Raced` then not mergeable → 12 `conflicting`, 1 request, why naming the refusal.
  - Clock at 520 s, `Raced` → 75 `pending`, 1 request, no pause taken.
  - A 200-character multibyte multi-line body → one line, 120 characters plus `...`.
  - Classification: Forgejo 409 and 405 "Please try again later" → `Raced`; 405 "User not allowed" and "Work in progress" → `Rejected`; 403 "try again later" → `Rejected`; GitHub 405 "Base branch was modified" (with and without a JSON stdout) and 409 → `Raced`; 405 "not mergeable" → `Rejected`.
- Piloted through the built binary, `cargo test -p greengate --test it ship::` → 31 passed. The new `a_forgejo_merge_that_lost_a_race_is_asked_again_and_merges_with_no_push` drives a fake `curl` that answers the first merge 409 (`PushRejected ... incorrect old value provided`, curl exit 22). It exits 0, prints `merged #7 0123456`, stderr carries the race note, and makes 2 merge requests, both with `head_commit_id` the judged head. No push happens between them.
- `make lint` → clean, after boxing the `Err` of `reread_before_merge` and `request_merge` (`clippy::result_large_err`).
- Not run: a live race of two green PRs on git.daddyshome.fr (a non-goal; the fake-curl run stands in for it).

## Decision log

- 2026-12-21: the branch's first commit refreshes the vendored decisions pack (`.adr/packs/decisions.pack`, `adr/HEADS.md`: ADR-0121 replaces ADR-0109 for `code.size-signals`), as worktree-task's start step requires before the plan commit; it is not part of Phase 1.
- 2026-12-21, implementation review: `Prior` (no request / refused) replaces the paired `raced` and `requests` fields; a failed re-read after a refused request ends 12 `rejected`, not 11; a `Raced` reply read back moved, closed or unreadable ends as a plain refusal; `lost_race` names both forges in each arm.

## Implementation review

- implementation-review (opus): approve after a Delta and a confirming Delta; fixed: `lost_race` names both forges (blocking), plan wording ×2, the pack refresh recorded (86k+42k+46k, 107+81+13 s).
- backend (sonnet): approve after the Delta; fixed: a `Raced` read back moved/closed/unreadable ends as a plain refusal, round-3 `conflicting` names the race (53k+22k, 34+11 s).
- lang:rust (sonnet): approve after a confirming Delta; fixed: `Prior` enum, 12 not 11 after a refused request, no `unreachable!`, `request_merge`, `VecDeque`, doc comment, `Clone` dropped (52k+22k+24k, 27+14+5 s).

## Phases

- [x] Phase 1: greengate ADR-0030 replaces ADR-0023's `cli.ship-verb` ("one forge API request" becomes at most 3 requests, each pinned to the judged head and each read back; a later one only after a refusal the forge explains as a sibling merge or a re-test, never after an unknown outcome), `adr/0030-ship-retries-a-lost-merge-race.md` and `adr/HEADS.md` through `greentopo heads --write`; `docs/ship.md`'s single-request wording follows. `Raced`, the merge rounds, the rounds in their own function (`merge_rounds`), tests (the test `Script` takes a queue of merge replies, the last repeating), docs, changelog fragment: `crates/greengate-runtime/src/ship_run.rs`, `docs/ship.md`, `changes/ship-merge-race.md`.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=4ecd20c35f74 -->
