# Full reviews: Display guards share one invisible-range table

## Round 1 (sonnet)

- backend: approve-with-changes (16k, 17 s). 1 blocking `adds=contract` (accepted); 2 medium pilot input → expected (accepted); 3 medium non-goal wrong about unchanged text, ZWJ (accepted); 4 low code-review reasons (accepted); 5 low two escape formats (covered).
- lang:rust: approve-with-changes (18k, 19 s). 1 medium neighbour code points (accepted); 2 medium newly escaped characters (accepted); 3 low doc comments (accepted); 4 low `display.rs` (accepted); 5 low split escape at 64 (accepted: the cut counts output and breaks before a whole escape).
- tui: approve-with-changes (16k, 18 s). 1 high ZWJ/ZWNJ decision (accepted: escape, Decision log); 2 medium doc comment (accepted); 3 low pilot expectation (accepted); 4 low sanitize/printable agreement (accepted, corrected in round 2).
- unix: approve-with-changes (15k, 18 s). 1 medium keep ZWJ/ZWNJ (rejected: trust prompt, consistency with printable and marker); 2 low 64-char cut test (accepted); 3 low pilot streams and exit (accepted).

## Round 2 (sonnet)

- backend: approve, then approve on the final body (27k). Low: state the pilot's exit code when run (carried).
- lang:rust: approve, approve on the final body (23k). Parity test loops the whole table (carried into implementation).
- tui: approve, approve on the final body (22k).
- unix: new medium: the parity line was false (`{:04x}` vs `escape_default`), applied; approve on the final body (21k). Low: the doc says ZWJ is escaped, not excepted (carried).
- architect (round 1 here): approve-with-changes (18k, 19 s): 1 medium public path (accepted); 2 low doc overclaim (accepted); 3 low journal row `shown` (carried: check the journal escape); 4 low release note names ZWJ (accepted). Final body: approve (20k).
- po (round 1 here): approve-with-changes (16k, 15 s): 1 medium who notices (carried); 2 medium rollback trigger (rejected: no release here); 3 low public path (accepted); 4 low release-note contents (accepted). Final body: approve-with-changes, no blocker; run the workspace tests (carried) (19k).

## Codex (final body)

approve-with-changes. 1 high: the runtime's `greenharness-slots` version minimum must name the release with the new API — rejected: the release commit raises it in lockstep (`8372be7a` bumped it 6.11.0 → 6.12.0). 2 medium: the refusal hint is two lines, not one — carried into implementation; the pilot records the actual output.
