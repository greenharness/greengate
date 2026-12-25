---
id: ADR-0031
status: accepted
decisions:
  - key: cli.land-refuses-behind-base
    choice: "`greengate land` (plain, `--force`, `--detach`; not `--tag`) checks HEAD against its base (the first of `<remote>/HEAD`, `<remote>/main`, `<remote>/master`, resolved once to a sha after the fetch), after `resolve()` and before `prestage`, so no gate runs on a refusal. A head behind its base goes on when `git merge-tree --write-tree` is clean and no path changed on the base since the fork point is a path the branch changed (read with `--no-renames --no-relative --ignore-submodules=none`, plans included): stderr says so, the JSON carries `behind`, `trial_merge` and `overlap: []`, and once the push is accepted the land journal gets a `behind-base-accepted` line with `trial_merge`, `base_sha` and `pushed`. Every other behind head is refused: a conflict, an overlap, an answer git did not give (`overlap: null` when unread), a HEAD that moved since the check, or a hook-retry commit the re-check could not judge: exit 1, JSON `status: \"refused\"`, `reason: \"behind-base\"`, with `pushed`, `dst` (`refs/heads/<branch>`), `base`, `behind`, `conflicts`, `overlap` and an advisory `carry`, and `next` holding the rebase and the re-land. The real land fetches the base first; a fetch that fails, or no base, skips the check with one stderr line and the land goes on (`behind: null`, `base_check: \"skipped\"`). The dry run does not fetch and answers for the force mode it is given. A `behind-base` or `foreign-tip` refusal always names `pushed` and `dst`, so a guard judges it as a land that may still push"
    replaces: [ADR-0029]
    reason: "follow-ups f96 measured 1550 merged pull requests over two weeks: 478 rebase rounds, 274 of them (57%) with no path overlap, and 85 of the 97 journal refusals that matched a merged PR had none. A rebase there only restarts the gates. The risk is a semantic conflict between different files, which CI on the default branch catches on the merged tree and is fixed forward"
---
# 0031 — land accepts a behind head with no overlap

Replaces greengate's [ADR-0029](0029-land-refuses-a-branch-behind-its-base.md)
for one case. The plan is
[`docs/plans/2026-12-23-land-accepts-behind-base-without-overlap.md`](../docs/plans/2026-12-23-land-accepts-behind-base-without-overlap.md),
documented in [`docs/configuration.md`](../docs/configuration.md), "A branch
behind its base". decided-by: agent (ADR-0080), follow-ups tickets f96
(option (a)) and f98.

## Decision

- **Accepted:** a behind head whose trial merge is clean and whose branch
  changed no path the base changed since the fork point. The judgement is
  bound to the head sha it checked; a HEAD that moves before the push is
  refused, and a commit the pre-push hook makes is judged again before the
  retry.
- **Refused as before**, with the same `reason` and `next`: a conflict, an
  overlap, and any answer git did not give in time. An unread answer is
  never an empty overlap.
- **Recorded:** the accepted land journals the merged tree, the base sha and
  the pushed sha, so a break on the default branch can be matched to the
  merge that caused it.
- Every other clause of ADR-0029 holds unchanged: the modes, the base order,
  the skip rules, the dry run, and `pushed` and `dst` on the refusal.

## Consequences

- `merge-when-green` step 1d still refuses a head that does not contain its
  base until the skills ticket `t35` applies the same rule there; a greengate
  release carrying this change waits for it.
- A semantic conflict between different files reaches the default branch and
  shows in its CI.
