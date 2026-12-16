+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# The macOS `load` CI job hangs and is cancelled

## Question

On PR #747 the macOS `load` job hung and was cancelled after about 15 minutes on three attempts, then passed on the fourth rerun with no code change. It had already hung once on 2026-12-14. Which step hangs, and what bounds it so a hang fails fast and names the step?

## Look at

- The `load` job in `.github/workflows/ci.yaml` and the logs of the cancelled runs on #747.
- f10 (linter tests time out under load) and f18 (`tree_gates` load flakes): the same family, if the hanging step is a load-sensitive test.

## Answer looks like

The hanging step named from a cancelled run's log, and either a merged fix or a per-step timeout that fails the job with that step's name.
