+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A PR behind its base is refused and re-landed even when the new base commits touch none of its paths

## Question

On 2026-12-22 greenrack PR #406 (one new file, `.gitattributes`) took three rebase and force-land rounds. `greengate land` refused each head as `behind-base`, and the merge-when-green step 1d refuses to merge a head that does not contain its base. Each round waited about 100 minutes in the `pre-push-greenspotter-cli-probe` host slot queue (load 200 to 300), and `main` moved again before it landed. The person then merged it by hand, one commit behind, with eight of nine checks green. The six commits it was behind touched none of the PR's paths.

How many rounds does a typical PR take, and which fix removes the rounds that prove nothing?

- (a) `land` and step 1d accept a head behind its base when a trial merge (`git merge-tree`) is clean and no path overlaps, and `ship` merges pinned to the judged head.
- (b) A rebase whose patch is unchanged skips the slot queue: the land already reports `carry: yes`.
- (c) A merge queue that serialises land and ship per repository.

## Look at

- `docs/plans/2026-12-18-land-refuses-branch-behind-base.md` (active): the refusal this ticket measures. Its Phase 3 removes the `--force` re-land after a rebase, and its Non-goals leave `ship` and `merge-when-green` unchanged, so option (a) is new ground for both. Build on that plan; do not reopen its refusal.
- `docs/plans/2026-12-22-main-reuses-pr-legs.md`, Stock option: GitHub's merge queue needs a paid plan on private repositories, which bounds option (c).
- The `behind-base` refusal in `greengate land` (`reason: "behind-base"`, `carry`, `carry_files`).
- Step 1d in `~/.claude/skills/merge-when-green/SKILL.md` and the `greengate ship` pre-check.
- The land receipts for greenrack#406: `.git/worktrees/greenrack-wt-map-attrs/greengate/land/` in `/Users/fredericrous/Developer/Perso/greenrack` (they go when the worktree is swept; the rounds are recorded here).
- `greengate slots` for the wait reasons, and the host-slots wait measure (greengate #672).

## Answer looks like

Rounds per PR over two weeks, from the land journal, with how many of them had no path overlap with the new base commits; then the option kept, the reason, and a ticket for its change.

## Done when

The journal count is on record and one option is chosen, or all three are dropped with the numbers that justify it.

## Resolution

gist: keep (a): accept a behind head when the trial merge is clean and no path overlaps; 57% of rebase rounds in two weeks had no overlap.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f96-behind-base-refusal-restarts-the-gate-for-no-overlap.md

### Rounds per PR, two weeks

Pull requests merged from 2026-12-09 to 2026-12-23 in greengate, greenbelay,
grh, greenrack, relais and decisions. A round is a force-push that moved the
branch's fork point (GitHub `HeadRefForcePushedEvent`). It overlaps when a path
changed between the two fork points is also a path of the branch.

| Merged PRs | 0 rounds | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|---|
| 1550 | 1228 | 218 | 65 | 31 | 4 | 3 | 1 |

322 PRs (21%) took at least one round, 478 rounds in all. **274 of the 478
(57%) had no path overlap**; 204 overlapped. No-overlap rounds per repository:
relais 181, decisions 39, greenrack 23, greenbelay 17, greengate 12, grh 2.

### The land journal

The journal starts with the refusal (2026-12-19 to 2026-12-23, ten
repositories), so it cannot cover two weeks alone. It holds 108 `behind-base`
refusals on 98 branches; 97 matched a merged PR, and **85 of those (88%) had no
path overlap**. `carry` was `yes` on 99 of the 108. In the six GitHub
repositories, 58 of 74 refusals came before the branch had a pull request
(cheap: no gate had run), 16 on an open one, 13 of them with no overlap.

### Not counted

- Rebases before a branch's first push leave no force-push event.
- A force-push that moved the base for another reason counts as a round.
- The four Forgejo repositories are in the journal figures only: the client
  certificate expired on 2026-12-22 (homelab ticket
  `t182-renew-daddyshome-client-certificate`).
- How often a no-overlap merge would break the default branch is not measured.

Queue cost over 2026-12-11 to 2026-12-23 (`waits.jsonl`, 2164 waits of
`greenspotter-cli-probe`): median 465 s, 90th percentile 1145 s.

### Option kept: (a)

A branch behind its base goes on when `git merge-tree` is clean and no path
changed on the base since the fork point is a path of the branch. Any overlap,
conflict or unreadable answer refuses as today.

- It removes the round itself, for up to 57% of the rounds measured.
- `greengate ship` needs no change: it has no base check. Only `greengate land`
  and merge-when-green step 1d refuse.
- The risk is a semantic conflict between different files. All six
  repositories run CI on a push to `main`, on the merged tree, which no pull
  request leg can stand in for (`ci.pr-proof-reuse` needs an identical tree).
  A break shows there and is fixed forward.
- It changes `cli.land-refuses-behind-base` (ADR-0029), so the change writes a
  replacing record. The refusal stays for every other behind branch.

(b) dropped: it shortens the queue wait and removes no round (the rebased tree
still owes its gates and CI), and skipping admission adds load to a host
already over it.

(c) dropped: GitHub's merge queue needs an organisation-owned repository that
is public, or Enterprise Cloud
([source](https://raw.githubusercontent.com/github/docs/main/data/reusables/gated-features/merge-queue.md)).
relais and decisions belong to a user account and hold 220 of the 274
no-overlap rounds. A queue of our own would still run every round.

