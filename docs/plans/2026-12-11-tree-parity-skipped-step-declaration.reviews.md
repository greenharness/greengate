# Full reviews (reference): tree-parity compares a skipped step's declaration

## Round 1 (body daa75fabbf78)

- backend, approve-with-changes (17k, 17 s): 1 several declarations or a missing manifest (accepted as "first blocking line", per lang:rust 3); 2 pin the greenbelay pilot (accepted); 3 why no warning on this repo (accepted); 4 merge Phase 2 into Phase 1 (accepted).
- lang:rust, approve-with-changes (33k, 34 s): 1 [high] `normalize_command` does not drop NOISE (accepted); 2 `main.rs` unchanged (accepted); 3 first blocking line, `lineno` optional (accepted); 4 `is_simple` (accepted); 5 shared js helper (accepted); 6 `parse_of` Scope leak (accepted as a note).
- tui, approve-with-changes (14k, 12 s): 1 multi-line warning (rejected: one `file:line: what` line per Problem); 2 next step in the text, 3 order, 4 `files` suffix, 5 commands as written (accepted).
- unix, approve-with-changes (16k, 14 s): 1 stderr, exit code unchanged (accepted); 2 sanitize (accepted); 3 pilot captures streams (accepted).

## Round 2 (body 38c1603b25eb)

- backend, approve-with-changes (22k, 15 s): self-pilot proves little, decision-log wording, name the helper move — carried into implementation.
- lang:rust, approve (37k, 11 s): verify the self-pilot claim — carried.
- tui, approve (18k, 7 s): docs say there is no per-step suppression — carried.
- unix, approve (19k, 7 s).

## Codex (final, body 38c1603b25eb)

- approve-with-changes: 1 [high] shell quoting: equal text can differ in argv (accepted, applied); 2 [medium] the commit gate skips cargo-test here, run the suite explicitly (carried: Verification runs it by hand).

## Delta after Codex (body 7b5bde5afb33)

- backend, approve-with-changes (25k, 11 s): add `{`, `}`, `#`; a negative test with `,` and `=`; note the built-in check ignores quoting — carried.
- lang:rust, approve (40k, 14 s): `{`/`}`/`#` (low) — carried; the duplicate-line note resolved.
- tui, approve (19k, 6 s): say "shell syntax" when the texts are equal — carried.
- unix, approve-with-changes (21k, 10 s): [medium] `{`, `}`, `#`, newline — carried (a block scalar `run: |` is already refused).
- Note: the plan's `\\` in the deny-list span means one backslash.
