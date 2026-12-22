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

2026-12-22, held before implementation. No code is written.

- Done: the plan `docs/plans/2026-12-22-ship-waits-for-required-contexts.md`
  (`90e53dc8e`), reviewed by the panel and codex, with its carried list.
- Blocker: relais run `starting-1` ended `blocked` before any worker, with
  `native_unpriced`: relais's machine config has no pricing entry for
  `claude-sonnet-5-6`, the model `sonnet` runs as. Only the person edits that
  config.
- Disk: the volume had about 2.4 GB free; `cargo test -p greengate-runtime -p
  greengate` failed with `No space left on device`. This worktree's `target`
  was deleted afterwards.
- Next, once both are fixed: run Phase 1 through relais (`task_type` feature,
  profile `default`), red test first. Write scope:
  `crates/greengate-runtime/src/{ship,forge,ship_run,ci_wait}.rs` and
  `crates/greengate/tests/it/ship.rs`.
- The fake `curl` needs a `branches/` answer, and the Forgejo `pulls/N` fixtures
  need `base.ref`, or existing tests break.
- A required entry using `[`, `{` or `\` is not waited for, so `ship` can still
  exit 12 before it posts: the Resolution must say so, as an exception to
  "Done when".
