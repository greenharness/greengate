+++
type = "task"
mode = "afk"
status = "closed"
due = "2026-11-28"
blocked_by = []
repos = ["greengate"]
+++
# Release greengate with `slot run` waiting to its `--max-wait`

## Question

[t21](t21-slot-run-waits-past-a-stall.md) merged in #553 (1b2b79ac) after
v6.0.0 was tagged, so the installed greengate 6.0.0 still ends a `slot run`
wait on a stalled line. Cut the next greengate release (6.1.0, a minor,
since `slot run` changes behaviour), publish `greenharness-slots` if its
version moves, install it here, and live-check it. Then the
`GREENHARNESS_SLOT_STALL_S=3000` lesson can go.

## Look at

- `CHANGELOG.md` `## Unreleased` on origin/main (t21's entry, #553).
- The `tag-release` skill, and `greenbelay board --repo amont` for another
  session's release branch (two sessions collided over 5.6.0/6.0.0 this wave).
- `docs/host-slots.md` and `greengate slot run --help` on the installed binary.

## Answer looks like

- Tag `v6.1.0` (or whatever version is next on main) pushed after HEAD
  advanced, with its Release run's `conclusion` success and assets attached,
  and crates.io carrying the matching `greenharness-slots`, if it moved.
- `greengate --version` prints it after `brew upgrade fredericrous/tap/greengate`.
- A live check: `greengate slot run --max-wait 400 -- sleep 1` behind a full
  line, with no `GREENHARNESS_SLOT_STALL_S`, waits past 300 s and either
  runs or exits 75 at about 400 s, never earlier. If a full line cannot be
  staged safely, record the `--help` text and the test name.
- The map's Lessons line on `GREENHARNESS_SLOT_STALL_S` removed. The install
  time recorded for [t26](t26-count-slot-run-after-install.md).

## Resolution

Closed on `docs/hsa-t25`.

- Released as greengate 6.1.0: #557 (merge f384b3c8), tag `v6.1.0` on that commit, Release run 46178866170 concluded success with 14 assets. crates.io carries `greenharness-slots`, `greengate-runtime` and `greenharness-quiet` 6.1.0.
- Installed here with `brew upgrade fredericrous/tap/greengate` at 2026-11-28T20:05 +0100; `greengate --version` prints 6.1.0. [t26](t26-count-slot-run-after-install.md) counts 24 h from that time.
- Live check not staged: filling all three host slots to wait past 300 s would hold the line for every agent on a loaded host. Recorded instead: `greengate slot run --help` on 6.1.0 says it "exits 75 without running it when --max-wait runs out" and names no stall; the test is `a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall`.
- CI note: the first run of #557 failed `hooks (macos-latest)` on one unit test, `git::probe_tests::a_stdout_held_open_after_the_child_exits_is_a_failure_not_an_empty_answer`, on a change that touches no code; a rerun of the failed job passed.
- The `GREENHARNESS_SLOT_STALL_S=3000` lesson is removed from the map's Handoff.
