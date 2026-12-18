---
status: active
branch: prog/follow-ups/land-rebase-recheck
repos: [greengate]
adrs: [ADR-0018, ADR-0029]
---
# greengate land refuses a branch behind its base

## Goal

`greengate land` refuses a branch whose base has moved past it, before any
gate runs. The refusal names the conflicted paths when there are any, and
prints the exact commands that fix it. After that rebase, the land tells
the agent whether the implementation review will carry over, and the re-land
takes no force flag the agent has to remember. The check must give the same
answer every time and cost only a fetch, `git merge-base` and `git
merge-tree`.

## Problem

- **Sessions leave branches unpushed for days.** When a session ends before
  its gated push, its branch can sit unpushed for days. When it is finally
  pushed, it conflicts with `main`, most often on programme `map.md` files.
- **The merge refuses a behind branch on every path.** The
  `merge-when-green` skill, step 1d, refuses to merge any head that does
  not contain its base, on every forge and in both modes. Its fix is the
  same chain every time: rebase, `amont land`, the checks again, the review
  again.
- **This week it cost three rebase cycles.** relais f133, relais t08 and
  greenrack f421 each needed a rebase, then a `greengate land --detach
  --force` after a plain land was refused as `non-fast-forward` (after the
  suite, with an empty `next`, from `status_of_failed_push` in `land.rs`),
  then a fresh review.
- **The forge is not what refuses.** Branch protection returns 404 for
  `fredericrous/relais` and `greenharness/greengate`, and `ship` blocks only
  on `DIRTY`. Step 1d is the one that refuses.
- **The review hook did not ask for those reviews.** The journal
  (2026-12-17) records `implementation-review unconfirmed no-plan` on every
  `land --detach` and every `--detach --force` of those worktrees. The only
  denies read `tree=- review=unknown`: one is a `land --wait … | tail -4`
  the guard could not read, the other a `land --detach` the preview guard
  could not read. So on those plan-less docs branches the fresh reviews
  were the sessions' own choice. On a branch with a plan, the hook judges
  the rebased tree as described next.
