+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The same-second `since` collision in land's outcome reader

## Question

Land's outcome reader keeps run records with `at >= since`, where `since` is the pre-stage's start second (`land_outcomes.rs`, `window`). A record from an earlier run in the same second as the pre-stage counts for this land. The collision is documented at `since` but not pinned or narrowed. Is a finer clock (milliseconds, a run id) worth it, or should a test pin today's behaviour?

## Look at

- `crates/greengate-runtime/src/land_outcomes.rs`: `window`, the `since` parameter and its doc comment, `run_records_are_filtered_by_gate_and_since`.
- The plan's decision log: the time-filter route (2026-12-04) and the carried backend finding.

## Answer looks like

Either a narrower key with a test where two runs share a second and only the land's own counts, or a test that pins the same-second rule with a comment saying why it is accepted.

## Resolution

gist: the same-second rule is accepted and pinned, not narrowed; a finer key would change the record format for a sub-second window.

A record at `at == since` counts for this land. The `window` doc comment says why it is accepted, and `a_record_in_the_start_second_counts_for_this_land` pins it.
