# Full reviews: Ship merges again after losing a race with a sibling merge

Plan: [2026-12-21-ship-retries-a-lost-merge-race.md](2026-12-21-ship-retries-a-lost-merge-race.md). All seats ran on sonnet-5-5; Codex on its default model at high effort.

## Round 1 (body 8780ea701055)

- backend: approve-with-changes (18k, 17 s). 1 medium the round-3 `conflicting` why claims a conflict it cannot know (accepted, via tui#1); 2 medium the pause is outside the 595 s room check (accepted, via unix#2, plus a test); 3 low every 409 retried costs about 12.5 s, say so in docs (accepted); 4 low the unix opt-out reason (accepted); 5 low round count in why (accepted, covered).
- lang:rust: approve-with-changes (28k, 54 s). 1 high the test `Script` returns one fixed reply (accepted: a reply queue); 2 medium wrong view count (accepted); 3 medium match race phrases in stdout and stderr (accepted); 4 medium a 409-then-conflicting test (accepted); 5 low how to drive the signal test (accepted, implementation note); 6 low the opening read still exits on a re-testing Forgejo PR (accepted as a non-goal and follow-up); 7 low a `merge_rounds` helper (accepted).
- tui: approve-with-changes (18k, 26 s). 1 high round-3 why overclaims and has no next (accepted); 2 medium detail one line, cut at 120 (accepted); 3 medium the note names the delay (accepted, as `retrying in <s>s`); 4 low shorter note (accepted).
- unix: approve-with-changes (16k, 18 s). 1 medium signal-aware pause (accepted: `Gateway::pause` already wakes, plus a check after it); 2 medium pause in the room check (accepted); 3 low neutral why wording (accepted); 4 low an unrelated 405 body test (accepted); 5 low a stdout test (rejected: notes go through `gateway.note` to stderr, unchanged).

## Round 2 (body 0117df65007c)

- backend: approve-with-changes (24k, 8 s). Round 1 all resolved. Carried: the picture lacks the exit 75 and signal lines; name the follow-up ticket; cut on a char boundary.
- lang:rust: approve (33k, 8 s). Carried: `room_for` takes the pause, the same jittered value for the check and the sleep.
- tui: approve (22k, 8 s). Carried: assert the exact `why` string of the 3-`Raced` test.
- unix: approve (20k, 6 s). Carried: `next` stays a single command; file the opening-read follow-up.

## Codex final review (body 0117df65007c)

- codex: approve-with-changes. 1 high an intermediate `Raced` reply skipped the read-back, so a signal or the deadline could end 143/75 on a PR that had merged (accepted: every request is read back; a signal after a request ends with the verified verdict, exit 12). 2 medium ADR-0023 says "one forge API request" (accepted: greengate ADR-0030 replaces `cli.ship-verb`).

## Delta after Codex (body 4ecd20c35f74)

- backend: approve-with-changes (29k, 16 s). Codex findings resolved. Carried: redraw the picture for the read-back and the signal rule; word the 143 test as "no request made in the run"; the round-2 carried items.
- lang:rust: approve (38k, 10 s). Carried: `Raced` with an unreadable read-back ends exit 12 `rejected`, not 13, with a test.
