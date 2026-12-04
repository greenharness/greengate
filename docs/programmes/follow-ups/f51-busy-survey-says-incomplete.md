+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# The slots survey says it is incomplete when the admission lock is busy

## Question

When the admission lock is busy, `greengate slots` reads only the slot records. A slot held with no record then drops out of the count, and the survey looks complete when it isn't. This came up in the review of f32's plan.

The survey should mark itself incomplete in that case: a line or a field that says unrecorded slots weren't counted.

## Look at

- The `greengate slots` survey path, and how f32 (`f32-slots-survey-names-a-recordless-holder`) counts unrecorded holders.
- The admission lock acquisition with a timeout.

## Answer looks like

A merged PR in which a survey taken while the lock is busy says it is incomplete, in the human output and in `--json`. A test holds the lock.
