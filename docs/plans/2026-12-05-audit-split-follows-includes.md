---
status: done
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

- Unit `a_split_follows_includes`: nested `-r`, `-c`, reference only in an include, constraint holding a reference or a `${`, missing include, an include of the file itself.
- Integration `a_split_follows_includes`: a reference beside `-r`/`-c`, and a reference only in the included file, each audited without holding the directory; the sent text and the warning are asserted.
- The audit suite and clippy stay green.

## Code review

Declared code review for greengate: none — a bounded change to one function and its tests.

## Outcome

- Unit `a_split_follows_includes` and the other split tests: input a root with `-e .`, `-r sub/base.txt` (a reference, a pin, a nested `-r`) and `-c c.txt`; expected the kept text with pins inlined and `-c <absolute>`, held lines named by file; actual `greengate-runtime split`: 9 passed.
- Self-include and `${` cases, in the same unit test: input a `-r` chain whose last file includes `../requirements.txt`, and a `-c` file holding `${EXTRA}`; expected the first to leave `held_in` at `sub/base.txt` line 1 and `kept` at `idna==3.7`, `six==1`, `-c <abs>`, the second to return None; actual both assertions hold, `cargo test -p greengate-runtime split`: 9 passed on the final tree.
- Integration `a_split_follows_includes` and the whole `audit` module (`cargo test -p greengate --test it audit`): expected the sent file to hold `idna==3.7`, the `-c` absolute line and `six==1.16.0`, and the warning to name `requirements.txt line 1, base.txt line 1`; actual 64 passed. The older f29 test's include case now expects the split instead of the hold.
- Real input: `pip-audit -r r.txt --no-deps --disable-pip` on `idna==3.7` plus `-c /abs/c.txt`: expected pip-audit to read the absolute constraint line; actual it audited idna 3.7 and reported its known vulnerability, no parse error.
- `cargo clippy -p greengate-runtime -p greengate --all-targets -- -D warnings`: clean (and the pre-commit gates passed).

## Implementation review

- implementation-review, round 1: approve-with-changes; findings 1-5 and 7 fixed (SplitAcc methods, no flag argument, vetted `-c` file, root in `seen`, reason comment, name); finding 6 is this Outcome.
- implementation-review, delta: approve-with-changes; the self-include test now asserts held_in and kept (fixed).
- implementation-review, delta 2 (tests and plan only): approve-with-changes; its one finding, the Outcome lacking the self-include and `${` cases, is fixed above; the candidate on `|c: char|` is fine.
