# Full reviews: The Rust, Go and Python templates carry the mode job

All seats ran on sonnet.

## Round 1 (body 586d7c0bf4a8)

- backend — approve-with-changes (24k, 48 s). 1 blocking `adds=contract` (accepted); 2 medium byte cut under `LC_ALL=C` (accepted); 3 medium real-runner pilot (rejected: the first migration and t08 observe real runs); 4 medium remove the JS switch (rejected: t01 decided one labeller; `red-main labels` stays embedded for ticket-vision); 5 low docs on superseded runs and evicted cache (accepted); 6 low log size (rejected: only `.ci/baseline` is cached).
- lang:rust — approve-with-changes (22k, 34 s). 1 byte cut (accepted); 2 Go 1.24 JSON build failures, escaped quotes (accepted); 3 anchor `^test` (accepted); 4 `mkdir -p .ci` (accepted); 5 `red-main labels` known but unmarked, tested (accepted).
- platform — approve-with-changes (25k, 38 s). 1 high `mkdir -p .ci` (accepted); 2 required context in rnd (accepted, docs); 3 rollback line (accepted); 4 Go build-failure fixture (accepted); 5 tag behaviour correct (no edit).
- tui — approve-with-changes (20k, 26 s). 1 high Go step `tee` (accepted); 2 high help names one per line, 80 columns (accepted); 3 summary unset (rejected: already printed to stdout); 4 full id list in log (rejected: already one line per id); 5 python3 missing message (accepted).
- unix — approve-with-changes (19k, 28 s). 1 mkdir and `CARGO_TERM_COLOR=never`; 2 `LC_ALL=C`; 3 extractor temp and `mv`; 4 atomic writes, `save=true` last; 5 colour escapes; 6 exit codes and streams (all accepted).

## Round 2 (body 6c5a63c5afde)

- architect (first seat) — approve-with-changes (20k, 21 s). medium: name when `red-main labels` is removed (carried: t05); low: array length churn (carried); low: Goal names the JS switch (carried).
- po (first seat) — approve-with-changes (19k, 26 s). high: real-run acceptance (rejected, as backend 3); high: rollback trigger (accepted); medium: JS scope (rejected, as backend 4); medium: split Phase 1 (rejected: the mode job and the labeller ship together for a template to be copyable); low: wording (carried).
- backend — approve-with-changes (23k, 21 s). 1-6 resolved or rejection accepted; medium: Code review's architect reason (carried); low: Go pilot hedge (carried: go is installed, the pilot runs).
- lang:rust — approve-with-changes (15k, 11 s). All resolved; medium: Go below 1.24 (carried: the labeller reports `no failing test id (test step failure)`, never a pass); low: warning width test (carried); low: Rust compile error id (carried: none, as JS).
- platform — approve-with-changes (20k, 23 s). Resolved; medium: Go 1.24 floor wording (carried, docs); low: extractor exit kills the labeller (carried: the existing POST step posts `no status computed (label step failure)`).
- tui — approve-with-changes (19k, 15 s). Resolved; medium: pytest outcome without a pipe (carried, already so); low: `--color=no` (carried); low: extractor stderr message (carried).
- unix — approve-with-changes (20k, 19 s). Resolved; low: temp in the target's directory (carried); low: extractor exit (carried, as platform).

## Final (body 7ab3aadd1fd7)

- backend — approve (20k, 16 s). The rollback trigger resolved; low: also count a false green (carried: success needs the test step's own success, so a false green cannot come from the extractor).



## Codex final (body 7ab3aadd1fd7)

- codex — approve-with-changes. high: the blanket gating rule would break JS `sign` and `evidence` (accepted); high: test job permissions must keep `contents: read` (accepted); medium: clean control characters inside each extractor, multiline-name fixture (carried into implementation).

## Final backend (body c8423c59dcad)

- backend — approve-with-changes (22k, 21 s). Both Codex fixes resolved; medium: spell out the job-eligibility table (carried); medium: extractor cleaning in the body (carried); low: lang:go and lang:python profiles (carried: the extractors are shell and python snippets, not Go code); low: panel header (fixed, outside the body).
