+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# greengate commit refuses: could not set the unstaged changes aside

## Question


`greengate commit <paths>` was refused twice with `could not set the unstaged
changes aside` while another tracked file had unstaged edits (seen in relais
session hollow-grape, greenlift PR #1689). The first time files were changing
in the same tree; the second time they were not. The refusal gave no cause,
and the commit went through once the other file was clean. Reproduce it, make
the refusal name its cause, and say whether committing paths with unrelated
unstaged edits should work.
