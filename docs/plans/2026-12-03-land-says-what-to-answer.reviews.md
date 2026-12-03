# Land says what to answer: full reviews (reference)

All seats ran on sonnet; Codex on its default model at high effort.
`greenbelay plan-review record` and `plan-apply` could not find this
ticket agent's transcript, so the accepted patches were applied by hand.

## backend

- Round 1, approve-with-changes (18k, 20 s). Accepted: `adds=contract`
  and named consumers; a concurrent writer is a stated limit; detached
  verification. Rejected: dedup changes stamps (stamps bind tree and gate
  id); other worktrees re-trust (trust is shared local config); a contract
  profile reason (`architect` added); production numbers (the status word
  is the observable).
- Round 2, approve-with-changes (21k, 15 s). Carried: non-unix identity
  claim is unix-only; a trust/agents-md verification line.
- Round 2 after the architect and po highs, approve (21k, 16 s). Carried:
  the follow-up filing step as a phase step; a long-tag check; a vitest
  bad-file case.
- Round 2 after Codex's high, approve-with-changes (21k, 17 s). Carried:
  say the tag is shell-quoted; the vitest case in Verification.

## lang:rust

- Round 1, approve-with-changes (29k, 34 s). Accepted all six: last line
  from `again`; bad ids in the request and `run_rust`'s signature; identity
  read before `last_rehearsal()` with unit tests; `cfg(unix)` inode with a
  fallback; `write_atomic` failure as a limit; the `full` test is a guard.
- Round 2, approve (15k, 8 s). Carried: a stale request with failing
  tests exits 1, end to end.

## tui

- Round 1, approve-with-changes (15k, 18 s). Accepted: stderr only, the
  verdict kept, `--json` parses; the line from `again`; the request file
  named in the line above; the changelog names exit 5; detached and
  `--json` verification. Rejected: an "another gate failed" note (land
  cannot tell from the file).
- Round 2, approve-with-changes (18k, 15 s). Carried: no inserted newline;
  the first line split so the path is not wrapped; changelog says do not
  retry without an answer.

## unix

- Round 1, approve-with-changes (16k, 23 s). Accepted: consumers named and
  changelog; side-channel limits; streams; table position; a signal wins.
  Not taken: an env flag on rehearse (the hook in between keeps only pass
  or fail).
- Round 2, approve-with-changes (18k, 14 s). Carried: never wrap the last
  line (implemented: it is one line, however long the tag).

## architect

- Round 1, approve-with-changes (19k, 13 s). Accepted (high): the
  follow-up is filed before the tag; a `code_of_word` unit test. Carried:
  the identity API lives in `test_select.rs` (implemented). Rejected: keep
  the verdict last (the ticket requires the last line to name the answer
  file; no parser of land's last stderr line exists in greenbelay or
  relais). Carried: a test per bad-answer path.

## po

- Round 1, approve-with-changes (16k, 20 s). Accepted (high): the
  follow-up before the tag. Rejected (high): a post-release measure and
  rollback section (the programme's t10 owns the after-measure; land
  receipts record each status). Carried: split the phase.

## codex

- approve-with-changes. Accepted (high): a `warn` selector's request must
  not turn another gate's failure into `answer-needed` (dispatch.rs keeps
  going after a failed `warn` gate); land now also requires a blocking
  `pre-push-test-selected`. Carried (medium): shell-quote the tag in
  `again` (implemented, through the existing `shell_word`).
