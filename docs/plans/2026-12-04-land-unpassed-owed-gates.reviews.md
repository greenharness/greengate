# Full reviews: f34 land unpassed owed gates

See the plan at `docs/plans/2026-12-04-land-unpassed-owed-gates.md`.


- **architect** (sonnet): round 1 approve-with-changes (environment variable, not a flag; writer on followed paths; resolve scope); round 2 approve; final approve-with-changes (one medium: one typed reader for both sources, an owed gate with no record gets `unknown`).
- **backend** (sonnet): round 1 approve-with-changes (tui in code review; failure semantics of the file; step 0; always-emitted key; concrete checks); round 2 approve-with-changes (detached land sets no env var; rollback counts receipts); final approve-with-changes (medium: confirm record fields separate warned, failed and could-not-run; unseparated outcomes map to `unknown`).
- **language rust** (sonnet): round 1 approve-with-changes (file creation and cleanup; writer on every exit; read on exit 0 and 1; typed outcome); round 2 approve-with-changes (`DirBuilder` mode 0700 rather than a new `tempfile` dependency); final approve (low: a test that the variable is absent from gate environments).
- **po** (sonnet): round 1 approve-with-changes (step 0; detached and unknown cases; rerun hint; rollback metric; additive JSON); round 2 approve-with-changes (one-line versus summary contradiction; rollback denominator); final approve-with-changes (the open decision is stated; deferred and could-not-run records).
- **tui** (sonnet): round 1 approve-with-changes (line placement; next action; summary line; plain text; hidden flag; sorted names); round 2 approve-with-changes (summary-line wording); final approve-with-changes (summary-line wording, 80 columns, capped names).
- **unix** (sonnet): round 1 approve-with-changes (temp file cleanup and atomic rename; exit code on write failure; read on exit 0 and 1; control characters; vocabulary); round 2 approve (SIGTERM check); final approve (low: `kill -9` of land leaves a 0700 directory, accepted).
- **Codex** (gpt-6-astra, high): approve-with-changes. Two high findings, applied: the snapshot's outcomes live in `record_evidence` records, read after exit (verified at `rehearsal.rs:1140-1167` and `dispatch.rs:1831-1845`); cached completions use a typed reader with `unknown` on conflict. Third (medium) finding applied: remediation text removed from the line.


## Decision log

- 2026-12-04: outcomes come from the snapshot's `record_evidence` records, read by the waiter after the snapshot exits, filtered to records with `at` at or after the child spawn second. Records are keyed by tree, so this filter is the only way to tell this run's records from an earlier rehearsal of the same tree. Chosen over a dispatcher-to-waiter handoff (Codex finding 1) by the person. Gates on the early blocks (`dispatch.rs:1490`, `:1724`) have no record and read as `unknown`.
- 2026-12-04: `AnswerNeeded` (t22) exits 1 with `PrestageState::Failed`; `unpassed` stays empty on that path, because the answer line is the remediation.
- 2026-12-04: the temp directory uses `DirBuilder` mode 0700, not a `tempfile` dependency.
