+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# slot run starts a command after a recorded SIGINT on --now, nested and unqueued runs

## Question

On `slot run --now`, nested and unqueued runs, a SIGINT recorded before the spawn still starts the command, then stops it. Found by greengate#899 (f429 in decisions), which fixed the queued path only. Can the window close for these paths too?

## Look at

- greengate `slot_cmd.rs`, `tests/slot_run.rs`; greengate#899.

## Answer looks like

A merged greengate PR with a test per path, or a Resolution ruling one accepted with the reason.
