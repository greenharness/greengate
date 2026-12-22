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
