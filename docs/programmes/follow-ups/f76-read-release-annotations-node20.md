+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Read the next release run's annotations for a Node 20 warning

## Question

f311 (greengate#796) moved the actions it could to Node 24, but no release run has been cut since. After the next greengate release, does its run still carry a Node 20 deprecation annotation, and which action causes it?

## Look at

- The next greengate release run's annotations (`gh api repos/greenharness/greengate/check-runs/<id>/annotations`).
- f74, which covers the five known Node 20 actions.

## Answer looks like

The annotations read, with the run id, and either none left or each remaining warning named with its action and cause.
