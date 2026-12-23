+++
type = "research"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Check whether slot run --detach ignores SIGINT

## Question

From greenbelay's ornery-bluff run (greenbelay PR #644). Four worktree signal tests in greenbelay (`tests/worktree.rs`) failed in a detached `greengate slot run --detach` run and passed in the foreground. They fail when the runner ignores SIGINT. Does `greengate slot run --detach` start its command with SIGINT ignored? If it does, restore the default SIGINT disposition before exec. The cause is not confirmed.

## Look at

- The `slot run` code path with `--detach` in greengate: find where the child is spawned and whether its signal dispositions are set before exec.
- `tests/review_brief.rs` in greenbelay, which resets SIGINT to its default before exec; the same pattern is the reference fix.
- Greenbelay's `tests/worktree.rs` signal tests (`a_sigint_during_start_fetch_…`, `a_sigint_during_finish_fetch_…`, `a_refused_removal_keeps_the_tree_and_names_the_recovery`, `an_interrupt_during_bootstrap_…`) and the open greenbelay ticket t99, which holds the same failures.

## Answer looks like

A written yes or no: whether a `slot run --detach` child starts with SIGINT ignored, with the evidence (the inherited disposition read from the child, for example its `SigIgn` line in `/proc` or the `ps`/`sigmask` equivalent on macOS). If yes, a fix that restores the default SIGINT before exec, with a test, merged. If no, the Resolution names the real cause of the greenbelay failures or points to t99.
