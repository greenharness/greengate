+++
type = "task"
mode = "afk"
status = "open"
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
