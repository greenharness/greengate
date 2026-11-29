+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["relais"]
+++
# relais's stall window: a next step in its message, and two edges of its setting

## Question

Three small gaps from relais#657 (t33's review), each a relais change:

1. The host-slot stall message ("the host slot line made no progress for
   <n> s at position <p>") names no next step. A run can now wait up to
   30 min before it shows. Should it say what to run (for example
   `greengate slots`)?
2. The engine test that the run's budget reaches the wait passes silently when
   `GREENHARNESS_SLOT_STALL_S` is set in the environment. It should clear or
   fix the variable.
3. A non-UTF-8 `GREENHARNESS_SLOT_STALL_S` is read as unset and not reported
   (`stall_window_for`, the same as before #657).

## Look at

- relais `crates/relais/src/verify/heavy.rs` (`stall_window_for` and the
  `LeaseStop::SlotLine(Stalled)` message), `crates/relais/src/runner/engine.rs`
  and the engine test #657 added.

## Answer looks like

- One relais PR covering the three, with a test for each, or a line per item
  saying why it is left as is.

## Resolution

All three fixed in one relais PR, relais#659 (branch `fix/hsa-t36`, plan
`docs/plans/2026-11-29-relais-stall-window-edges.md`), each with a test.
Ships with relais's next release, beside relais#657.

1. **Next step in the stall reason: yes, in relais's own terms.** The reason
   keeps its prefix word for word (t34 may match on it) and gains: `; run the
   task again once the line moves, or raise `[resources]
   admission_wait_seconds` above <n> s to wait longer
   (`GREENHARNESS_SLOT_STALL_S`, when set, wins over the setting)`. It does
   not name `greengate slots`: a tool's messages name only its own commands
   and settings (ADR-0076, every Green Harness part optional). "Above <n> s"
   because a setting under the 300 s floor changes nothing; the precedence
   clause keeps the hint true on a host where the variable set the window.
   Test: `a_stalled_line_ends_the_wait_and_the_row_says_so` asserts the
   whole new clause.
2. **The engine test no longer reads the environment.** `heavy_with` reads
   the variable and calls the new `heavy_with_stall(&budgets, setting)`;
   `a_runs_host_slot_stall_window_is_its_admission_budget` calls it with
   `None` (1800 s and the 300 s floor) and with `Some("5")` (5 s), and has
   no early return. Checked with `GREENHARNESS_SLOT_STALL_S=5` set in the
   shell: it passes with no `skipped:` line.
3. **A non-UTF-8 value is a bad value, not unset.** `stall_window_for` takes
   `Option<&OsStr>` and the engine reads `var_os`; a value `to_str()` cannot
   read falls back to the default window with the `stall_window_ignored`
   complaint, which prints the bytes through `OsStr`'s `Debug`
   (`GREENHARNESS_SLOT_STALL_S="\xFF"`; a UTF-8 value keeps today's quoted
   text). Test: `a_stall_setting_that_is_not_utf8_is_said_not_dropped`
   (unix).

Not done (review lows, carried): the reason still says "once the line
moves", which relais itself cannot show; no test pins the whole composed
`blocked (admission_wait_exhausted)` detail.
