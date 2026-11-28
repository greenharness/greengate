+++
type = "task"
mode = "afk"
status = "open"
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
