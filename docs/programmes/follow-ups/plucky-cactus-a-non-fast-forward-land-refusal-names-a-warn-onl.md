+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# A non-fast-forward land refusal names a warn-only gate

## Question

From relais follow-up nutty-moth (relais#1386). A land refused as non-fast-forward reports `gate pre-push-greenspotter-size-tree did not pass`, a warn-only gate, instead of the real cause (the branch is not a fast-forward of the remote).

## Look at

- The land path that formats the refusal, and which gate it names.

## Answer looks like

The refusal names the non-fast-forward cause; a warn-only gate is never named as the reason.

## Done when

- A test lands a non-fast-forward branch and the message names the real cause.
