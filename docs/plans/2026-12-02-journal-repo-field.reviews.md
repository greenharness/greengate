# Full reviews: journal repo field

Round 1 (sonnet): backend approve-with-changes (path as contract, 0700, budget cutover, row size, merge phases, verification); lang:rust approve-with-changes (create dir, pure path fn, legacy budget read, dir==dir(), per-row-builder tests); unix approve-with-changes (relative XDG ignored, single write, escaping, stderr warning); tui approve-with-changes (docs for two files, stderr warning).
Rejected: stderr warning on journal failure, because the journal is best-effort and silent today.

Round 2: backend approve-with-changes, lang:rust approve-with-changes. Carried into implementation: legacy-read removal note, growth numbers in docs, canonical repo path, promote_refused in Verification, escaping and concurrent-append tests, legacy and both-file budget tests, DirBuilder 0700 only on the new directory, Picture names `journal_path_in`.
