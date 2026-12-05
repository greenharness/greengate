---
status: done
branch: prog/follow-ups/f51-busy-survey-says-incomplete
repos: [greengate]
adrs: [ADR-0014, ADR-0022]
ticket: greengate:follow-ups/f51-busy-survey-says-incomplete
plan-id: p-01M92WXCBKXRW62NF6E40H8XND
---
# Busy survey says incomplete

## Review panel

👉 **Decide:** none — approve if a `complete` flag plus one header line is the right way to say the busy survey is partial.
📍 greengate · 1 phase · next: Phase 1 done, close. Panel: backend, architect, po, tui, unix, lang:rust (sonnet).
**Changed by review:** line moved under the header and shortened; exit code and `unknown` contract stated; test child killed by a drop guard.
**Verdicts:** round 1: 6 approve-with-changes; round 2: 6 approve; unix's stderr finding rejected (the report is stdout); 5 low carried; words 228 → 400.
📄 Full reviews: [2026-12-05-busy-survey-says-incomplete.reviews.md](2026-12-05-busy-survey-says-incomplete.reviews.md)

## Picture

```
lock free: probe + read records  -> complete:true
lock busy: read records only     -> complete:false
slots off:                       -> complete:true
```

The survey now says which of the two it took.

## Code review

- greengate: backend, lang:rust, unix, tui, architect

## Goal

With the admission lock busy, `greengate slots` reads only the slot records, so a slot held with no record drops out of the count and the survey looks complete. It will say it is incomplete instead, in the human output and in `--json`.

## Non-goals

- Probing the slots without the lock (it would race an admission).
- Changing how the counts are computed.
- Changing the exit code.

## Behaviour

- `Status` gains `complete: bool`: false only on the busy-lock path.
- `--json` adds `"complete":true|false` (additive; the "slots off" object says `true`).
- Human output prints `incomplete: admission lock busy; unrecorded holds not counted; retry shortly` (under 80 columns, stdout: it is part of the report, `--json` is the machine path) directly under the `host slots:` header, so it is seen before the counts.
- Exit code unchanged (0): an incomplete survey is a successful read, and the command fails fast on a busy lock with no retry. A consumer (person or script) re-runs the survey on `incomplete`.
- Consumers read `complete`, never infer from an empty `unrecorded`; `unknown` is meaningful only when `complete` is true. `Status` derives `Default`, so a default is `complete: false` (the safe direction), documented on the field. Only a would-block try-lock sets `complete:false`; other lock errors keep their handling.

## Phase 1: implement

- [x] `crates/greenharness-slots/src/lib.rs`: `Status.complete`; crate test holds the admission lock.
- [x] `crates/greengate-runtime/src/slot_cmd.rs`: both outputs.
- [x] `crates/greengate/tests/it/slot_run.rs`: integration test `a_survey_with_the_admission_lock_busy_says_it_is_incomplete` holds the lock from a `perl` flock process, killed and waited on in a drop guard so a failed assert leaves no lock held.

## Verification

- Crate test `a_busy_admission_lock_makes_the_status_incomplete`: free lock → complete, held lock → not.
- The slots-off object carries `"complete":true`.
- Integration test above (the `perl` child is killed in a drop guard so a failed assert leaves no lock held; perl is assumed present): `--json` has `"complete":false` and the human output says `incomplete` while the lock is held; `"complete":true` when free, including a second run after the perl child is killed and the lock is released.

Observed (the closing commit): `cargo test -p greenharness-slots` 141 passed, including `a_busy_admission_lock_makes_the_status_incomplete`; `cargo test -p greengate --test it slot_run::` 24 passed, including `a_survey_with_the_admission_lock_busy_says_it_is_incomplete` (busy: `"complete":false`, stdout line 2 is the incomplete line; after the child is killed: `"complete":true`) and `a_survey_with_host_slots_off_says_complete`. By hand, slots off: `{"cap":0,…,"unrecorded":[],"complete":true}`.

## After release

- Measure the share of `slots --json` runs that report `complete:false`; if it exceeds about 5% in normal use, revisit the lock contention instead of keeping the flag.

## Your steps

none

## Implementation review

- implementation-review: round 1 approve-with-changes, delta approve-with-changes; blocking `let _` reason fixed, test tightened (`LOCK_NB`, exact line); the open Verification finding is closed by this commit.
- backend, architect, unix: approve. lang:rust, tui: approve-with-changes, lows only; `unknown` doc fixed; tui's rewording deliberate: the line stays under 80 columns with the test's wording.

<!-- panel: repos=greengate adds=contract reviewers=architect,backend,lang:rust,po,tui,unix body-sha=ba988e279d08 -->
