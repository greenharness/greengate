+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A slot run whose parent died keeps running

## Question

Two `greengate slot run` holders from 2026-11-26 were still alive on
2026-12-02, five days later, parented to pid 1, from a worktree that no
longer existed (`amont-wt-hsa-t13/target/debug/greengate`). They were the
holder fixture of `a_session_moves_its_own_waiting_job_to_the_head`
(`crates/greengate/tests/it/slot_run.rs`): a shell that loops until a
`release-holder` file appears. The test writes that file from a `Drop`
guard, which covers a failed assertion but not a SIGKILL of the test
process (a `cargo test` timeout, a memory-pressure kill). Should
`greengate slot run` exit, and release its slot, when its parent is gone,
so no caller's cleanup is the only thing standing between a kill and a
holder that loops forever?

## Look at

- `crates/greengate-runtime/src/slot_cmd.rs`, `run`: where the child is
  spawned and waited on.
- `crates/greengate/tests/it/slot_run.rs`, the `release-holder` fixture and
  its `Release` guard.
- t21 (a slot run waits past a stall) for the waiting side's rules.

## Evidence

- `ps` on 2026-12-02 00:40: pids 44948 and 98524, started 2026-11-26 18:45
  and 17:39, `PPID 1`, each with its `sh -c while [ ! -e "$0" ] …` child.
  Writing the `release-holder` file they waited for ended both.
- They held a slot in their own scratch directory, never a host slot: the
  cost was two shells polling every 100 ms for five days. A holder spawned
  against the host directory the same way would have held a host slot for
  as long.

## Answer looks like

- A `slot run` whose parent process exits ends its child, releases the
  slot and exits, journalled as a release; a test pins it with a parent
  that is killed with SIGKILL.
- Or the decision that the caller owns the lifetime, recorded with why,
  and the test fixture made to die with its parent (`kill -0 $PPID` in the
  loop, or the holder in a process group the test kills).

## Resolution

gist: a `slot run` whose parent exits, or that gets SIGTERM or SIGHUP, stops its command and frees its slot (`released`), or leaves the line (`orphaned`) while it waits; `nohup` keeps the old lifetime.

The run owns its lifetime, not the caller: a caller killed with SIGKILL runs
no cleanup, so the rule lives in the run. Plan
`docs/plans/2026-12-04-slot-run-exits-with-parent.md`, reviewed by the panel
(backend, lang:rust, tui, unix).

- "Parent gone" is `getppid()` changed since the top of `slot_command` (a
  subreaper adopts under its own pid). Running, the run sends the command
  SIGTERM (or the signal it got), SIGKILL after 2 s, drops the lease and
  exits with the command's status. Waiting, it leaves the line, journals
  `orphaned` and exits 129 (128 + signal when signalled), running nothing.
- Off when the run starts with SIGHUP ignored (`nohup`) or ppid 1. Not
  detected: a parent that dies before the first read (start-up only).
- Every stderr line after the wait starts ignores EPIPE, so a dead parent's
  pipe cannot panic the run before its lease drops.
- The promote fixture's `Release` guard is no longer the only cleanup: its
  holder now ends when the test process is killed.
- Follow-up left as a non-goal: the command's own children are not
  signalled (a process group of its own would take Ctrl-C away from it).
