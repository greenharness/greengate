+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["relais"]
+++
# relais's slot refusal stops pointing at `relais slots`

## Question

"The marker refusal hint names `relais slots`, which does not exist" (f27) added `refused_line_with(bin, survey, marker)` to greenharness-slots (`crates/greenharness-slots/src/marker.rs:359`). It takes the survey command as an argument, and `None` means the refusal names no `see:` survey. relais still calls the old `refused_line`, so its refusal line points at `relais slots`, which doesn't exist.

This ticket waits on a greengate release that carries `refused_line_with`. If the newest greengate release doesn't carry it, report HELD and change nothing. Once a release carries it:

- raise relais's greenharness-slots dependency to that release;
- call `refused_line_with("relais", None, marker)` in `verify/heavy.rs`;
- pin the exact no-`see:` hint in a relais test, for both a dead-pid holder and a bare one.

Put the dependency bump and the call-site change in one PR.

## Look at

- greengate PR #643 (f27) and `crates/greenharness-slots/src/marker.rs` around lines 330–370.
- relais `verify/heavy.rs`: the current `refused_line` call.
- `git tag --list` in greengate, or the published crate versions: which release first carries `refused_line_with`.

## Answer looks like

A merged relais PR in which a relais slot refusal on stderr shows no `see:` survey. A relais test pins both the dead-pid line and the bare version sentence.

## Resolution

gist: relais's slot refusal calls `refused_line_with("relais", None, …)` on greenharness-slots 6.13, so it no longer says `see: relais slots`.

greengate 6.13.0 is the first release carrying `refused_line_with`. relais#721 (merged) raises the dependency to 6.13 and changes the call in `verify/heavy.rs`. The test `a_refusal_line_names_no_survey_command` pins the whole dead-pid line and the whole bare-`held` line with no `see:`.
