# Full reviews: Build the R&D project mode

All seats ran on sonnet, round 1 in parallel, round 2 resumed with the diff.

## Round 1 (body 09ada2849a72)

- **architect** approve-with-changes (22k, 42 s): cache baseline degrades (accepted); audit job on an rnd PR (accepted); one snippet with amont.conf fallback and a fixtures test (accepted); test-gate list once in ProjectMode (applied); PR head can switch its own mode (decided: base and head both rnd); statuses permission (accepted).
- **backend** approve-with-changes (23k, 38 s): PR switching itself to rnd (accepted, base-and-head rule); inbox not idempotent (accepted); cache failure handling (accepted); thin verification (accepted as fixture runs plus ticket-vision's real run); phase order and rollback (accepted as a Phase 4 note and a Decision-log line); CI ignores amont.conf (rejected: the snippet now honours it); no numbers (rejected: t10 measures).
- **lang:rust** approve-with-changes (20k, 24 s): name per-behaviour tests (accepted); where the drop is computed and the files it touches (applied); closed enum with Default=Maintenance (accepted); json `mode` always emitted (accepted); release ordering and minor bump (accepted).
- **platform** approve-with-changes (22k, 31 s): red main could post green (applied); statuses write permission (applied); anchored reading (accepted); cache baseline (accepted); PR-controlled mode (accepted); audit job on PRs (accepted); scratch dry run (accepted as local fixtures plus the real run).
- **po** approve-with-changes (19k, 22 s): Outcome and rollback (rejected: Outcome is filled at close; rollback in the Decision log); phase order (accepted); checkable main-run criteria (accepted); vitest assumption (rejected: ticket-vision's `test` is `vitest run`); who benefits (rejected).
- **tui** approve-with-changes (19k, 29 s): untrusted declared mode named in list (applied); failure description with next command and a wait message (applied); short sha and still-failing ids (accepted); line width (rejected: follows announce_skips); filed-line print (applied).
- **unix** approve-with-changes (19k, 26 s): stderr for the skip line (rejected: announce_skips prints on stdout today); inbox write safety (accepted); bash pipefail and JSON via node (accepted); PR-controlled mode (accepted); exit codes (rejected: the broken-line path is shared).

## Round 2 (body 6ab41b6d8341)

- **backend** approve (31k, 18 s): all resolved; lows carried: describe the inbox line "as posted"; the skill names the template as the snippet's source; the Picture's PR box mentions the skipped audit job.
- **architect** approve (29k, 14 s): lows carried: name lib.rs as the home of configured_skips; how the audit job learns the mode; Forgejo status-post permission checked on the real run.
- **unix** approve (23k, 14 s): low carried: define "base" (the PR's base sha at run time) the same way in the template and the skill.
- **lang:rust** approve-with-changes (27k, 16 s): medium carried: fetch the base commit explicitly, a failed read means maintenance, tested both ways; lows carried: test the untrusted banner; note that a PR removing rnd is judged maintenance.
- **platform** approve-with-changes (28k, 15 s): medium carried: the audit job learns the mode through `needs:` on a small mode job, or runs advisory; lows carried: fetch the base by sha; a 30-minute wait limit.
- **po** approve-with-changes (24k, 12 s): medium carried: a Phase 3 check that a red main files one inbox line and still merges; lows carried: the switch PR itself runs full CI; verify the untrusted banner.
- **tui** approve-with-changes (24k, 13 s): medium carried: `no report` description points at the run summary; lows carried: print the wait line once per state change, 30 minutes; summary line `mode: maintenance (base does not declare rnd yet)`.

Carried into implementation: 11 findings, listed above.
