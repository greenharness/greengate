---
id: ADR-0029
status: accepted
decisions:
  - key: cli.land-refuses-behind-base
    choice: "`greengate land` (plain, `--force`, `--detach`; not `--tag`) refuses a branch whose base (the first of `<remote>/HEAD`, `<remote>/main`, `<remote>/master`) is not an ancestor of HEAD, after `resolve()` and before `prestage`, so no gate runs: exit 1, JSON `status: \"refused\"`, `reason: \"behind-base\"`, with `pushed`, `dst` (`refs/heads/<branch>`), `base`, `behind`, `conflicts` and an advisory `carry`, and `next` holding the rebase and the re-land. The real land fetches the base first; a fetch that fails, or no base, skips the check with one stderr line and the land goes on (`behind: null`, `base_check: \"skipped\"`). The dry run does not fetch and answers for the force mode it is given. A `behind-base` or `foreign-tip` refusal always names `pushed` and `dst`, so a guard judges it as a land that may still push"
    first: true
    reason: "merge-when-green step 1d refuses every head that does not contain its base, so a behind branch that lands only moves the refusal later, after a suite and a review round; three such rebase cycles in one week (relais f133, relais t08, greenrack f421)"
---
# 0029 — land refuses a branch behind its base

Exit codes, the land's JSON and its refusal reasons are public interface
(`cli.compat.interface-is-public`), so the change is stated before the code.
The plan is
[`docs/plans/2026-12-18-land-refuses-branch-behind-base.md`](../docs/plans/2026-12-18-land-refuses-branch-behind-base.md).
This is greengate's own ADR-0029; the decisions corpus ADR-0029
(`agent-lands-the-plan`) is a different record.

## Decision

- **No exit changes meaning.** Exit 0 landed, exit 1 refused; usage and
  gate-failure codes are unchanged. `reason` is the stable discriminator.
- **The refusal names a push.** `behind-base` and (Phase 3) `foreign-tip`
  depend on remote state, which the dry run reads without fetching. The real
  land can still push: its fetch can fail and skip the check, and `--force`
  lifts `foreign-tip`. So these refusals carry `pushed` and `dst`, and
  greenbelay's guard (its plan
  `2026-12-18-guard-judges-conditional-land-refusals`) judges them as it
  judges a would-land. That guard is released and installed before this
  refusal ships.
- **`carry` is advisory.** It predicts whether the implementation review
  carries across the rebase, computed as greenbelay's `reviewed-by-patch`
  key is documented; greenbelay's hook stays the judge. It is printed
  labelled `(advisory)` until decisions follow-up f428 ships.
- **The tag land is untouched**, and so is `ship`.

## Retired

Nothing. A land of a behind branch that used to run the suite and push now
stops before the gates; `--force` keeps its meaning (a lease on the tip that
was read) and does not skip the base check.
