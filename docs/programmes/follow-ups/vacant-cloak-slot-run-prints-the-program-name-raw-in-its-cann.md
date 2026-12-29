+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# slot run prints the program name raw in its cannot-run lines

## Question

`greengate slot run`'s "cannot run" and "cannot wait for" lines print the program name raw, so a newline in the program name splits each line. Found by greengate#899 (f429 in decisions). Escape it as the label already does (`\n`, `\r`).

## Look at

- greengate `slot_cmd.rs`, `tests/slot_run.rs`; greengate#899.

## Answer looks like

A merged greengate PR with a test: a program name holding a newline leaves each line whole.
