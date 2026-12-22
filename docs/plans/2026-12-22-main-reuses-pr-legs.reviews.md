# Full reviews: main reuses a pull request's legs

- backend (sonnet): r1 approve-with-changes (69k, 174 s), r2 approve-with-changes (69k, 157 s), final body approve-with-changes with one blocker (unresolved version suffix, fixed; 51k, 83 s), delta approve (29k, 52 s).
- lang:rust (sonnet): approve-with-changes twice (79k 96 s; 70k 76 s).
- platform (sonnet): approve-with-changes twice (64k 101 s; 56k 111 s).
- unix (sonnet): approve-with-changes twice (67k 113 s; 48k 118 s).
- tui (sonnet): approve-with-changes twice (49k 82 s; 32k 49 s).
- codex: approve-with-changes, 2 high/medium (2 min 16 s).

## Carried into implementation

- Template `reuse` steps get `timeout-minutes` and `continue-on-error`; a test holds each job timeout above its steps'.
- Stop procedure: hold releases until the gate runs and passes on main; where the fix changes no declared input, remove the bad note from each tree (`git notes --ref greensummit remove <tree>`, push the ref).
- The running line adds `not reused:` only on a push to main, naming `the reuse step gave no answer` or `reuse is off` when there is no summary; Verification also covers the off variable, the Windows record condition and the derived workflow path.

## Not taken

- Codex: a `workflow_dispatch` full-replay audit path. A new contract in greengate and four templates, outside this ticket; left over as a follow-up.
- backend: withhold a template record when a signature skipped a check (ADR-0110 allows it); drop the version-form stop rule (the ticket asks for it).
