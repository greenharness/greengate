# Full reviews: a failed tag-line lookup refuses as Unreadable

Round 1, all approve-with-changes: backend (45k, 55 s), lang:rust (42k, 40 s),
tui (24k, 25 s), unix (22k, 25 s). Applied: a `git` shim integration case (the
dangling-ref case passed without the change), named unit tests, `unix` added to
code review, a retry next command, both causes named in the message. Rejected:
carrying the exit code into `Unreadable`.

Round 2: backend approve, lang:rust approve, unix approve, tui
approve-with-changes.

Codex, approve-with-changes.

## Carried into implementation

- tui (low): build the retry command with `again_for`, which shell-quotes the tag.
- codex (medium): selective-failure cases with a healthy `origin/main` (only
  `rev-parse` of `origin/HEAD`, only `symbolic-ref` of it), and a configured
  release branch whose lookup errors.
- codex (low): a missing candidate continues the search; `None` only when no
  usable base and no unanswered lookup.
