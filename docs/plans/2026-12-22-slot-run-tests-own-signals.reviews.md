# Full reviews: f86

## Full reviews (reference)

- backend: round 1 approve-with-changes (ticket verdicts, inferred load verdict, loaded run, nohup command), 41k, 63 s; round 2 approve, 34k, 114 s.
- lang:rust: round 1 approve-with-changes (regression test, extern placement), 38k, 91 s; round 2 approve, 49k, 22 s.
- unix: round 1 approve-with-changes (nohup command, SIGINT `&` limit), 41k, 80 s; round 2 approve, 28k, 39 s. Carried: the re-run test passes `current_exe()` as the `sh` `$0` operand.
- tui: round 1 approve-with-changes (nohup log), 18k, 15 s; round 2 approve, 15k, 6 s.
- codex: approve-with-changes. Carried: the queued-signal test holds the slot with `hold_the_slot` (released after the assertions), not `sleep 6`.
