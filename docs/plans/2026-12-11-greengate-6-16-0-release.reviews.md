# Full reviews: Greengate 6.16.0 release

Panel seats ran on sonnet; rounds 1 and 2 on 2026-12-11.

## backend

Round 1, approve-with-changes (19k tokens, 26 s). Round 2, approve (26k, 12 s).

1. medium, accepted: the Phase 2 gate rested on another session's word, never waited for CI on the merge commit, never checked #684 is inside it.
2. medium, accepted: `brew upgrade` without `brew update`, no PATH check, "install time" undefined.
3. low, accepted: verify every published crate, not only `greenharness-slots`.
4. low, rejected: the trailing arrows in Verification are the template's observed-result slot.
5. low, accepted with no edit: merge candidates 2+3 and 3+4 save no pull request.

Round 2, low, carried into implementation: the `Cargo.lock` grep for 6.15.2 assumes no third-party crate at that version.

## lang:rust

Round 1, approve-with-changes (19k, 20 s). Round 2, approve (22k, 6 s).

1. medium, accepted: name how `Cargo.lock` is rewritten (`cargo update -w --offline`).
2. medium, accepted: anchored greps, and a check that 6.15.2 is gone.
3. low, rejected: trailing arrows (as above).
4. medium, accepted: CI green on the merge commit before the tag.
5. low, accepted: tag the merge sha explicitly.
6. low, accepted: poll the detached run's log.

## tui

Round 1, approve-with-changes (14k, 13 s). Round 2, approve (18k, 9 s).

1. medium, accepted: wait for the exit line of the detached run.
2. medium, accepted: define the install time, in UTC.
3. medium, accepted: `brew update`, and stop on a wrong version.
4. low, rejected: trailing arrows (as above).
5. low, rejected: a fenced transcript format for results.

Round 2, low, carried into implementation: keep the live check's stderr in a file instead of discarding it.

## unix

Round 1, approve-with-changes (15k, 19 s). Round 2, approve (18k, 7 s).

1. medium, accepted: capture stdout alone, poll the log.
2. medium, rejected: a pipe-timing check of the detached child is t39's tests' job.
3. medium, accepted: `brew update`, `brew info`, `command -v` under the brew prefix.
4. low, accepted: retry registry reads for up to 5 min.
5. low, rejected: trailing arrows (as above).

## codex

One run after round 2, approve-with-changes. Both findings are medium, so both are carried into implementation and the body is unchanged.

1. medium, carried: the release publishes five crates (`greengate-fleet` too, `scripts/publish-crates.sh`), and the release holds 14 assets (both archive families for six targets, `greenharness.toml`, `SHA256SUMS`); verify all of them.
2. medium, carried: a guard refusal for missing evidence is recovered by letting main CI finish and re-running the same release (`scripts/ci-release-gates.sh`); only a change to the tagged content needs 6.16.1.
