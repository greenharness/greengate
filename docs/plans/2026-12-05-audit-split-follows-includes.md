---
status: active
branch: prog/follow-ups/f50-audit-split-follows-includes
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f50-audit-split-follows-includes
---
# f50: the audit's requirements split follows includes

## Context

f29 split a `requirements.txt` that holds direct references, but refused the split (and held the whole directory) when the file had an `-r`/`-c` include, or when the reference sat in an included file.

## Decision

`split_references_in` walks the file and its includes (depth and unreadable/URL includes still refuse). An `-r` file's kept lines are inlined where the include stood and its references are held, named by file and line. A `-c` file is named by its absolute path in the kept text, and refuses the split when it holds a reference itself. The call site passes the file's directory and `read_include`.

## Verification

- Unit `a_split_follows_includes`: nested `-r`, `-c`, reference only in an include, constraint holding a reference, missing include.
- Integration `a_split_follows_includes`: a reference beside `-r`/`-c`, and a reference only in the included file, each audited without holding the directory; the sent text and the warning are asserted.
- The audit suite and clippy stay green.

## Code review

Declared code review for greengate: none — a bounded change to one function and its tests.

## Outcome

Recorded at the closing commit.
