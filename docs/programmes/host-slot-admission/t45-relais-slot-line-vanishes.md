+++
type = "task"
mode = "afk"
status = "open"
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
