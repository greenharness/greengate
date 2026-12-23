+++
type = "task"
mode = "afk"
status = "open"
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
