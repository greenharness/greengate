+++
type = "task"
mode = "afk"
status = "closed"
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

## Resolution

gist: the v6.24.0 release run carries no Node 20 deprecation warning; nothing is left to move.

Read on 2026-12-22: release run [50828233583](https://github.com/greenharness/greengate/actions/runs/50828233583) (tag `v6.24.0`, `9a31dc29e`, attempt 3 successful), the first tagged release run holding both f311 (greengate#796) and f74 (greengate#799). The annotations of all 45 check runs of its three attempts hold no Node message. They hold two other kinds: the notice that macOS arm64 runners may queue longer, and, on `aarch64-apple-darwin` in attempts 1 and 2, "The job was not acquired by Runner of type hosted even after multiple attempts". Neither comes from an action.

Control: the same read over the jobs of the `v6.23.0` run (50548975019), cut before f311, returns 14 Node 20 annotations naming `checkout@v4`, `cache@v4`, `setup-node@v4`, `upload-artifact@v4` and `download-artifact@v4`.
