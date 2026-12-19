+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["relais"]
+++
# relais ends a run when the host slot line vanishes

## Question

On 2026-12-19 at 00:13Z four relais runs ended `admission_wait_exhausted`
with "the host slot line could not be read 3 times in a row: No such file or
directory (os error 2)": `run-662f158cfe8ac-4e40`,
`run-662f1447d6077-11877`, `run-662f143fe68ac-108eb` and
`run-662ef4f0f06f7-13b91` (found by [t43](t43-count-relais-exhausted-after-0-108.md)).
The line directory `/tmp/greenharness-slots-501` existed again by 04:02.
Find what removed the directory at that instant (a tmp cleaner, a sweep, a
reboot, a tool of ours), then decide whether relais should retry or recreate
the line instead of ending a waiting run, and fix it, or fix the remover.

## Look at

- The four runs' `events.jsonl` under `~/.local/state/relais/runs/`.
- relais's slot-line read and its "could not be read" bound; the
  `greenharness-slots` crate's line directory creation.
- What on this host deletes under `/tmp` (macOS `periodic`, `dirhelper`,
  worktree or tmp sweeps) around 2026-12-19 00:13Z.

## Answer looks like

The remover named with evidence; either a relais change (with a test) that
keeps a waiting run alive across a vanished line, or the remover fixed;
decided-by line for the choice.

## Resolution

gist: the remover is unidentified; relais now joins the line again when its directory vanishes (relais PR for t45), up to 5 times per wait.

- Evidence. All four runs logged `admission_queue_unreadable` within 0.2 s of
  each other (00:13:35.67–.79Z) and ended 9–44 s later. The line directory's
  birth time is 01:13:54 CET (00:13:54Z), 19 s after the first failure: the
  next `safe_dir` caller (a `Waiter::new_in`) made it again. `admission`,
  `queue/`, `holders/` and the slot files share that birth time, and no
  `waits.jsonl` is in it now: the whole directory went in one removal, so it
  was not a rotation or a lock failure, and the crate's only `remove_dir_all`
  calls are in tests on scratch dirs.
- Remover. Not found. The host was not rebooted (up 12 days), no launchd job
  under `~/Library/LaunchAgents` touches `/tmp`, and nothing in greengate or
  relais removes the slot directory outside test scratch dirs. macOS's own
  `/tmp` cleaner works on age, and this directory was in constant use. The most
  likely cause is a hand or agent `rm -rf /tmp/greenharness-*` or a test that
  ran with the real path; with no log of it, it stays unproven.
- Decision. decided-by: agent (ADR-0080): relais retries rather than waiting
  for a remover to be found, because the cost of the removal is a run ended
  (and a candidate kept unverified) that did nothing wrong, and no remover
  can be shown. The tickets of a vanished line are gone with it, so the place
  is lost either way; a rejoin goes to the back.
- Change. relais `heavy.rs` `take`: on `PollFailed` with `NotFound` it builds a
  fresh `Waiter` (whose `safe_dir` makes the directory), up to 5 rejoins, one
  `admission_queue_rejoined` decision each; a failed rejoin or a sixth
  vanishing ends as before (`admission_queue_unreadable`). Tests: a line
  removed once is rejoined and admitted; a directory replaced by a plain file
  still ends `Unreadable`.
- The crate: `Waiter::poll_with` now makes the directory again and takes a ticket
  at the back when `queue/` is gone, so greengate hooks and `slot run` keep
  waiting too (test `a_waiter_rejoins_a_line_whose_directory_vanished`).
