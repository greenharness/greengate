# Full reviews (reference)

- backend: round 1 approve-with-changes (state file atomicity and expiry, placement visibility, tests, thresholds); round 2 approve-with-changes; delta asks for a named pilot. Carried into implementation: record a pilot in the PR body (below 0.5 local with the line and no fallback line; a held cluster placement in the 0.5-0.75 band).
- lang:rust: round 1 approve-with-changes (OnceLock and seam, atomic state, cargo filters, token reuse); rounds 2 and delta approve. Check `File::set_modified` against the pinned toolchain; `ratio5_milli` must return None when `available_parallelism` fails or `getloadavg` gives fewer than two values.
- tui: round 1 approve-with-changes (specify the line); round 2 and delta approve. Check `say!` goes to stderr and honours quiet before merge.
- unix: round 1 approve-with-changes (atomic write, stderr, unreadable cases, precedence); round 2 approve. Carried: the write and the mtime touch run inside the `get_or_init` closure.
