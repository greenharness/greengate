---
status: active
branch: prog/follow-ups/land-rebase-recheck
repos: [greengate]
adrs: [ADR-0018, ADR-0029]
---
# greengate land refuses a branch that conflicts

## Goal

`greengate land` stops a branch that would conflict with its base before
any gate runs, names the conflicted paths, and prints the exact commands to
fix it. A branch that is only behind lands as today, with one line saying
how far behind it is. A rebased branch that is already on the remote is
refused before the gates run, with `greengate land --force` as the next
step, instead of being refused by the server after the suite. The check
must give the same answer every time and cost only a fetch and a `git
merge-tree`.

## Problem

- **Sessions leave branches unpushed for days.** When a session ends before
  its gated push, its branch can sit unpushed for days. By the time it is
  pushed, it conflicts with `main`, most often on programme `map.md` files.
- **Three docs PRs paid for it this week.** relais f133, relais t08 and
  greenrack f421 were each rebased by hand, then re-landed with
  `greengate land --detach --force` after a plain land was refused as
  `non-fast-forward`, and then given a fresh implementation review.
- **The review hook did not ask for those reviews.** The journal (2026-12-17)
  records `implementation-review unconfirmed no-plan` on every
  `land --detach` and every `--detach --force` of those three worktrees.
  Their only two denies read `tree=- review=unknown`:
  - a `greengate land --wait … | tail -4`, which is a command shape the
    guard cannot read;
  - a `land --detach` whose command the push-preview guard could not read.

  The re-reviews were the session's own choice. They were not a refusal by
  the hook.
- **Where the time actually went:** finding the conflict at the push, and a
  refusal that came only after the suite and gave no next step.
  `status_of_failed_push` in `land.rs` returns `Refused` with an empty
  `next`.
