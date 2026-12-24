+++
type = "task"
mode = "afk"
status = "open"
blocked_by = ["stocky-thorn-release-greengate-with-the-second-host-slot-floo"]
repos = ["greengate"]
+++
# measure the second host slot floor a week after install

## Question

A week after the greengate release that carries the second host slot floor (stocky-thorn), measure from `waits.jsonl`: the share of busy slot time with one slot held while a job waited, against 92% on 12-22 and 12-23, and deferred plus timed-out waits, against 285 of 473 on 12-23. Check the rollback trigger from the plan: the median `held_ms` of a gate in shared holds passes twice its median alone at a like load, or swap thrash is seen while two jobs hold. If the trigger holds, set `git config --global greengate.hostSecondSlot 0` (the plan's rollback, no reinstall) and say so; otherwise keep the floor and report the numbers.

## Look at

- `docs/plans/2026-12-24-second-host-slot-floor.md` (Verification, Rollback)
- `~/.local/state/greenharness-slots/waits.jsonl`
- the obtuse-zephyr ticket, if it has landed (its journal rows carry memory pressure and CPU share)

## Answer looks like

The two measured shares and the deferred count against their baselines, the rollback trigger's verdict with its numbers, and the switch's state after the check.

