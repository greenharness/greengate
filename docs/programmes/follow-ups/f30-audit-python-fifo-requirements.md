+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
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
