+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# An unknown-flag refusal keeps its one line on screen

## Question

An unknown-flag refusal prints its one line naming the bad flag, then the
whole USAGE, on stderr (`run_sub` in `crates/greengate/src/main.rs`). On an
80x24 terminal the USAGE scrolls the line that names the flag off screen.
Should the refusal print only the verb's own usage line and a pointer to
`--help`, instead of the whole USAGE? Found during f12 (greengate#636).

## Look at

- `run_sub` in `crates/greengate/src/main.rs`, its unknown-flag branch.
- The integration tests that assert on that refusal's stderr.

## Answer looks like

- A merged PR whose refusal is at most three lines (the bad flag, the verb's
  usage line, `see greengate <verb> --help`), with the exit code unchanged and a
  test asserting the line count.
