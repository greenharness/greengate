# Full reviews: f24 rustdoc private links

## Round 1 (sonnet)

- backend, approve-with-changes (16k, 15 s). (1) The `Documenting` check was unreliable: accepted, the recipe now prints a header. (2) Land as one PR: accepted. (3) Close the ticket only after CI: rejected, because merge-when-green merges only on green. (4) Toolchain components: needed no edit.
- lang:rust, approve-with-changes (18k, 19 s). (1) The stale comment is in `ci.yaml` too. (2) Record the regression run in the PR body. (3) The exact Make line. (4) A `rust_covered` line. All accepted.
- architect, approve-with-changes (16k, 15 s). (1) Fix both comments. (2) The crate list is written twice: each comment now says it must match. (3) State the gate's scope. (4) `rust_covered`. All accepted.
- po, approve-with-changes (14k, 16 s). (1) "EXACTLY these three" is in `ci.yaml`, not in the `Makefile`. (2) Record the regression run in the PR body. (3) Name the step and state the scope. (4) The follow-up's done condition. All accepted.
- tui, approve-with-changes (14k, 12 s). (1) Echo header and exact line. (2) Check for the header. (3) The regression run names file:line. (4) The follow-up carries the command. All accepted.
- unix, approve-with-changes (14k, 15 s). (1) Comments and position: accepted. (2) Inline assignment: accepted. (3) stderr and stdout: accepted. (4) The attestation path: rejected, because only the CI job signs ci-rust.

## Round 2 (sonnet, resumed)

- backend, approve-with-changes (21k, 7 s). Round 1 resolved. New [medium]: the regression row's `2>/dev/null` discards the stderr it checks. Carried into implementation: capture stderr to a file.
- lang:rust, approve-with-changes (21k, 9 s). Same finding, [low]; carried. Also noted no `.cargo/config` check; none exists (checked).
- architect, approve (19k, 5 s).
- po, approve (17k, 7 s).
- tui, approve-with-changes (16k, 7 s). Same regression-row finding, [low]; carried.
- unix, approve (17k, 7 s).

## Codex (high)

- approve-with-changes. (1) [medium] Make `Refusal::Bare` and `journal_path` self-contained once their links go. Carried into implementation. (2) [low] The follow-up must also measure `greengate-fleet`. Carried into the follow-up text.
