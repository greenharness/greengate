# Full reviews: host slots light lane

Round 1 (all approve-with-changes): backend 8 findings (22k tokens, 26 s), architect 5 (23k, 29 s), tui 5 (19k, 18 s), po 6 (18k, 22 s), rust 6 (26k, 27 s), unix 6 (19k, 23 s). Accepted and applied: all but backend's picture finding and tui's threshold-header finding.

Round 2 (all approve-with-changes, every round-1 finding resolved), carried into implementation, not applied:
- backend: `cpu_busy` sample bounds (reuse under 250 ms, discard over 10 s); ADR numbers follow ship order.
- architect: light leases must add 0 to the `holder_jobs` allowance so they never raise `load_limit`; the Overlap paragraph names no owner of the shared journal reader.
- po: trim Phase 0 to a plain table and exit 0/1 (`--json`, `--check` later); a numeric Phase 2 rollback (peak heavy holders over cores).
- tui: `--check` failed gate gets its own exit code 3; print one line when the light lane is full; name the quiet flag `slot run` honours.
- rust: take the light lease under the admission `try_lock` (race test); delta sample only when 200 ms to 5 s old; `costs.json` write uses `try_lock` and skips on contention.
- unix: `--check` exit 3; discard samples older than 5 s; print the light-lane line only under `--verbose`; `setpriority` in `pre_exec`.
Conflict to settle in implementation: po wants less in Phase 0, tui and unix want exit code 3 and richer output.
