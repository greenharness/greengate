+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# greengate's top-level flag allowlist hides new `slot` flags

## Question

Before it dispatches, greengate checks each subcommand's flags against a
top-level allowlist. When `slot promote` added `--reason` and `--to`
(host-slot-admission t13, #530), the allowlist refused them before the
subcommand saw them. Only the end-to-end test on the built binary caught it;
the unit tests passed. Should each subcommand own its flag list (so the
dispatcher cannot drift from it), or should a test assert that every flag a
subcommand parses is on the allowlist?

## Look at

- The dispatcher's allowlist in greengate's `main` / CLI module, and its
  `slot` entry.
- The `slot promote` end-to-end test that found it (PR #530).

## Answer looks like

A merged change that makes a new subcommand flag either need no allowlist
edit, or fail a unit test until it is listed.

Filed from host-slot-admission t13's report (2026-11-26).

## Resolution

gist: each verb whose module parses its own flags owns the list; greengate's dispatcher allowlist reads it, so a new `slot`, `slots`, `land` or `test-selected` flag needs no edit in `main.rs`.

The verb's module owns its flag list, rather than a test comparing two lists
(plan `docs/plans/2026-12-04-slot-flag-allowlist.md`):

- `slot_cmd` keeps `RUN_SWITCHES`, `RUN_VALUED` and `PROMOTE_VALUED` and
  exports `SWITCHES`, `VALUED` (run's then promote's, joined at compile time)
  and `SLOTS_SWITCHES`; `land` and `test_select` export `SWITCHES` and
  `VALUED`. `known_flags` returns those for the four verbs.
- Each parser refuses a flag not on its list before its `match`, with the
  same text as before, so a new arm is unreachable until its flag is listed,
  and then the dispatcher passes it too.
- `refused_flag(sub, args)` is the one function `run_sub` and the new
  dispatcher test call; the test runs each verb's documented forms through
  it, the gap #530's unit tests had.

Policy for the other verbs: a verb that gets a strict parser in its own
module exports its list for `known_flags` to read. `changelog` already has
one (`collect` refuses unknown flags, `check` parses `--base`) and is not
migrated here: filed as a follow-up. No flag, message or exit code changed.
