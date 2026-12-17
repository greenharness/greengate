---
status: open
branch: prog/mechanical-verbs/t01-greengate-commit
repos: [greengate]
ticket: decisions:mechanical-verbs/t01-greengate-commit
---
# greengate commit: stage named paths, commit, prove HEAD moved

## Goal

Programme goal G1: one commit verb replaces the hand
`git status; git add; git commit; git log -1` idiom.
Invariant: the agent names the paths and writes the message; the verb never
picks either (N1: no verb takes a judgement).

## Phase 1

`greengate commit <path>… -m <msg> [-m <body>]… [--trailer <line>] [--json]`
(`crates/greengate-runtime/src/commit_run.rs`, wired in `main.rs` beside `ship`).

- Refuses an empty path list, a missing `-m`, a path that is neither tracked,
  untracked-existing nor a tracked deletion, and a directory holding untracked
  files (it would sweep them in): the agent names those files.
- Prints `git status --short -- <paths>` before staging.
- Subject check: conventional prefix (the commit-msg parser), no emoji (the hook
  adds it), at most 50 characters (never above `greengate.commit.subjectMax`).
- Trailer: the agent passes `--trailer "Co-Authored-By: …"`; it is added only
  when the origin owner is listed in `greengate.commit.ownOwners` (multi-valued
  git config), else dropped and reported. Ownership is configuration, not a guess.
- `git add -- <paths>`, then `git commit -- <paths>` so other staged paths stay
  out; then HEAD is compared with its value before; prints sha and `--stat`.
- Exit codes: 0 committed; 1 environment; 2 usage; 10 refused before staging;
  11 git (a hook) rejected the commit; 12 git succeeded but HEAD did not advance.
- `--json`: one object, `status`, `sha`, `subject`, `paths`, `trailer`, `stat`,
  or `kind` and `why` on a refusal.
- Tests (exit 12 needs a git that lies, so it is covered by reading the guard only; holds-until: a git shim seam exists): named paths only, refused directory, subject too long / no prefix /
  emoji, empty paths, trailer own vs not own, hook rejection, pathspec magic, a subdirectory.
- Release through the repository's usual flow; the ticket Resolution names the
  version and the exit codes.
