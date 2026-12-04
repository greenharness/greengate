# Full reviews: f12, each verb owns its flag list

Round 1 (sonnet):
- backend approve-with-changes (19k, 16 s): gate scope over values and words after `--` (high, accepted, reworded: values are consumed inside arms, so the gate never sees them); mutation for land and test_select (accepted, Mutation 1b); unix/tui left-out reason (rejected: holds once the gate scope is stated).
- lang:rust approve-with-changes (23k, 27 s): extract `refused_flag` shared by `run_sub` and the test (high, accepted); committed per-parser tests (accepted as listed-flags-accepted tests); land `=` forms (accepted); literal `VALUED` plus equality test (rejected: a second copy; the const fn writes each flag once); `slots` parser named (accepted).
- tui approve-with-changes (19k, 21 s): cross-verb case (accepted); pilot reads the first stderr line, USAGE scroll-off as a follow-up (accepted); `=` sentence wrong (accepted); rename of the private consts stated (accepted).
- unix approve-with-changes (19k, 21 s): cross-verb pilot against main (accepted, merged with tui 2); refusal and post-`--` cases (accepted, merged with tui 1); land not stripped at `--` (accepted).

Round 2 (sonnet, resumed):
- backend approve (28k, 10 s): all resolved; new low: the Picture shows only `slot` (carried into implementation).
- lang:rust approve-with-changes (28k, 10 s): finding 2 partly resolved: the land and test_select gates are covered only by the uncommitted Mutation 1b (low, carried: recorded in the Decision log at close); the promote gate must use the `--`-split name (carried).
- tui approve (24k, 7 s): build a main binary for the cross-verb comparison (carried: the installed 6.11.0 binary is the baseline).
- unix approve (24k, 8 s): all resolved.

Codex (gpt-5, high effort): approve-with-changes. `cargo test --lib slot_cmd land test_select` takes one filter: run three commands (medium, carried). The Non-goals call `changelog` presence-only, but its module has its own strict parser: defer it explicitly in the Resolution (medium, carried).
