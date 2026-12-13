+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A FIFO named requirements.txt blocks the push hook

## Question

`audit-python` reads a `requirements.txt` with `read_to_string` and no
`is_file` check. A `requirements.txt` that is a FIFO would block the push
hook. This predates f142. f142 guards only includes and pip config files.
Should the requirements read check `is_file` too?

## Look at

- The `audit-python` requirements read in `crates/`.
- f142's guards, for the pattern to follow.

## Answer looks like

- A `requirements.txt` that is not a regular file is refused or skipped,
  and the push hook does not block.
- A test pins a FIFO named `requirements.txt`.

## Resolution

Refused, before any read. In `requirements_answer`
(`crates/greengate-runtime/src/hooks/audit.rs`), a `requirements.txt` whose
`metadata` (symlinks followed) is not a regular file is never opened: the
hook says `audit-python: <path> is a FIFO, not a regular file — the audit
did NOT run` (named pipe; or a directory, a device, a socket) with `Next: remove it,
then git checkout -- <path>` (shell-quoted), and holds the directory back
as not checked; pip-audit, whose own `-r` would block too, never starts.
The read that follows goes through f142's `read_include`, so it shares the
guard. A dangling symlink keeps today's behaviour; the stat-to-read window
is accepted, as for f142's includes.

- `a_fifo_named_requirements_txt_never_blocks_the_push` pins a FIFO at the
  tracked path: exit 0 on a branch push, pip-audit not run, the new line
  and no "unread include". It waits a bounded 60 s and releases the reader
  on timeout. Negative control (old read restored): failed at 60 s with
  its "blocked" message, no process left behind.
- `a_directory_named_requirements_txt_is_named_by_its_path` pins a nested
  `my svc/requirements.txt` directory: path named once, quoted Next line.
- Pilot on a scratch repository with a FIFO: this branch returns at once
  (exit 0), on a branch and a release tag alike; the released 6.10.0
  binary was still blocked at 15 s.

Plan: `docs/plans/2026-12-04-f30-audit-python-fifo-requirements.md`.

gist: a requirements.txt that is not a regular file is refused by its own line before any read; the push no longer blocks.
