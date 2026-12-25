+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `land` accepts a head behind its base when no path overlaps

## Question

f96 measured 1550 merged pull requests over two weeks: 478 rebase rounds, 274 of them (57%) with no path overlap with the new base commits. Its Resolution keeps option (a): a branch behind its base goes on when the trial merge is clean and no path changed on the base since the fork point is a path of the branch. Any overlap, conflict or unreadable answer refuses as today.

Apply it to `greengate land`'s `behind-base` refusal. Does the land accept the head, record the trial merge it judged, and refuse as before on overlap, conflict or an unreadable answer?

## Look at

- The `behind-base` refusal in `greengate land` (`reason: "behind-base"`, `carry`, `carry_files`), and `docs/plans/2026-12-18-land-refuses-branch-behind-base.md`, whose refusal this changes for the no-overlap case only.
- f96's Resolution, "Option kept: (a)", for the rule and its risk: a semantic conflict between different files is caught only by CI on `main`.
- The record that `cli.land-refuses-behind-base` (ADR-0029) points at: write a record that replaces that part of it; do not edit the old one.
- `greengate ship` needs no change: it has no base check.

## Answer looks like

A merged change to `land` with a test for each case: a behind head with no overlap is accepted; one with an overlap, a conflict, or an unreadable trial merge is refused with the same reason as today. A replacing record for ADR-0029's refusal.

## Done when

`land` accepts a clean no-overlap behind head in a test, refuses the other three cases in tests, and the replacing record is merged. The merge-when-green step 1d change is tracked in the skills map (`t35`), not here.

## Resolution

gist: land accepts a behind head when merge-tree is clean and no path overlaps (ADR-0031); overlap, conflict, unread or unjudged heads refuse.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f98-land-accepts-behind-base-without-overlap.md

- `land_base::check` reads the base sha once, then the overlap (paths changed on both sides since the fork point, plans and both rename paths included, user diff config pinned) before the carry facts. `Verdict::Clean` lets the land go on with `trial_merge`; every other behind verdict refuses `behind-base` and names the overlap or the missing answer.
- The acceptance is bound to the head it judged: a HEAD that moves before the push, or a pre-push hook commit the re-check cannot judge, refuses. A hook commit is judged again before the retry.
- The accepted land journals `behind-base-accepted` with `trial_merge`, `base_sha` and `pushed` once the push is accepted.
- ADR-0031 replaces ADR-0029 (`cli.land-refuses-behind-base`); `docs/configuration.md` has "A branch behind its base"; fragment `changes/f98-land-behind-no-overlap.md`.
- Tests: 7 new unit tests in `land_base`, 9 new or changed integration tests in `crates/greengate/tests/it/flows/land.rs` (accept, detached accept, rename, plan file, `diff.relative`, gitlink, hook retry onto an overlap, hook retry with no fetch, a moved HEAD). Plan: `docs/plans/2026-12-23-land-accepts-behind-base-without-overlap.md`.
