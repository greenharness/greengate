# Full reviews: Audit public pins beside direct references

## Round 1 (all sonnet)

- backend — approve-with-changes (17k, 20 s). 1 high: a kept pin depending on a held reference's name resolves it on PyPI (accepted as a stated limit: that name is published by a public package). 2 medium: Code review line reasons (rejected: it equals `plan-panel --code-review`). 3 low: picture caption (applied). 4 low: dropped logical line row (applied).
- lang:rust — approve-with-changes (26k, 38 s). 1 high: the unhashed route is new code (applied: PrivateDir, Budget, option lines kept). 2 high: `IndexSource` kind field, include scan by `option_line` (applied). 3 medium: only-references file (applied). 4 medium: detection unit tests (applied). 5 low: no temp path in output (applied).
- tui — approve-with-changes (13k, 11 s). 1 medium: cap and plural of the line (applied). 2 medium: exact-text tests (rejected: the tests assert exact lines). 3 low: ref + private pin row (applied). 4 low: no ANSI (rejected: `common::warn` is plain).
- unix — approve-with-changes (14k, 15 s). 1 medium: cleanup (applied as PrivateDir's drop guard; no rename). 2 medium: stderr (applied). 3 low: line numbering (applied). 4 low: exit-code row (applied).

## Round 2

- backend — approve (20k, 10 s); after Codex: approve-with-changes (29k, 12 s), carried: Non-goals "no name is ever sent" reads against Behaviour's resolve note; "(Codex)" in the log is an attribution.
- lang:rust — approve (29k, 8 s); after Codex: approve (34k, 9 s), carried: the refusal scan covers every line of the top file.
- tui — approve (16k, 6 s); after Codex: approve (24k, 9 s), carried: say whether the unhashed route has a Next line; name the line that refused the split.
- unix — approve (17k, 8 s); after Codex: approve (22k, 9 s), carried: Goal wording covers only split files.

## Codex (gpt, high effort)

approve-with-changes. 1 high: hashes on the kept pins do not show a held reference's dependencies are pinned (applied: gap on both routes). 2 high: pip parses several options on one line and expands `${VAR}` (applied: the split is refused on either).
