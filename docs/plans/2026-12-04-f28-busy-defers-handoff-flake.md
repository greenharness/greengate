---
status: done
branch: prog/follow-ups/f28-busy-defers-handoff-flake
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f28-busy-defers-handoff-flake
plan-id: p-01M90Y2RMH5P8CP84AC1F71EW1
---
# f28: take the clock out of two `busy_defers` tests

## Review panel

👉 **Decide:** none — approve if a clock-free handoff test and a widened sibling margin, cause filed as a follow-up, are enough.
📍 greengate · 1 phase · next: plan commit, then the test edits. Panel: backend, lang:rust, tui, unix (sonnet); codex (gpt) last.
**Changed by review:** sibling cause marked an unconfirmed hypothesis; a call-site negative control for the handoff test; harness labelled no-regression.
**Verdicts:** round 1 4 approve-with-changes; round 2 4 approve; codex approve-with-changes (1 high applied); 6 carried; words 573 → 802 (×1.40, codex high exempt).
📄 Full reviews: [2026-12-04-f28-busy-defers-handoff-flake.reviews.md](2026-12-04-f28-busy-defers-handoff-flake.reviews.md)

## Picture

none: two test edits, nothing with a shape to draw

## Context

Two tests in `crates/greengate/tests/it/busy_defers.rs` failed once each under load and passed alone:

- `a_rehearsal_hands_its_slot_to_the_next_heavy_gate` failed in the 6.1.2 land rehearsal at host load about 128. Its only clock assertion is `took < 9 s` (already widened from 6 s once). The same test also checks the handoff by events: the `waits.jsonl` journal has exactly one `handed` row, named `two`, with `rehearsal: true` and the pid of gate `one`'s row; and the outside waiter's grant file is no older than the second gate's file. Without the handoff, there is no `handed` row and the grant comes about 10 s before `second`. The events alone tell the two cases apart, and the clock adds only a way to fail under load.
- `a_commit_never_defers_behind_its_own_checks` failed once on the ubuntu `hooks` job of greengate#622 and passed on rerun. The failed attempt's log cannot be fetched any more (the API serves the rerun's). The cause remains unconfirmed. One hypothesis is that a sibling is queued but not yet granted when the initial `slotWait` expires (1 s, real time; `GREENGATE_TEST_CLOCK_SCALE` does not scale it). `sibling_bounds` samples `held_in_process()` once: a positive count extends the wait to the remaining timeout; zero permits one final poll, which can still grant before its zero-duration deadline is checked. A zero count can also occur after a sibling releases. Without the failed run's evidence, these interleavings cannot be distinguished.

A busy-loop harness on this Mac (load 40 to 280, 72 and 24 runs) reproduced neither failure before the fix.

## Phases

- [x] Phase 1 — the two tests and the ticket: `crates/greengate/tests/it/busy_defers.rs`, `docs/programmes/follow-ups/f28-busy-defers-handoff-flake.md`

The change, in order:

1. Handoff test: drop the `took < 9 s` assertion and its `started`/`took` timing. Keep every event assertion unchanged. Rewrite the doc comment to say the handoff is proved by the journal and the grant order, not by the clock.
2. Sibling test: a pinned test override, a mitigation and not a proof. `slotWait` goes from 1 to 3 s, and `slow.sh` from `sleep 2` to `sleep 5`, so the first check still holds the slot past the second check's `slotWait` (the sibling extension stays covered; its ceiling is the check timeout less the time waited). A comment in the test names the invariant: real seconds, `sleep` above `slotWait` by 2 s. The initial admission allowance triples; deferral remains possible if the final retry cannot grant and no sibling is held when sampled. Keep the test comment explicit that delayed initial admission is an unconfirmed hypothesis. Step 3 investigates the cause and whether any product change is warranted. The test takes about 6 s longer: both checks run the script serially through one slot, increasing total sleep from 4 to 10 s. Ordering the two checks from the test is not possible: both are threads of one hook process.
3. An investigation of the unexplained sibling deferral goes to the repository inbox (`.git/greenharness/inbox.md`), and the ticket Resolution cites it. Retain failure output and journals on recurrence; distinguish delayed initial admission, release-time interleavings, and admission-lock contention before proposing a fix. ADR-0022 currently permits deferral when this process holds no slot: extending protection to queued siblings would require a policy decision, not merely a bug fix. No change to `sibling_bounds` here.
4. The ticket file gets its Resolution, `status = "closed"` and a `gist:` line.

## Verification

- `cargo test -p greengate --test it busy_defers` passes.
- The two tests pass under the busy-loop harness at load about 40 and about 120 (24 runs or more each), recorded here as input → expected → actual. The harness reproduced neither failure before the fix, so this is a no-regression check, not proof of the fix; the code reading above is the reason for the change.
- Negative control for the handoff test: temporarily replace `&REHEARSAL` with `&[]` at this test's hook call, ensuring the child has no `GREENGATE_REHEARSAL`, then run the test. Expect the existing grant-order assertion to fail first; inspect the retained journal separately and record zero `handed` rows. Restore the call and rerun successfully. Unsetting only the parent environment is insufficient because the hook call explicitly supplies the variable.
- `cargo clippy -p greengate --all-targets -- -D warnings` and `cargo fmt --all -- --check` are clean.
- `git diff --stat origin/main` names only `busy_defers.rs`, this plan and the ticket file.

### Results (input → expected → actual)

- `cargo test -p greengate --test it busy_defers` → pass → ok, 79.3 s (and 74.2 s after the edits).
- Harness, `a_commit_never_defers_behind_its_own_checks` → no failure → 24/24 at load about 40, 24/24 at load 120–180.
- Harness, `a_rehearsal_hands_its_slot_to_the_next_heavy_gate` → no failure → 24/24 at load about 40, 24/24 at load 180–230.
- Negative control, `&REHEARSAL` → `&[]` → grant-order assertion fails first → it failed at busy_defers.rs:1340, "the outside waiter was granted before the second gate ran: no handoff"; journal 3 `admitted`, 0 `handed`. Restored; `git diff` shows no `&[]` at that call.
- `cargo clippy -p greengate --all-targets -- -D warnings` → clean → ok, 21.4 s; `cargo fmt --all -- --check` → clean → exit 0.
- `git diff --stat origin/main` → `busy_defers.rs`, this plan, its `.reviews.md` sidecar and the ticket file → as expected.
- Inbox → two lines in `$(git rev-parse --git-common-dir)/greenharness/inbox.md`, dated 2026-12-04, session a5d515a8 → present.

## Non-goals

- No change to shipped code or to any shipped bound (`slotWait`, `timeout`, the sibling extension).
- No change to other tests in the file.

## Code review
- greengate: backend, lang:rust (test-only change; no unix, tui or architecture surface)

## Implementation review

- implementation-review (opus): round 1 approve-with-changes — blocking `holds-until:` missing, fixed; plan record, done here; slotWait scale question, inbox. Delta approve-with-changes, record done here. 52k + 15k tokens, 41 s + 17 s.
- backend (sonnet profile): approve-with-changes; `holds-until:` fixed; no ≥3 s wait assert, deliberate: it would bring back a load-timed failure. Delta approve. 45k + 12k.
- lang:rust (sonnet profile): approve; two lows kept (real seconds, coarse-mtime `>=`; the journal rows are the main proof). 34k, 14 s.

## Decision log

- The ticket names `repos = ["amont"]`; the file lives in greengate, so the plan lands here.

<!-- panel: repos=greengate reviewers=backend,language,tui,unix,codex body-sha=41b012e39c62 -->
