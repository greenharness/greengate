+++
type = "research"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Why a commit once deferred behind its own checks

## Question

On CI (#622, attempt 1), `busy_defers::a_commit_never_defers_behind_its_own_checks` saw a commit defer behind its own sibling check once. "The busy-defers slot handoff test is timing-sensitive" (f28) widened the test's margin (`slotWait` 1 → 3 s, `sleep 2` → `sleep 5`). That is a mitigation, not a fix, and the cause is still unconfirmed.

Three causes fit:

1. the first check was granted late;
2. the release interleaved with the second check's wait;
3. the admission lock was contended.

Which one was it? Is there a shipped bug in how `sibling_bounds` counts a sibling that is queued but not yet granted? If counting that sibling as the commit's own work would change ADR-0022's admission policy, say so as a decision for the person rather than making the change.

## Look at

- `crates/greengate/tests/it/busy_defers.rs`, the test near line 616 and its doc comment.
- `sibling_bounds` and the admission path that decides whether to defer.
- f28's Resolution and `docs/plans/2026-12-04-f28-busy-defers-handoff-flake.md`.
- ADR-0022 (via greentopo).

## Answer looks like

The cause, named with evidence: a reproduction with the old 1 s / 2 s numbers under a controlled delay, or a trace. Then one of two outcomes: a fix with a regression test, or a stated policy question with 2–4 options, recommendation first.

## Resolution

Cause: the first check's grant was not yet visible when the second's `slotWait` ran out. Causes 1 (late grant) and 3 (admission lock contended) are one mechanism; cause 2 (release interleaving) is excluded.

Evidence, from the code and a controlled reproduction:

- `sibling_bounds` (`crates/greengate-runtime/src/host_slots.rs`) reads `greenharness_slots::held_in_process()`, which `HELD` raises only when a ticket is *granted* (`lib.rs`, in the grant path). A sibling that is queued but not granted counts for nothing. With `held_in_process() == 0` the second pass has a zero ceiling: one poll, then a deferral.
- A poll that cannot take the `admission` lock (`platform::try_lock`) returns `Waiting` with an empty queue and grants nothing. Under `GREENGATE_HOST_SLOTS=1` (the test's `Sizing::Fixed(1)`) there is no load test and no ramp, so that lock miss (or a starved process) is the only way the first check's grant is late.
- Cause 2 cannot happen at the old numbers: the first check holds the slot for `sleep 2`, longer than `slotWait 1`, so no release falls inside the second check's window.
- Reproduction with the old numbers (`slotWait 1`, `sleep 2`), holding `<slots>/admission` with a perl `flock` for a fixed time before the hook starts (a throwaway test next to `a_commit_never_defers_behind_its_own_checks`, not committed): delay 1.6 s → "2 check(s) deferred to CI, the host was busy: pre-commit-one, pre-commit-two"; delay 0.3 s and 0 s → no deferral. At the current numbers (`slotWait 3`) a delay under 3 s cannot defer, which is why f28's widening works. The CI failure itself (#622, attempt 1) was never observed, and its log could not be fetched; the cause above is the one mechanism the code allows, reproduced, not a trace of that run.

Shipped bug? A false statement, not a wrong run: when no process holds a slot and the only thing in the way is a lock miss or a starved sibling, the check defers to CI with "the host was busy" while the host was idle. The deferral itself is safe (CI runs the check). Fixing it means counting a queued, not-yet-granted sibling as the commit's own work, which changes ADR-0022's admission policy, so no code changed here.

Decision for the person (options, recommendation first):

1. Count a queued sibling as own work only while no other process holds a slot: the second pass then waits to the ceiling when a sibling of this process is queued ahead and the host is otherwise idle. Foreign-busy hosts still defer. Needs a way to ask the queue for "tickets of this pid" and "holders of other pids".
2. Give the second pass a short fixed grace (a few poll intervals) when nothing is held, so a transient lock miss is retried. Smaller, but a clock again, and it only narrows the window.
3. Leave the policy; keep the test's wider margin (`slotWait 3`, `sleep 5`) and correct the deferral line so it does not say "the host was busy" when no slot was held.
4. Count every queued sibling, foreign holders or not. Not recommended: with a foreign holder, the second check would never defer, which defeats `onBusy defer`.

gist: cause is a grant not yet visible at slotWait's end (admission-lock miss), reproduced; fixing it changes ADR-0022, so four options await the person.
