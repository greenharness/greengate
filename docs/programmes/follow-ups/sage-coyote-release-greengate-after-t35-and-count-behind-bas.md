+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
due = "2027-01-07"
+++
# Release greengate after t35 and count behind-base merges

## Question

f98 lets `greengate land` accept a branch behind `origin/main` when its trial merge is clean and no path changed on both sides (ADR-0031). Any release cut from `main` carries that change, so the release must wait until the skills half is in place: `t35`, step 1d of `merge-when-green` in greenharness/skills (`parts/gate/skills/merge-when-green/SKILL.md`), filed in that repository's follow-ups map.

Run this ticket in two parts, in order:

1. Hold until `t35` reads closed on its origin. Check it with a fresh fetch of greenharness/skills (its follow-ups map, `t35`'s `status`). If it is not closed, report `HELD wait: t35 not merged` and stop. Do not cut the release.
2. Once `t35` is closed, cut the greengate release that carries f98 with the `tag-release` skill, and write its notes. The release is the step the plan names, so the session runs it itself.

Then, two weeks after the release date, count two things from the land journal (`behind-base-accepted` lines) against the red `main` runs caused by a behind-base merge (`gh run list` on greengate's default branch). Name the journal path in the Resolution when you run it, so a later session can repeat the count. At 2 or more such red runs, reopen f96 (set its `status = "open"`, `docs/programmes/follow-ups/f96-behind-base-refusal-restarts-the-gate-for-no-overlap.md`) and note that `land` goes back to refusing. The agent judges this measure, on request.

Update 2026-12-24: the release already happened. v6.25.0 (#864), v6.25.1 and
v6.25.2 all contain f98 (`840ccc064`), and `t35` still reads open, so the hold
of part 1 was missed and part 2 has nothing left to cut. Do not cut a release
for this ticket and do not wait for `t35`. What remains is the two-week count:
v6.25.1, the first published release, is of 2026-12-24, so count on or after
2027-01-07.

## Look at

- f98's Resolution, `docs/programmes/follow-ups/f98-land-accepts-behind-base-without-overlap.md`: the rule, and the `behind-base-accepted` journal event.
- f96's Resolution, option (a): the risk that a semantic conflict between different files is caught only by CI on `main`.
- greenharness/skills `t35`, and its `merge-when-green` step 1d.

## Answer looks like

- The two-week count, with the journal path, the red-run list and the verdict. f96 reopened if the count is 2 or more.
