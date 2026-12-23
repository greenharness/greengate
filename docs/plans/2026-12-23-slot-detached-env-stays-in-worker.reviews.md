# Full reviews: f95, the detached marker stays in the worker

Plan: `2026-12-23-slot-detached-env-stays-in-worker.md`. All seats ran on sonnet.

## Round 1 (body f49951e8e92f)

- **backend**: approve-with-changes, 39k, 38 s.
  1. [medium] Behaviour omits the new refusal: a nested `slot run --wait` above 570 s under `--detach` exits 2 after the change, even under a held slot (cap at `slot_cmd.rs:992` before the nested check at `:1016`). Accepted.
  2. [medium] The suite run under `--detach` cannot detect a missing `env_remove`, since `configure` strips the variable. Add a direct probe with the built binary. Accepted.
  3. [low] Tag the printed marker and assert the final exit line. Accepted.
- **lang:rust**: approve-with-changes, 47k, 444 s.
  1. [medium] The Findings bullet is wrong: the 570 s cap reads `Caller` before the nested test. Accepted.
  2. [low] Run the suite with the `spawn` change before changing `configure`. Rejected: the direct `marker=` probe proves the `spawn` change without ordering the edits.
- **tui**: approve-with-changes, 32k, 33 s.
  1. [medium] The same refusal, to state in Findings, Behaviour and the changelog. Accepted (merged with backend 1).
- **unix**: approve-with-changes, 35k, 44 s.
  1. [medium] The same refusal, in Behaviour and the changelog. Accepted.
  2. [low] A direct probe of the command's environment. Accepted (merged with backend 2).
  3. [low] Pass the binary to `sh` as a positional argument; assert `slot run exited 75`. Accepted.

## Round 2 (body b332ca9a112c)

- backend: approve, all resolved, 45k, 8 s.
- lang:rust: approve, 1 resolved, 2 rejection upheld, 49k, 7 s.
- tui: approve, resolved, 36k, 8 s.
- unix: approve, all resolved, 38k, 7 s.

## Codex (final)

Verdict: approve. No additional findings; would measure the regression's `marker=unset`, the 4 s ceiling and exit 75, its failure with only the production `env_remove` removed, and the suite under the detached launcher.