- **Probe of the review carry** (scratch repository, git 2.56.1, `map.md`
  with seven lines, the branch changes line 5):
  - `main` changes line 3: the merge is clean, but the branch patch's `git
    patch-id --verbatim` changes, so ADR-0059's `reviewed-by-patch` carry
    misses;
  - the same comparison with `git diff -U0` keeps the patch-id equal;
  - `main` changes line 5: `git merge-tree --write-tree --name-only` exits 1
    and prints `map.md`.

## Non-goals

- No automatic rebase inside `land` (option a, see Options).
- No change to the review-validity rule (ADR-0059,
  `work.implementation-review-binding`). That rule is vendored from the
  decisions corpus and enforced by greenbelay; open question 1 takes it to
  the person.
- No reminder for branches that were never pushed. greenbelay's
  `stale-base` notice covers session start.
- No change to `ship`, to the tag land, to `merge-when-green`, or to the
  stamps and gates of ADR-0018.

## Options

**(b) Recommended: refuse a branch behind its base before the gates, with
the exact commands, the conflicted paths, and the carry fact (c) on the
refusal.**
- It refuses exactly what step 1d of `merge-when-green` would refuse
  later, but at the start of the land, before a suite or a PR round runs on
  a head that cannot merge.
- A fetch, `merge-base --is-ancestor` and `merge-tree` take under a second
  and give the same answer every time.
- The dry run that greenbelay's guard reads gives the same refusal, so the
  guard and the land agree, and every sha that gets pushed is one the guard
  judged.

**(a) Auto-rebase, re-run the gates, force-with-lease. Rejected.**
- **It breaks the guard.** greenbelay judges a land by running
  `land --dry-run --json` and reviewing the `pushed` sha it reports
  (`greenbelay-guard` `push_target::resolve_for`). A rebase inside the land
  would push a sha that neither the implementation-review guard nor the
  preview guard judged.
- **It breaks detached lands.** A detached land pins the sha it judged and
  never pushes another one (`land.rs`, `head_moved`).
- **Making the dry run predict the rebased sha is not enough.** It would
  need a deterministic `git replay` with a pinned committer date, and land
  would then rewrite the branch and the worktree inside a gate command.
- **It cannot handle the case that matters.** A conflict still has to stop
  the land.

**(c) on its own (a delta-review hint). Folded into (b).**
- The hook already carries a review across a rebase when the branch patch
  and the rule files are unchanged (`reviewed-by-patch`).
- A second copy of that key in greengate could drift from greenbelay's, so
  land reports the fact as advice, computed the same documented way, and
  the hook stays the judge.

**Conflict-only refusal. Rejected.** It would let a branch that is behind
but clean land, and that branch would then wait at step 1d for the same
rebase and the same review.

## Behaviour

- **Where the check runs.** In `land` (plain, `--force` and `--detach`),
  after `resolve()` and before `prestage`, so a refused land runs no gate.
  The tag land is untouched.
- **The base.** The first of `<remote>/HEAD`, `<remote>/main` and
  `<remote>/master` that exists, the same order greenbelay uses.
  - With none of them, the check is skipped with one stderr line.
  - A protected branch is refused earlier, by `resolve()`, as today.
- **Fetching the base.**
  - The real land fetches the base with the network budget of
    `read_tip`.
  - When the fetch fails or times out, the check is skipped with one line
    (`base not refreshed: <why>; base check skipped`), and the land goes on.
  - The dry run does not fetch: the guard runs it on every land command, so
    it reads the remote-tracking ref already present. The real land then
    refuses anything the dry run missed, before pushing anything.
  - The guard maps the dry run's `refused` to `Answer::Refused`, but it
    reads the reason from a line starting `amont: land: `. greengate prints
    `greengate: land: `, so the guard shows its fallback text, "amont
    refuses this land", for every greengate refusal today, this one
    included. Teaching the guard the `greengate:` prefix is a one-line
    greenbelay follow-up, filed to the inbox and outside this plan.
- **Behind.** When `git merge-base --is-ancestor <base> HEAD` fails:
  - exit 1, `status: "refused"`, and nothing pushed;
  - stderr, as an example:

    ```
    greengate: land: the branch is 12 commits behind origin/main; a merge would refuse it
    greengate: land: conflicts: docs/programmes/follow-ups/map.md
    greengate: land: after the rebase, the review carries: no (main changed lines next to the branch's in map.md)
        git rebase origin/main
        greengate land
    ```

  - JSON gains `base`, `behind`, and `conflicts` (the paths from
    `merge-tree --name-only`, or empty) and `carry`. `next` holds the two
    commands.
- **The carry fact (option c).** Land checks that the merged tree from
  `merge-tree` has the same branch patch as HEAD, with no rule file moved.
  - **The patch:** `git diff --binary <base> <merged> -- . ':!docs/plans'`
    against `git diff --binary <merge-base> HEAD -- . ':!docs/plans'`, each
    through `git patch-id --verbatim`.
  - **The rule files:** `AGENTS.md`, `CLAUDE.md`, `.adr.yaml`, `.adr/` and
    `.claude/`, unchanged between the merge-base and the base.
  - **The answer:** `carry: "yes"`, `"no"` (with the files whose patch
    changed, or the rule files that moved) or `"unknown"` (a conflict, or a
    git command that failed).
  - This is advice, worded as a prediction. greenbelay's hook stays the
    judge. The `CHANGELOG.md` notes-moved key is not reproduced: a branch
    whose only changed context is the changelog reads `no`, with that file
    named.
- **Up to date.** Land goes on as today; JSON `behind: 0`.
- **The re-land after the rebase needs no `--force` flag.**
  - In plain mode, when the remote branch exists and its tip is not an
    ancestor of HEAD, land replaces the remote branch only under two
    conditions. First, the remote tip is reachable from an entry of the
    local branch's reflog (`git reflog show --format=%H refs/heads/<branch>`,
    then `merge-base --is-ancestor`), the test `--force-if-includes` makes.
    Second, the remote tip is still the one land read. Land does the
    reflog test itself: git ignores `--force-if-includes` when the lease
    names an exact sha (`git-push(1)`). It then pushes with
    `--force-with-lease=<dst>:<tip>`, as `--force` does today.
  - The dry run reports `lease: true` and `lease_reason: "rebased"`. The
    guard judges the same sha it does today, so nothing changes in
    greenbelay.
  - A remote tip that is not in the reflog, because another writer pushed
    it, is refused before `prestage` with `next: ["git fetch <remote>
    <branch>", "git log HEAD..<remote>/<branch>"]`. It is never replaced.
  - `--force` keeps its current meaning: a lease on the tip that was read,
    with no reflog condition.
- **Git older than 2.38.** It has no `merge-tree --write-tree`, so the
  conflict and carry facts are skipped with one line naming the git
  version. The behind refusal still holds.
- **The pre-push advisory.** `pre-push-pull-rebase` step 4 suggests `git
  merge origin/main`, which contradicts this plan and `merge-when-green`.
  It is reworded to `git rebase <remote>/<default>`, then `greengate land`.

## Code review

- greengate: backend, lang:rust, unix, tui, architect (architect: land's dry-run JSON and its lease are read by greenbelay's guard, a cross-repository contract; ops, ui left out: no such files)

## Phases

- [ ] Phase 1 — decision record before code (`cli.compat.interface-is-public`): `adr/0029-land-refuses-a-branch-behind-its-base.md` (number 0027 is taken on the t11 branch; 0029 is free on every branch), `adr/HEADS.md`.
- [ ] Phase 2 — base check and carry fact: `crates/greengate-runtime/src/land.rs` (a pure `base_verdict` over the git answers, its call before `prestage`, `dry_run_branch`), `crates/greengate-runtime/src/land_outcomes.rs` (JSON `base`, `behind`, `conflicts`, `carry`, `lease_reason`), `crates/greengate-runtime/src/land_detach.rs` (a detached land refuses at launch, before the worker starts).
- [ ] Phase 3 — the re-land of the land's own rebase: `crates/greengate-runtime/src/land.rs` (a pure reflog-includes test, the automatic lease in plain mode, a pre-`prestage` refusal for a foreign remote tip).
- [ ] Phase 4 — advisory wording: `crates/greengate-runtime/src/hooks/pull_rebase.rs`.
- [ ] Phase 5 — tests and docs: `crates/greengate/tests/it/flows/land.rs`, `crates/greengate/tests/it/land.rs`, `docs/coding-flow.md`, `README.md`, `changes/land-refuses-branch-behind-base.md`.
- [ ] 🧑 decision: the review-validity rule (open question 1). It is not a phase here: when the person picks a change, it becomes a decisions record and a greenbelay ticket.

## Verification

Each row is a test in `tests/it/flows/land.rs` against a bare `origin`. The
fixture is the probe above: `map.md` with seven lines, and the branch
changes line 5.

- Behind and conflicting: `main` changes line 5, and the branch is not on
  the remote. `greengate land --json` → exit 1, `conflicts ==
  ["map.md"]`, `carry == "unknown"`, `next == ["git rebase origin/main",
  "greengate land"]`, the bare repository has no `feat`, and no rehearsal
  record was written → _observed at F2_.
- Behind and clean, context moved: `main` changes line 3 → exit 1,
  `conflicts == []`, `carry == "no"` naming `map.md` → _observed at F2_.
- Behind and clean, far away: `main` adds an unrelated file → exit 1,
  `carry == "yes"` → _observed at F2_.
- Behind and a rule file moved: `main` changes `AGENTS.md` → `carry ==
  "no"` naming `AGENTS.md` → _observed at F2_.
- Dry run in the conflicting state: `land --dry-run --json` →
  `status: "refused"`, the same `conflicts`, and no fetch (the
  remote-tracking ref is unchanged) → _observed at F2_.
- Up to date → exit 0, the remote branch is the pushed sha, `behind == 0`
  → _observed at F2_.
- Rebased re-land: land `feat`, move `main`, `git rebase origin/main`,
  `greengate land` (no flag) → exit 0, the remote is the new sha, `lease_reason ==
  "rebased"` → _observed at F2_.
- Foreign tip: push another commit to `origin/feat` from a second clone,
  then `greengate land` → exit 1 before the gates, the remote is unchanged,
  `next[0] == "git fetch origin feat"` → _observed at F2_.
- Detached: the conflicting state with `greengate land --detach --json` →
  exit 1 at launch, no worker started → _observed at F2_.
- Unreachable base fetch: the fetch URL points to a missing path, the
  `pushurl` still works → the skip line, and the land goes on →
  _observed at F2_.
- Unit: `base_verdict` over hand-written git answers (ancestor yes or no;
  merge-tree exit 0, 1 or 129; patch-ids equal or not; rule paths moved or
  not) gives each verdict and `carry` value → _observed at F2_.

## Decided questions

1. **Review validity across a rebase (ADR-0059, decisions corpus).**
   Decided 2026-12-18 by the person's delegation: **option c**, extend the
   `CHANGELOG.md` exception of ADR-0059 to `docs/programmes/**/map.md`.
   A review carries across a rebase when the branch patch is unchanged
   apart from context lines that fall in those files, and no rule file
   moved. Options a (keep the rule) and b (`-U0` for every file) lost: b
   blinds the review to code that changed next to the reviewed lines,
   and the files that actually conflict are the maps. This plan only
   reports `carry`; the rule itself lives in greenbelay's hook and in
   ADR-0059, so the change is follow-up ticket f428 (decisions:follow-ups/f428-greenbelay-review-carries-map-and-pack-rebases) there (amend ADR-0059,
   teach the `reviewed-by-patch` key the new path, mirror it in land's
   `carry` computation). Until it ships, land reports `carry: no` with the
   map named, as it does for the changelog.

   Pack-only refreshes, decided 2026-12-18 by the agent on the person's
   instruction: **left out of the rules fingerprint.** A commit on the base
   that changes only the vendored pack (`.adr/packs/`) does not void a
   review; the push gate's adr lint still runs on the rebased tree, so a
   rule the new pack makes mechanical is still enforced. Rule files a person
   or agent edits (`AGENTS.md`, `CLAUDE.md`, `.adr.yaml`, `.claude/`) still
   void it. Main changed a rule file in 16 commits in 14 days here, 28 in
   relais, 9 in greenbelay, mostly pack refreshes, so this is where the
   saving is. Like option c, the rule change is greenbelay's follow-up.
2. **The re-land without a force flag.** Decided 2026-12-18 by the agent:
   **replace automatically** when the remote tip is in the local reflog and
   unchanged since land read it, as the plan proposes. A tip another writer
   pushed is still refused. `--force` keeps its meaning.
3. **A configurable severity.** Decided 2026-12-18 by the agent: **no
   setting.** Every repository merges through step 1d, so a `warn` mode
   would only move the refusal later. Add one when a repository needs it.

## Decision log

- 2026-12-18 — Written as a plan only. Per the brief, no `/plan-review` was
  run, so there is no `plan-id`, no `## Review panel` and no machine
  comment yet. `greenbelay plan-panel --code-review` needs that comment, so
  the `## Code review` line was written by hand from the Phases' files, and
  the panel runs before approval.
- 2026-12-18 — Option (b) with (c) on its refusal, over (a), over (c) on
  its own, and over refusing only on a conflict. The reason:
  `merge-when-green` step 1d refuses every behind head, so a land that lets
  one through only moves the refusal later.
- 2026-12-18 — The first draft refused only on a conflict, on the belief
  that the forge does not require an up-to-date branch. It was rewritten
  once step 1d was read.
- 2026-12-18 — Review validity across a rebase: option c (extend ADR-0059's
  `CHANGELOG.md` exception to `docs/programmes/**/map.md`), chosen by the
  agent on the person's instruction to decide, over a (no change) and b
  (`-U0` everywhere). The rule change itself is a follow-up in greenbelay
  and the decisions corpus, not a phase of this plan.
- 2026-12-18 — Q1 rider (pack-only refreshes left out of the rules
  fingerprint), Q2 (automatic lease re-land) and Q3 (no setting) decided by
  the agent on the person's instruction to answer the open questions.
