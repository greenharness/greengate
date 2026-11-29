# Full reviews: audit-js branch run judges shipped ids

## Round 1 (all sonnet)

- backend: approve-with-changes (33k, 22 s). 1 high npm --omit=dev may read package.json: key it (accepted). 2 high old branch records replay the whole-tree verdict (accepted, via key change). 3 medium cost numbers (accepted). 4 medium replay loses dev-only line (accepted as documented). 5 low python wording test (accepted). 6 low pilot expected output (accepted).
- lang:rust: approve-with-changes (37k, 32 s). 1 high package.json in js inputs (accepted). 2 high old records (accepted). 3 medium dev_only not stored (accepted as documented). 4 medium unanswered --prod test (accepted). 5 low drop `release` binding (accepted).
- tui: approve-with-changes (25k, 17 s). 1 high could-not-audit line (accepted). 2 medium order (accepted). 3 medium progress line (rejected: no new output). 4 medium second line for rust/python (accepted). 5 low width/ANSI (rejected: plain stderr already).
- unix: approve-with-changes (26k, 20 s). 1 high complete:false on unanswered --prod (accepted). 2 medium per-call timeout (accepted). 3 medium old records (accepted). 4 low unanswered test (accepted). 5 low stderr (rejected: common::warn writes stderr).

Ledger record: `greenbelay plan-review record` exit 1 (no transcript found for this ticket agent's session).

## Round 2

- backend: approve-with-changes (40k, 14 s). Carried into implementation: npm "may read" wording (low); complete:false also applies on a tag, so the Non-goals' "release path untouched" is wrong there (medium; implementation notes it in CHANGELOG and tests the tag); picture line (low).
- lang:rust: approve-with-changes (42k, 14 s). Carried: tag-side assertion for the unanswered test plus CHANGELOG (medium); warn once per project (low).
- tui: approve (30k, 8 s). Carried: no progress line during the re-audit (low).
- unix: approve (29k, 7 s). Carried: key from tracked files, sorted (already so in key_material).

codex: not installed.

## Codex final review

- codex: approve-with-changes. 1 high: a filename in the key cannot retire records of a tree without that file, and release keys ignore `inputs_of` (accepted: a `split` line in both audit-js keys). 2 medium: a mixed project names no dev-only ids (carried into implementation: whole-tree ids minus production ids). 3 high: record tests through `push_check`'s synthetic oid never record (accepted: hook tests with real commits).

## Backend re-run after Codex

- backend: approve-with-changes (42k, 8 s). Codex edits resolved. Carried: Non-goals' "release path untouched" is now wrong in two places (unrecorded unanswered split, `split` key line), noted in the CHANGELOG; npm "may read" wording; picture line; a mixed-project test.
