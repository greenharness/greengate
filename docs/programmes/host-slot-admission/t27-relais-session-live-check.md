+++
type = "task"
mode = "afk"
status = "closed"
due = "2026-11-28"
blocked_by = []
repos = ["relais", "amont"]
+++
# Live-check that a relais job belongs to its session after v0.96.1

## Question

[t24](t24-relais-jobs-can-be-moved.md) shipped in relais #653, which the
perso-db session is releasing as v0.96.1. Once that is installed, does a
waiting relais row in `greengate slots` carry the dispatching Claude
session, and can that session `greengate slot promote` it?

## Look at

- `relais --version`: it must print 0.96.1 or later first. If it does not,
  the ticket waits.
- `greengate slots --json`, `.queue[]` and `.holders[]` rows with `tool`
  relais. Their `session` against `$CLAUDE_CODE_SESSION_ID`.
- t24's Resolution for the limits: unattributed runs, and a `/clear` that
  starts a new session.

## Answer looks like

- One relais run dispatched from this session while the line is full. Its
  waiting row's `session` starts with this session's first 8 characters.
- `greengate slot promote <id> --reason "t27 live check"` moves it
  (`promoted` row), and from another session it is refused `own-session`. If
  no full line can be staged without loading the host, record the `session`
  field of a holder row instead and say that the promote was not exercised.

## Resolution

Yes, on relais 0.96.1 (installed 2026-11-28 by perso-db, includes #653) and
greengate 6.1.0.

- 20:34 CET on 2026-11-28, with 3 of 3 slots held (load 23.8) and one job
  waiting, this session (67a4f29b) dispatched a minimal relais inspect run in
  amont (`workspace: isolated`). Its waiting row in `greengate slots`:
  `1  4609-0  <1m  67a4f29b  relais: amont@80fa08ca (amont)`, and in
  `--json` `session = "67a4f29b-4729-410d-b728-b3fe97bd9ed5"`, the full
  `$CLAUDE_CODE_SESSION_ID`, not the run id.
- From another session id (`CLAUDE_CODE_SESSION_ID=00000000-…`):
  `slot promote refused (own-session): 4609-0 belongs to session 67a4f29b`,
  exit 1, journalled `{"outcome":"promote_refused","id":"4609-0","limit":"own-session"}`.
- From this session: `moved 4609-0 from 1 to 0, past 1 job; 2 of 3 moves
  left in 24 h`, exit 0, journalled `{"outcome":"promoted","id":"4609-0","from":1,"to":0,"passed":1,"command":"amont@80fa08ca","reason":"t27 live check: a relais job belongs to its dispatching session"}`.
  The job it passed was a duro-app vitest wait of 4 min (under t06's 20 min
  floor).

The probe run itself (run-6615b3d77a443-1201) then ended `blocked
(admission_wait_exhausted)`: "the host slot line made no progress for 300 s
at position 1", 0 files changed. relais 0.96.1 still ends its host-slot wait
on a 300 s stall, where greengate 6.1.0's `slot run` waits to `--max-wait`
(t21). Evidence for [t16](t16-coordinator-queue-moving-line.md).

Not exercised: an unattributed run (no Claude session) keeping its run id,
and a `/clear` that starts a new session (t24 names both as limits).
