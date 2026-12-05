+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The audit's requirements split follows `-r` and `-c` includes

## Question

"The audit holds a whole requirements directory for one direct reference" (f29) split a `requirements.txt` that has a direct reference. The audit now holds only the direct-reference lines and audits the rest from a private directory.

The split still falls back to holding the whole directory in two cases:

- the file also has an `-r` or `-c` include. The kept lines move to a private directory, where a relative include would not resolve.
- the direct reference sits inside the included file.

Fix both: rewrite each include path to an absolute path so the file can be split, and apply the same split to direct references found in included files.

## Look at

- f29's change (PR #646): the split, and the case that falls back to holding the whole directory.
- How the Python audit parses `-r` and `-c` lines.

## Answer looks like

A merged PR with tests for a file that holds a direct reference plus an `-r` include, and for a direct reference inside an included file. Both are audited without holding the whole directory.

## Resolution

gist: the audit's split follows `-r` (inlined, references held by file and line) and `-c` (absolute path; a reference inside it keeps the hold); unreadable, URL or too-deep includes keep the whole-directory hold. Plan: docs/plans/2026-12-05-audit-split-follows-includes.md.
