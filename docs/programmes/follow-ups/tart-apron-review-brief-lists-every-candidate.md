+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greenbelay"]
+++
# Review brief lists every candidate

## Question

`greenbelay review-brief` asks greenspotter for candidates with `--max 40` (its
default), so a reviewer rules on at most 40 candidates. A branch with 71
candidates needed 4 naming rounds. Pass `--max` with no cap, and make the
CANDIDATES block carry all of them, so that one round sees every candidate. The
person's decision: no cap, and it is never optional.

## Look at

- greenbelay `crates/greenbelay-process/src/review_brief.rs`, `fn candidates`
  (the `"--max", "40"` arguments)
- greenbelay `crates/greenbelay-process/src/candidates_block.rs`
- `greenspotter candidates --help`, for what `--max` accepts; if it cannot
  express "no cap", that is part of the change

## Answer looks like

A merged greenbelay PR (with a greenspotter change if `--max` needs one) after
which the brief's CANDIDATES block lists every candidate of the branch, with no
option to cap it.

## Done when

A test with more than 40 candidates shows all of them in the block that
`review-brief` prints.
