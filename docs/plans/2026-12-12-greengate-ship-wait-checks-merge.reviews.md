# greengate ship: full reviews

Round 1 (sonnet-5-5, six seats, 16-24k tokens each): architect, backend, lang:rust, po, tui, unix, all approve-with-changes. Accepted findings applied; the rest rejected with a reason (ADR-0022 does not govern CI polling; `.amont-bak` rename vs delete; no `security` profile; GitHub-first release; `--quiet` and colour) or carried.

Round 2 (backend delta on body 7e8611c6): approve-with-changes, 5 findings, all medium or low, carried into implementation.
