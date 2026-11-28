---
canonical: decisions:docs/plans/2026-11-28-warn-pass-not-stamped.md
phases: [1]
status: active
---

Slice: Phase 1, the amont part: a pre-push gate that passes under `warn`
records an hour-long `passed-under-warn` completion instead of a tree stamp;
`decide` honours a push stamp or a cluster proof only under `block`;
`run --stamp` matches and exits 4. Ticket f129.

## Code review

- amont: backend, lang:rust, unix (tui left out: one printed line, reviewed in the plan panel)
