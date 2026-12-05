+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: an unknown-flag refusal is three stderr lines (the flag, the verb's flags line from the usage text or `usage: greengate <verb> [options]`, and ``see `greengate <verb> --help` ``), at most 80 columns wide; exit 2 and stdout unchanged.

Test `check_verb::unknown_flag_refusal_is_three_lines` asserts the line count, exit code and empty stdout; unit test `a_refusal_shows_one_usage_line_per_verb` covers every verb. Plan `docs/plans/2026-12-05-unknown-flag-refusal-stays-visible.md`. `<verb> --help` still prints the whole USAGE (per-verb help stays out of scope).
