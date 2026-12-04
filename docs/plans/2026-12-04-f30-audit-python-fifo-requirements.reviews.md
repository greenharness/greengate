# f30: full reviews (reference)

## Round 1 (sonnet)

- backend: approve-with-changes (17k, 17 s). (1) low: assert a stable phrase, re-run after the f29 rebase — accepted. (2) low: name the dangling symlink as unchanged — accepted.
- lang:rust: approve-with-changes (22k, 28 s). (1) high: release a hung test with one detached blocking write open, no libc — accepted. (2) medium: record/output assertions on the success path only — accepted. (3) medium: mpsc helper, named timeout const — accepted. (4) low: stable phrase — accepted. (5) low: dangling symlink — accepted.
- tui: approve-with-changes (17k, 19 s). (1) high: the generic unread-include refusal is wrong for a FIFO and its Next line cannot help — accepted, dedicated line. (2) medium: name the path — accepted. (3) medium: assert the wording — accepted; stream pinning rejected (push_check_with merges both streams for every audit test). (4) low: O_NONBLOCK loop — rejected for (rust 1). (5) low: dangling symlink — accepted.
- unix: approve-with-changes (14k, 17 s). (1) medium: pin the stream — rejected (as tui 3). (2) medium: O_NONBLOCK and a child process — rejected: the check is already a child process; one blocking write open suffices. (3) low: TOCTOU window — accepted as a Non-goal. (4) low: symlink to a FIFO — accepted.

## Round 2 (sonnet), all carried into implementation

- backend: approve-with-changes (18k, 11 s). (1) medium: no double metadata, name both windows. (2) low: protected-ref behaviour unchanged. (3) low: negative control names the block.
- lang:rust: approve-with-changes (17k, 12 s). (1) medium: assert the output lacks "unread include". (2) medium: held_back fits the return type. (3) low: verification as a command after the rebase. (4) low: Decision log says the FIFO has its own line.
- tui: approve-with-changes (15k, 11 s). (1) medium: Next line must work over a directory (remove first). (2) low: name the file kind. (3) low: line length — rejected, the prefix rule is the one every audit line uses. (4) low: escape codes — rejected, common::warn writes no colour.
- unix: approve-with-changes (16k, 14 s). (1) low: shell-quote the path in Next — accepted (land::shell_word). (2) low: directory in place — accepted (as tui 1).

## Codex (gpt, high effort)

- approve-with-changes. (1) high: after the release, empty text resolves and `recording_pip_audit`'s `cat` blocks on the FIFO again — applied: a shim that never reads `-r`, and a negative control that checks no child is left. (2) medium: the Next path must come from `requirements_path(rel)`, not the diagnostic prefix — carried into implementation.
- backend re-run: approve (20k, 10 s). lang:rust re-run: approve (18k, 6 s).
