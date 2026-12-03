# Full reviews: An rnd release reuses main's evidence

All seats ran on sonnet. `greenbelay plan-review record` could not find the
reviews (the panel ran in a programme ticket agent's side transcript), so the
ledger has no rows for this plan.

## Round 1

- **backend** (approve-with-changes, 21k, 24 s): 1 blocking `adds=contract` (accepted); 2 high, real-system proof only on success, assert template wiring (accepted for the templates; the live refusal stays a stub test); 3 medium, expected values (accepted); 4 medium, 50-commit window, any success wins, API errors (accepted); 5 low, observability (rejected: the refusal carries the waited seconds).
- **lang:rust** (approve-with-changes, 22k, 27 s): shallow tag checkout needs `git fetch --depth=50` (accepted); test knobs (accepted, as the function's arguments); job-level assertions in `ci_templates.rs` (accepted); name array (accepted); stub `curl` PATH and URL recording (accepted); minor bump (accepted).
- **platform** (approve-with-changes, 29k, 44 s): runner slot starvation (rejected: KEDA ScaledJob, one pod per job); Phase 4 is a real release (accepted, without a person's confirmation: the programme's approval covers it); revert text names both files (accepted); 401/403/404 refuse at once (accepted); history via fetch (accepted); wait margin (accepted).
- **tui** (approve-with-changes, 18k, 21 s): per-poll line (accepted); a hint per refusal case (accepted); API code and endpoint (accepted); full sha on two lines (accepted); revert names the file (accepted).
- **unix** (approve-with-changes, 17k, 20 s): streams and exit codes (accepted); `--max-time`, clock deadline, 401/403/404 (accepted; SIGTERM trap not adopted, nothing to clean); token on stdin (accepted, `curl -K -`); fetch (accepted); tests (accepted).

## Round 2

- **backend**: approve-with-changes; a PR-head candidate never gets a status, so "terminal on every candidate" could not hold (fixed: first-parent candidates only, `git merge --no-ff` fixture); then the Version bump paragraph contradicted it (fixed); bound to the final body.
- **lang:rust**: approve; carried: assert the token is absent from argv (folded into Verification), a bounded-elapsed test (carried).
- **platform**: approve; carried: record the tag-to-evidence wait (folded into Phase 4).
- **tui**: approve; carried: usage message names the variable, hint wording.
- **unix**: approve-with-changes; carried: exit 3 for an API refusal (low, not adopted in the body).
- **architect** (round 1, approve-with-changes, 22k, 40 s): carried: t17 must re-sync the ticket-vision copy; maintenance releases do not reuse main's evidence yet, a narrowing of ADR-0094's "in both modes" to record as a follow-up; signed evidence as a ticketed follow-up.
- **po** (round 1, approve-with-changes, 18k, 41 s): measurement folded into the Phase 4 check; `[skip ci]` refuses at once (accepted); carried: Phase 3's dependency on the release, a rollback rule after 5 releases.

codex: not installed.
