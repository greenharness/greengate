+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# `ship` treats a required context that has not posted as pending

## Question

f85 (greengate#822) made `ship` read every page of a Forgejo head's combined status and wait while any listed context is pending. A required context that has not posted on any page is still invisible to `ship`: Forgejo then refuses the merge (exit 12) instead of `ship` waiting. Should `ship` read the branch protection's `status_check_contexts` and treat each required context that is absent from the statuses as pending?

## Look at

- greengate `ship`: `forgejo_checks` and `forgejo_status_argv` in the runtime forge code, and the `ship_run.rs` judgment of "all judged".
- The Forgejo branch protection endpoint `/repos/{owner}/{repo}/branch_protections` and its `status_check_contexts` field.
- f85's Resolution, which records this limit.

## Answer looks like

A test with a fake `curl` whose branch protection lists a required context that appears on no status page: `ship` waits (exit 75) and names the context, with no merge call. Then the fix.

## Done when

`ship` does not request a merge while a required context from the branch protection is absent or pending, and exits 12 only on a refusal that remains after every required context has posted success.

## Handoff

held: relais refuses every native run that routes to `sonnet` (`native_unpriced`): this machine's relais config has no `[[pricing.models]]` entry for `claude-sonnet-5-6`, and only the person edits that file.

2026-12-22: the commands are in relais follow-ups f296 (`hitl`); relais f295 (`afk`) removes the need once released and installed. Either one lifts this hold. No code is written. The reviewed plan and the full handoff are on the branch `prog/follow-ups/f90-ship-reads-branch-protection-contexts` (`3b128a1f0`). The disk shortage that handoff names has passed (35 GB free). To continue, from the greengate checkout: `relais programme relaunch follow-ups f90-ship-reads-branch-protection-contexts`.
