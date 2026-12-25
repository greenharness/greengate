+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The `sign evidence` GATE hint under a Windows runner's Git Bash is unchecked

## Question

f80 (greengate#812) made a copied `sign evidence` step without `GATE:` stop with a hint naming `GATE` and `ci-main-<family>`. Its test `the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset` failed on the Windows runner with empty stderr from its `bash`, so it was gated `#[cfg(unix)]`, and Windows CI no longer runs it. Nobody checked whether the hint prints under Git Bash. The old body's `unbound variable` failure was also checked only by reading, not by running it. Does the hint print under a Windows runner's Git Bash, and does the old body fail as stated?

## Look at

- greengate `ci_snippets` tests: `the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset` and its `#[cfg(unix)]` gate.
- The `sign evidence` block in the `ci-snippets` marked block, and the eight template copies under `templates/ci/`.

## Answer looks like

Run the `sign evidence` block with `GATE` unset under a Windows runner's Git Bash (a Windows CI job, or a Git Bash run on the runner), and record its stderr. If the hint prints, remove the `#[cfg(unix)]` gate so the test runs on Windows CI. If it does not, make the block print the hint under Git Bash, then un-gate the test. Record the observed stderr of the old body with `GATE` unset.

## Done when

`the_sign_evidence_block_stops_with_a_hint_when_gate_is_unset` passes on the Windows CI runner without `#[cfg(unix)]`, or the ticket's gist names the observed Git Bash stderr and why the gate stays.

## Resolution

gist: the `GATE` guard was a bash syntax error with `GATE` set and garbled with it unset; reworded without the apostrophe, and its tests run on Windows under Git Bash.

The hint as f80 wrote it did not work anywhere. The apostrophe in `in this step's env`, inside `"${GATE:?…}"`, opens a quote: with `GATE` set the block stopped with `syntax error near unexpected token ';;'` (exit 2, macOS bash 3.2.57 and 5.3.20), and with `GATE` unset the message ran on into the script. No tag contains that commit, so no release shipped it.

Observed on a Windows runner (actions run 51046096308, a temporary probe branch), Git Bash 5.3.20, `GATE` unset:

- f80's body: `/usr/bin/bash: line 3: GATE: set GATE: ci-main-<family> (rust, go, python or js) in this steps env}"`, followed by the script.
- The body before f80: `/usr/bin/bash: line 5: GATE: unbound variable`.

f80's test saw an empty stderr there because `Command::new("bash")` started `C:\Windows\System32\bash.exe`, the WSL launcher, which writes "no installed distributions" to stdout.

The guard now says `in the env of this step`, in the embedded snippet and the eight templates. The test lost its `#[cfg(unix)]`, runs Git's `bin/bash.exe` on Windows, and a second test runs the block with `GATE` set. The pull request's `windows` job is the run that proves both there.
