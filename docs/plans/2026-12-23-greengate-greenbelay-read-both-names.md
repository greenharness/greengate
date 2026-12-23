---
status: active
branch: prog/relais-modularise/pale-glen-greengate-and-greenbelay-read-both-names
canonical: relais:docs/plans/2026-12-23-greengate-greenbelay-read-both-names.md
ticket: relais:relais-modularise/pale-glen-greengate-and-greenbelay-read-both-names
canonical-plan-id: p-01MAJF2N1JE56AZV7PCQJ9MGW8
---

# greengate and greenbelay read both names

Pointer: the plan is in relais. This repository's slice: phase 1, then its release (phase 3).

## Code review
- greengate: backend, lang:rust (unix, tui left out: no output change but one hint list; architect: no new module)

## Verification

| Input | Expected | Actual |
|---|---|---|
| `session_from` with greenlift only, relais only, both | `g`, `r`, `g` | `cargo test -p greenharness-slots session_`: 4 passed |
| one slot held, `slot run` with only `GREENLIFT_SESSION_ID=pale-glen-x`, built binary | the wait row names it | `"session":"pale-glen-x",…,"reason":"full"` |
| `cargo test -p greengate-runtime slot_cmd`, `-p greengate --test it slot_run` | pass | 26 passed, 38 passed |

## Decision log

- The decisions pack refresh and `adr/HEADS.md` ride this branch
  (`guidance.generated-block-rides-the-change`).

## Implementation review

- implementation-review (opus): approve-with-changes; docs row, results, decision line, helper fixed; Delta approve-with-changes, excerpt marked. 101k+34k.
- backend (sonnet): approve-with-changes, docs row fixed; Delta approve. 53k+14k, 36 s.
- lang:rust (sonnet): approve-with-changes, shared helper fixed; Delta approve. 50k+14k, 35 s.
