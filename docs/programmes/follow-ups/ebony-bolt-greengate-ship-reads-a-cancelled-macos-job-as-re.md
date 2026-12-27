+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# greengate ship reads a cancelled macOS job as red

## Question

Filed 2026-12-27 from skills t08's leftovers (skills PR #183). While counting
`greengate ship` calls, t08 saw `ship` read a cancelled `macos-latest` job
(GitHub's "The job was not acquired by Runner" cancellation, no step run) as
red. Four hand merges followed such a verdict: greenbelay #556 and #598,
greengate #758, relais #1165. Should `ship` treat a job cancelled before a
runner took it as not run, rather than red, and how does it say so?

skills no longer sends PRs through `ship` (t08 rolled that back), so this
matters to `ship`'s own callers and to any later return to it.

## Look at

- The four PRs above: the check run's conclusion and annotation on the head
  `ship` judged, and what `ship` printed.
- `ship`'s check verdict code, where a `cancelled` conclusion is mapped.
- The rule in `~/.claude/CLAUDE.md` that merges on the other checks when
  `macos-latest` is cancelled unstarted.

## Answer looks like

A test that fails on today's mapping of an unstarted cancelled job, and the
change that makes `ship` report it distinctly (or a reasoned decision that red
is right), in a merged PR.
