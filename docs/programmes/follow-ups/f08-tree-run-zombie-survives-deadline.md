+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A reaped-late grandchild fails the tree_run deadline test under load

## Question

`greengate-runtime` `tree_run::tests::tree_run_timed_out_leaves_no_child_alive`
failed in a land's pre-stage on 2026-11-23, at load 40–60, on a branch that does
not touch `tree_run.rs`. The message was "grandchild 56132 survived the
deadline", 100 ms after the kill (`tree_run.rs:479`). The hypothesis: on macOS,
`kill(pid, 0)` still succeeds on a grandchild that was reparented and is a
zombie not yet reaped, so the test reads a dead process as alive. Is the
grandchild really alive at that point, or only not yet reaped? And how should
the test tell the two apart?

## Look at

- `crates/greengate-runtime/src/tree_run.rs`: the test near line 479 and the
  liveness check it uses.
- `ps -o stat= -p <pid>` (a state `Z` is a zombie) against `kill(pid, 0)` on
  macOS, with the test running under load (for example `stress-ng` or a
  parallel `cargo test`).

## Answer looks like

A red run under load shows whether the pid is a zombie or running. Then the test
either counts state `Z` as gone or polls for a few seconds until the pid is
gone, and 20 runs at load 40 or more pass.

## Resolution

gist: the deadline test polls `kill -0` for 5 s and names the survivor's `ps` state on failure; the zombie hypothesis did not reproduce in 440 loaded runs.

No red run came. An instrumented copy logged the grandchild's `ps` state whenever it was still there 100 ms after the kill, and it was gone by then in every run: 30 single runs under 48 `yes` workers (load 52 rising to 238), 10 whole-suite runs (load 161 falling to 10), 200 concurrent instances at load about 10, and 200 concurrent instances under 48 `yes` workers (load 66 to 90 at launch). So whether the 2026-11-23 grandchild was an unreaped zombie or a process not yet scheduled to die stays open.

The test now polls every 20 ms for up to 5 s, which tolerates both. On a real survivor it runs `ps -o stat=,ppid=,pgid=` and kills the survivor, then fails with `grandchild <pid> still alive 5 s after the deadline kill; ps stat,ppid,pgid = [...]`. A state `Z` there means an unreaped zombie. A negative check, a grandchild that left the group with `perl -e 'setpgrp; sleep 30'`, failed after 8.1 s (3 s deadline plus 5 s) with `[SN 1 96004]` (again on the final code: `[SN 1 2910]`) and left no process behind. That failure message is now the instrument: the next red run answers the question. Plan: `docs/plans/2026-12-04-tree-run-deadline-test-polls.md`.
