---
canonical: skills:docs/plans/2026-12-28-merge-in-turn.md
phases: [1b]
ticket: homelab:follow-ups/nice-pearl-a-small-pr-starves-while-main-keeps-moving
canonical-plan-id: p-01MAXT5P4XRJ041QQ92M2N2NGA
branch: prog/follow-ups/nice-pearl-a-small-pr-starves-while-main-keeps-moving
status: done
---
Part of [Green PRs merge in turn](https://github.com/greenharness/skills/blob/main/docs/plans/2026-12-28-merge-in-turn.md): Phase 1b, a push of the merge line owes no push gate, released as greengate 6.27.0.

## Code review

- greengate: backend, lang:rust, unix (tui left out: no output change)

## Verification

- `push_gates` tests, 53 of 53 pass: the line's commit is neither refused nor gated; a commit with a parent, with files, or on a branch still is.
- This branch's binary as git's real pre-push hook, in a clone of homelab with a bare remote: 6.26.0 refuses the line's push (`3 push gates have not run`, exit 1); 6.27.0 lets it through (exit 0, 1.9 s, ref on the remote).
- The timed check on the real Forgejo needs the installed release; the canonical plan holds it.

## Implementation review

- implementation-review: approve on the confirming Delta. Fixed: the recorded hook run, `TICKET_ID_PREFIX`, `repo` in the new tests.
- backend, lang:rust, unix: approve, round 1.