- **Probe of the review carry** (scratch repository, git 2.56.1):
  - a change on `main` two lines from the branch's hunk in `map.md` merges
    cleanly, but changes the branch patch's `git patch-id --verbatim`, so
    the review carry of ADR-0059 misses;
  - the same comparison with `git diff -U0` keeps the patch-id equal;
  - a change on the branch's own line makes `git merge-tree --write-tree
    --name-only` exit 1 and print `map.md`.
- **The forge does not require an up-to-date branch.** Branch protection
  returns 404 for `fredericrous/relais` and `greenharness/greengate`, and
  `ship` blocks only on `DIRTY` (`ship_run.rs` `conflict_verdict`).

## Non-goals

- No automatic rebase inside `land` (option a, see Options).
- `--force` is never added automatically: forcing stays a flag the person
  or agent types, and the guard reads it.
- No change to the review-validity rule (ADR-0059,
  `work.implementation-review-binding`). That rule is vendored from the
  decisions corpus and enforced by greenbelay. The open question below
  takes it to the person, and any change lands there, not here.
- No reminder for branches that were never pushed. greenbelay's
  `stale-base` notice already covers session start.
- No change to `ship`, to the tag land, or to the stamps and gates of
  ADR-0018.

## Options

**(b′) Recommended: refuse before the gates on a predicted conflict, and
note when the branch is only behind.**
- A fetch and `git merge-tree --write-tree --name-only` take under a second
  and give the same answer every time.
- The dry run that greenbelay's guard reads returns the same refusal, so
  the guard and the land agree.
- Every sha that gets pushed is still one the guard judged.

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
  would then have to rewrite the branch and the worktree inside a gate
  command.
- **It cannot handle the case that matters.** A conflict still has to stop
  the land.

**(b) Refuse every branch that is behind. Rejected.**
- `main` took 129 commits in 14 days in greengate, and 414 in relais.
- A branch that is behind but merges cleanly merges as it is.
- Forcing a rebase on every behind branch would add a force-push and a
  review-carry risk to every land, and prevent nothing.

**(c) Delta-review hint. Kept as an advisory field, not as a gate.**
- The hook already carries a review across a rebase when the branch patch
  and the rule files are unchanged (`reviewed-by-patch`).
- A second copy of that key in greengate would drift from greenbelay's.
- So land reports only the fact it computes anyway: the predicted merge is
  clean, and the files on `main` since the merge-base that the branch also
  touches. The hook stays the judge.

## Behaviour

- **Where the check runs.** In `land` (plain, `--force` and `--detach`),
  after `resolve()` and before `prestage`, so a refused land runs no gate.
  The tag land is untouched.
- **The base.** The first of `<remote>/HEAD`, `<remote>/main` and
  `<remote>/master` that exists, the same order greenbelay uses. With none,
  the check is skipped with one stderr line.
- **Fetching the base.**
  - The real land fetches the base with the network budget of
    `read_tip`.
  - A fetch that fails or times out skips the check with one line
    (`base not refreshed: <why>; conflict check skipped`), and the land goes
    on. The check is advice about the base: an offline remote is reported
    by the push itself.
  - The dry run does not fetch. It reads the remote-tracking ref already
    present, because the guard runs it on every land command. So the dry
    run and the real land can disagree after main moves. That is harmless:
    the real land refuses before pushing anything.
- **Behind and conflicting.** When `git merge-base --is-ancestor <base>
  HEAD` fails (the branch is behind) and `git merge-tree --write-tree
  --name-only <base> HEAD` exits 1:
  - exit 1, `status: "refused"`, and nothing fetched beyond the base;
  - a new JSON field `conflicts`, an array of the paths;
  - stderr, as an example:

    ```
    greengate: land: the branch conflicts with origin/main (12 commits behind): docs/programmes/follow-ups/map.md
        git rebase origin/main
        greengate land --force   (only when the branch is already on the remote)
    ```

  - `next` holds the two commands. The second is printed only when the
    remote branch exists.
- **Behind and clean.**
  - The land goes on.
  - One stderr line: `greengate: land: 12 commits behind origin/main;
    merges cleanly`.
  - JSON gains `behind: 12` and `base: "origin/main"`, plus
    `base_overlap`: the paths that changed on the base since the merge-base
    and that the branch also changes. These are the files where a rebase
    would move the review's context (option c's fact).
- **Up to date.** No line, `behind: 0`.
- **Non-fast-forward in plain mode.**
  - When the remote branch exists and its tip is not an ancestor of HEAD
    (the branch was rebased after an earlier push), land refuses before
    `prestage`: exit 1,
    `the remote branch has commits HEAD does not; land --force replaces it
    with a lease on <short tip>`, and `next: ["greengate land --force"]`
    (`greengate land --detach --force` for a detached land).
  - With `--force`, land behaves as today: the lease on the tip it read.
- **The dry run.** It reports the same conflict and non-fast-forward
  refusals from local refs. greenbelay's guard already maps `refused` to
  `Answer::Refused(why)`, so the guard says the reason without any change
  in greenbelay.
- **Git older than 2.38.** It has no `merge-tree --write-tree`. Exit 129 or
  `unknown option` skips the check with one line naming the git version.
- **The pre-push advisory.** `pre-push-pull-rebase` step 4 suggests `git
  merge origin/main`, which contradicts this plan. It is reworded to
  `git rebase <remote>/<default>`, keeps its advisory role for bare `git
  push`, and says that `greengate land` checks for conflicts.

## Code review

- greengate: backend, lang:rust, unix, tui, architect (architect: land's dry-run JSON is read by greenbelay's guard, a cross-repository contract; ops, ui left out: no such files)

## Phases

- [ ] Phase 1 — decision record before code (`cli.compat.interface-is-public`): `adr/0029-land-refuses-a-conflicting-branch.md` (number 0027 is taken on the t11 branch; 0029 is free on every branch), `adr/HEADS.md`.
- [ ] Phase 2 — base check and early non-fast-forward refusal: `crates/greengate-runtime/src/land.rs` (a pure `base_verdict` over the git answers, its call before `prestage`, `dry_run_branch`), `crates/greengate-runtime/src/land_outcomes.rs` (the JSON fields `behind`, `base`, `conflicts`, `base_overlap`), `crates/greengate-runtime/src/land_detach.rs` (a detached land refuses at launch, before the worker starts).
- [ ] Phase 3 — advisory wording: `crates/greengate-runtime/src/hooks/pull_rebase.rs`.
- [ ] Phase 4 — tests and docs: `crates/greengate/tests/it/flows/land.rs`, `crates/greengate/tests/it/land.rs`, `docs/coding-flow.md`, `README.md`, `changes/land-refuses-conflicting-branch.md`.
- [ ] 🧑 decision: the review-validity rule (open question 1). It is not a phase here: when the person picks a change, it becomes a decisions record and a greenbelay ticket.

## Verification

Each row is a test in `tests/it/flows/land.rs` against a bare `origin`. The
fixture is the probe above: `map.md` with seven lines, and the branch
changes line 5.

- Conflict: `main` changes line 5, and the branch is not on the remote.
  `greengate land --json` → exit 1, `conflicts == ["map.md"]`, `next[0] ==
  "git rebase origin/main"`, the bare repository has no `feat`, and no gate
  stamp or rehearsal record was written (no gate ran) → _observed at F2_.
- Same state, `greengate land --dry-run --json` → `status: "refused"`, the
  same `conflicts`, no fetch (the remote-tracking ref's mtime is unchanged)
  → _observed at F2_.
- Behind and clean: `main` changes line 3 → exit 0, the remote branch is
  the pushed sha, `behind == 1`, `base_overlap == ["map.md"]`, and one
  stderr line `1 commits behind origin/main; merges cleanly` (the plural
  wording is fixed in Phase 2) → _observed at F2_.
- Up to date → exit 0, `behind == 0`, and no base line on stderr →
  _observed at F2_.
- Non-fast-forward: land `feat`, then amend and land again without
  `--force` → exit 1 before the gates, `next == ["greengate land
  --force"]`, and the remote is unchanged. Then `--force` → exit 0 with the
  lease → _observed at F2_.
- Detached: the conflict state with `greengate land --detach --json` → exit
  1 at launch, and no receipt worker started → _observed at F2_.
- Unreachable base: the remote URL points to a missing path for the fetch
  only (a `pushurl` that still works) → the skip line, and the land goes on
  → _observed at F2_.
- Unit: `base_verdict` over hand-written git answers (ancestor yes or no,
  merge-tree exit 0, 1 or 129, an empty path list) gives the four verdicts
  → _observed at F2_.

## Open questions for the person

1. **Review validity across a rebase (ADR-0059, decisions corpus).** Today
   a review carries when the branch patch's `git patch-id --verbatim` (3
   lines of context) is unchanged and no rule file moved. Choose one:
   - **a. Keep the rule as it is.** Main moving lines near a hunk, which is
     common in `map.md` tables, owes a delta review (`review-brief
     --interdiff` keeps it small).
   - **b. Compute the key with zero context (`-U0`).** A clean rebase whose
     own lines are unchanged keeps the review, as the probe showed. The
     cost: the review no longer notices that the code right next to the
     reviewed lines changed. A docs-only variant would apply `-U0` to `.md`
     files only.
   - **c. Extend the `CHANGELOG.md` exception of ADR-0059 to
     `docs/programmes/**/map.md`.** This is the narrowest change, aimed at
     the files that actually conflict.

   Rule files may matter more than context lines. Main changed a rule file
   (`.adr`, `.adr.yaml`, `AGENTS.md`, `CLAUDE.md`, `.claude`) in 16 commits
   in 14 days in greengate, 28 in relais and 9 in greenbelay. The pack
   refreshes count among these. A rebase over any one of them owes a review
   under every option above. Should a refresh that only vendors the pack
   be left out of the rules fingerprint?
2. **A branch that is behind but clean.** Land and note it, as planned, or
   refuse past a threshold (for example 50 commits, or any `base_overlap`)?
3. **A configurable severity.** Add a `greengate.land.baseConflict =
   refuse|warn` setting, default `refuse`, or no setting?

## Decision log

- 2026-12-18 — Written as a plan only. Per the brief, no `/plan-review` was
  run, so there is no `plan-id` and no `## Review panel` yet; the panel
  runs before approval.
- 2026-12-18 — Option (b′) recommended over (a), (b) and (c), for the
  reasons under Options.
