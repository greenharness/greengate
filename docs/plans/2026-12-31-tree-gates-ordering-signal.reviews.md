## Full reviews (reference)

- backend (sonnet): round 1 approve-with-changes, 4 findings (stale pid, reap is not thread end, mutant can survive, picture); round 2 approve-with-changes, 1 low (mutant must fail because the gate was skipped), carried. 61k + 45k tokens, 72 s + 36 s.
- lang:rust (sonnet): approve-with-changes (stale pid, mutant), then approve. 46k + 35k tokens, 64 s + 33 s.
- tui (sonnet): approve-with-changes (stale pid, say why on expiry, suite scope rejected), then approve. 31k + 44k tokens, 41 s + 25 s.
- unix (sonnet): approve-with-changes (stale pid, remaining margin), then approve. 43k + 22k tokens, 56 s + 38 s.
- codex: approve, no new finding.
