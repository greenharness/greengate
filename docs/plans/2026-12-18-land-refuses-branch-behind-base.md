---
status: active
branch: prog/follow-ups/land-rebase-recheck
repos: [greengate]
adrs: [ADR-0018, ADR-0029 (corpus: agent-lands-the-plan)]
plan-id: p-01MA5DH7G3X4CBH994CCD45HDE
---
# greengate land refuses a branch behind its base

## Review panel

👉 **Decide:** none — approve if refusing a behind branch before the gates saves more rebase cycles than it costs.
📍 greengate · 5 phases · 1 release · next: greenbelay's guard plan released, then Phase 1. Panel: backend, lang:rust, tui, unix, architect, po (sonnet), codex.
**Changed by review:** guard work split into greenbelay's plan; reflog test matches Git's `--force-if-includes` window; Phase 3 its own release, `carry` advisory until f428.
**Verdicts:** all approve-with-changes, codex one blocking (split out); 6 carried; words 2573 → 3624 (×1.41, person decisions and blocking fixes); remove 0, merge 0 (backend#6 merge rejected).

## Picture

```
land
  resolve -> base check (fetch, merge-base, merge-tree)
     |- behind -> refuse: exit 1, no gate runs, next = rebase + land
     |- no base / fetch failed -> skip with one line -> remote tip check
     `- up to date -> remote tip check
  remote tip check (reflog test)
     |- foreign tip -> refuse before prestage (foreign-tip)   [Phase 3]
     |- rebased tip -> lease_reason rebased   [Phase 3]
     `- ancestor -> plain push
  then prestage -> gates -> lease -> push
```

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
- A fetch, `merge-base --is-ancestor` and `merge-tree` are expected to take under a second (to be measured in F2) and give the same answer every time; the real land's carry computation has a 10 s timeout and reads `unknown` when it expires. Greenbelay gives the whole dry-run process 3 s, so all dry-run ancestry, conflict, carry and reflog work shares a 2 s deadline, leaving time to emit JSON. Diagnostic subprocesses are cancelled and reaped on expiry; an established behind refusal is preserved, unavailable carry reads `unknown`, and an unfinished base check is marked skipped. A stalled-diagnostics test through greenbelay's probe receives valid JSON before its deadline.
- A dry-run refusal based on remote state does not guarantee that the real land refuses: a failed fetch skips the base check. So a `behind-base` or `foreign-tip` refusal names the `pushed` sha and `dst`, and greenbelay's plan "The guard judges a land the dry run refuses on remote state" (`greenbelay:docs/plans/2026-12-18-guard-judges-conditional-land-refusals.md`) judges such a refusal like a would-land. That plan is released and installed, not only merged, before Phase 2 ships: until then an installed older guard reads a new refusal as `Refused`.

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
  - The real land fetches the base with the network budget and no-prompt environment of `read_tip` (`GIT_TERMINAL_PROMPT=0`, `GIT_ASKPASS=true`, stdin from `/dev/null`), using the explicit refspec `+refs/heads/<b>:refs/remotes/<r>/<b>`. It prints `greengate: land: fetching <base>` when it runs past 1s; `--quiet` hides only that progress line; the skip lines stay on stderr, because they report a safety check that did not run.
  - When the fetch fails or times out, the check is skipped with one line
    (`base not refreshed: <why>; base check skipped`), and the land goes on.
  - The dry run does not fetch: the guard runs it on every land command, so
    it reads the remote-tracking ref already present. The real land then
    refuses anything the dry run missed, before pushing anything.
  - The dry run touches no refs; `merge-tree --write-tree` leaves unreferenced loose objects that `gc` collects.
  - The guard maps the dry run's `refused` to `Answer::Refused`, but it
    reads the reason from a line starting `amont: land: `. greengate prints
    `greengate: land: `, so the guard shows its fallback text, "amont
    refuses this land", for every greengate refusal today, this one
    included. Teaching the guard the `greengate:` prefix is part of greenbelay's plan
    named in Options (b); no separate ticket.
- **Behind.** When `git merge-base --is-ancestor <base> HEAD` fails:
  - exit 1, `status: "refused"`, `reason: "behind-base"` (the stable discriminator; exit 0 landed, exit 1 refused, the usage and gate-failure codes unchanged), and nothing pushed;
  - stderr, as an example:

    ```
    greengate: land: the branch is 12 commits behind origin/main; a merge would refuse it
    greengate: land: conflicts (1): docs/programmes/follow-ups/map.md
    greengate: land: after the rebase, the review carries (advisory, until f428): no (main changed lines next to the branch's in map.md)
        git rebase origin/main
        greengate land
    ```

  - JSON gains `pushed` (the sha HEAD would push) and `dst` (the full `refs/heads/<branch>` ref) on every `behind-base` and `foreign-tip` refusal, real and dry run, plus `base`, `behind`, `conflicts` (the paths from
    `merge-tree --write-tree --name-only -z --no-messages`, parsed NUL-separated and printed shell-quoted, or empty; at most five on stderr with "and N more", the full list in JSON) and `carry`. `next` holds the commands, and every printed remote and branch name is shell-quoted. The second command keeps the flags of the refused land (`--detach`, `--force`), so a copy-paste repeats the same land. Until Phase 3 ships, the second command also carries `--force`, because a plain re-land after a rebase is refused as `non-fast-forward` after the suite; the `next == ["git rebase origin/main", "greengate land"]` row and the re-land rows apply from Phase 3.
- **The carry fact (option c).** Land checks that the merged tree from
  `merge-tree` has the same branch patch as HEAD, with no rule file moved.
  - **The patch:** `git diff --binary <base> <merged> -- . ':!docs/plans'`
    against `git diff --binary <merge-base> HEAD -- . ':!docs/plans'`, each
    through `git patch-id --verbatim`.
  - **The rule files:** `AGENTS.md`, `CLAUDE.md`, `.adr.yaml`, `.adr/` and
    `.claude/`, unchanged between the merge-base and the base. Until f428 ships, a pack-only refresh reads `no`: land mirrors the hook as shipped. Comparing land's `carry` with the hook on a shared fixture is a follow-up ticket.
  - **The answer:** `carry: "yes"`, `"no"` (with the files whose patch
    changed, or the rule files that moved) or `"unknown"` (a conflict, or a
    git command that failed).
  - Advisory only until f428 ships: the JSON carries `carry`, and the refusal prints it labelled `(advisory)`, never as a fact; the next-step commands never depend on it. greenbelay's hook stays the
    judge. The `CHANGELOG.md` notes-moved key is not reproduced: a branch
    whose only changed context is the changelog reads `no`, with that file
    named.
- **Up to date.** Land goes on as today; JSON `behind: 0`. When the check is skipped, JSON gives `behind: null`, `carry: "unknown"`, `base_check: "skipped"` and `base_check_reason`.
- **Journal.** Each refusal and each automatic lease writes one journal line (`behind`, `carry`, conflicted paths, `lease_reason`), so the predicted `carry` can be compared with the hook's verdict.
- **The re-land after the rebase needs no `--force` flag.**
  - In plain and detached mode (a detached land keeps its pinned sha), when the remote branch exists and its tip is not an
    ancestor of HEAD, land replaces the remote branch only under two
    conditions. First, the remote tip is inside the candidate window of Git's `--force-if-includes`, not any reflog entry: reflog timestamps are read, the cutoff is the matching remote-tracking ref's latest reflog timestamp (with Git's boundary-entry handling), and that tracking ref must identify the remote tip read for this attempt. Missing or mismatched tracking evidence never authorizes an automatic lease, and eligibility is recomputed for each attempt. Differential fixtures check this against Git's inclusion check: a recent rebase qualifies, and a remote tip restored after a local reset does not qualify through an older reflog entry.
    Second, the remote tip is still the one land read. Land does the
    reflog test itself: git ignores `--force-if-includes` when the lease
    names an exact sha (`git-push(1)`). It then pushes with
    `--force-with-lease=<dst>:<tip>`, as `--force` does today. It prints one stderr line first: `greengate: land: replacing <remote>/<branch> <old7>..<new7> (rebased)`, and the receipt JSON carries `lease_reason`.
  - A reflog entry that is missing, or whose tip is not in the object database (`merge-base --is-ancestor` exits 128), reads as foreign, not as an error. The lease is set per attempt, so the `PUSH_AGAIN` retry keeps it.
  - The dry run reports `lease: true` and `lease_reason: "rebased"` when automatic replacement qualifies. It answers for the force mode it is given; greenbelay's plan above passes the command's `--force` to it.
  - A remote tip that is not in the reflog, because another writer pushed
    it, is refused before `prestage` (exit 1, `status: "refused"`, `reason: "foreign-tip"`, with `pushed` and `dst` in the JSON) with `next: ["git fetch <remote>
    <branch>", "git --no-pager log --oneline HEAD..<remote>/<branch>"]`. It is never replaced.
    The message reads `<remote>/<branch> has commits this branch never had (another writer pushed); land will not replace them`, and a third `next` entry says to rebase onto it, or to use `--force` to replace it on purpose.
  - `--force` keeps its current meaning: a lease on the tip that was read,
    with no reflog condition.
- **Git older than 2.38.** It has no `merge-tree --write-tree`, so the
  conflict and carry facts are skipped with one line naming the git
  version. The behind refusal still holds.
- **The pre-push advisory.** `pre-push-pull-rebase` step 4 suggests `git
  merge origin/main`, which contradicts this plan and `merge-when-green`.
  It is reworded to `git rebase <remote>/<default>`, then `greengate land`
  (`greengate land --force` until Phase 3's lease ships, as in land's own
  `next`; one command per line).

## Code review

- greengate: backend, lang:rust, unix, tui, architect (architect: land's dry-run JSON and its lease are read by greenbelay's guard, a cross-repository contract; ops, ui left out: no such files)

## Phases

- [x] Phase 1 — decision record before code (`cli.compat.interface-is-public`): `adr/0029-land-refuses-a-branch-behind-its-base.md` (greengate ADR-0029, local to this repository,: 0027 is taken on the t11 branch, and the corpus ADR-0029 is a different record), `adr/HEADS.md`.
- [x] Phase 2 (after greenbelay's `2026-12-18-guard-judges-conditional-land-refusals` is released and installed) — base check and carry fact: `crates/greengate-runtime/src/land.rs` (a pure `base_verdict` over the git answers, its call before `prestage`, `dry_run_branch`), `crates/greengate-runtime/src/land_outcomes.rs` (JSON `base`, `behind`, `conflicts`, `carry`, `lease_reason`), `crates/greengate-runtime/src/land_detach.rs` (a detached land refuses at launch, before the worker starts).
- [ ] Phase 3 (its own release, shipped only after a week of Phase 2 journal data) — the re-land of the land's own rebase: `crates/greengate-runtime/src/land.rs` (a pure reflog-includes test, the automatic lease in plain mode, a pre-`prestage` refusal for a foreign remote tip).
- [x] Phase 4 — advisory wording: `crates/greengate-runtime/src/hooks/pull_rebase.rs`, with a test in `crates/greengate/tests/it/pull_rebase.rs` that it names `git rebase` and not `git merge`. Done 2026-12-20: the advisory prints `git rebase <remote>/<default>` (shell-quoted) and `greengate land --force` on two lines (the `--force` as in land's own `next`, with a `holds-until` marker to drop it in Phase 3); the diverged-branch advice (`git pull --rebase` or `git merge` of the branch's own upstream) is a different case and stays.
- [ ] Phase 5 — tests and docs: `crates/greengate/tests/it/flows/land.rs`, `crates/greengate/tests/it/land.rs`, `docs/coding-flow.md`, `README.md`, `changes/land-refuses-branch-behind-base.md`.
- [ ] 🧑 decision: the review-validity rule (open question 1). It is not a phase here: when the person picks a change, it becomes a decisions record and a greenbelay ticket.

## Verification

Each row is a test in `tests/it/flows/land.rs` against a bare `origin`. The
fixture is the probe above: `map.md` with seven lines, and the branch
changes line 5.

- Refusal contract: `behind-base` and `foreign-tip` refusals, real and dry run, carry `pushed` and `dst == refs/heads/<branch>`; the same fixture with and without `--force` answers for the mode given → `behind-base`: `assert_behind_refusal` on the real land, its dry run, `--force` and `--dry-run --force` (`lease: true`), all exit 1 with `pushed`, `dst == refs/heads/feat`, `base == origin/main` (observed 2026-12-19). `foreign-tip`: Phase 3, not run.
- JSON compatibility: greenbelay's `resolve_for` parser reads the dry-run JSON for the refused, skipped (`behind: null`) and lease-rebased cases with no error, and ignores unknown fields → greenbelay 6.35.0's `land::tests` parse greengate's refused, skipped (`behind: null`) and rebased shapes with unknown fields (`greengates_skipped_and_rebased_shapes_and_unknown_fields_parse`, released and installed by Homebrew 2026-12-19); not run against this binary.
- Behind and conflicting: `main` changes line 5, and the branch is not on
  the remote. `greengate land --json` → exit 1, `conflicts ==
  ["map.md"]`, `carry == "unknown"`, `next == ["git rebase origin/main",
  "greengate land"]`, the bare repository has no `feat`, and no rehearsal
  record was written → `a_conflicting_base_refuses_before_the_gates_and_the_dry_run_agrees`: exit 1, `conflicts == ["map.md"]`, `carry == "unknown"`, no `feat` on origin, no rehearsal record, one journal line; `next` ends `greengate land --force` until Phase 3 (observed 2026-12-19).
- Behind and clean, context moved: `main` changes line 3 → exit 1,
  `conflicts == []`, `carry == "no"` naming `map.md` → `context_moved_next_to_the_branch_reads_carry_no` passed (observed 2026-12-19).
- Behind and clean, far away: `main` adds an unrelated file → exit 1,
  `carry == "yes"` → `an_unrelated_change_on_the_base_reads_carry_yes` passed (observed 2026-12-19).
- Behind and a rule file moved: `main` changes `AGENTS.md` → `carry ==
  "no"` naming `AGENTS.md` → `a_moved_rule_file_reads_carry_no_and_names_it` passed (observed 2026-12-19).
- Behind and a pack-only change: `main` changes only `.adr/packs/x` → `carry == "no"` naming `.adr/packs/x` (until f428) → the same test's second case passed (observed 2026-12-19).
- Dry run in the conflicting state: `land --dry-run --json` →
  `status: "refused"`, the same `conflicts`, and no fetch (the
  remote-tracking ref is unchanged) → in the conflicting test: refused, same conflicts, tracking ref unchanged, no journal line (observed 2026-12-19).
- Stale tracking ref: `main` moves on the remote without a fetch in the fixture; `land --dry-run --json` says up to date, and the real land refuses before pushing → in the conflicting test: the dry run on the stale ref says would-land, the real land fetches and refuses (observed 2026-12-19).
- Detached re-land after a rebase: `land --detach` the branch, move `main`, rebase, `greengate land --detach` (no flag) → Phase 3, not run.
- Up to date → exit 0, the remote branch is the pushed sha, `behind == 0`
  → `a_branch_that_is_up_to_date_lands_and_says_behind_zero` passed (observed 2026-12-19).
- Rebased re-land: land `feat`, move `main`, `git rebase origin/main`,
  `greengate land` (no flag) → exit 0, the remote is the new sha, `lease_reason ==
  "rebased"` → Phase 3, not run.
- Foreign tip: push another commit to `origin/feat` from a second clone,
  then `greengate land` → exit 1 before the gates, the remote is unchanged,
  `next[0] == "git fetch origin feat"` → Phase 3, not run.
- Detached: the conflicting state with `greengate land --detach --json` →
  exit 1 at launch, no worker started → in the conflicting test: exit 1, `next` keeps `--detach`, no receipt (observed 2026-12-19).
- Unreachable base fetch: the fetch URL points to a missing path, the
  `pushurl` still works → the skip line, and the land goes on →
  `a_fetch_that_fails_skips_the_check_and_the_land_goes_on` passed (observed 2026-12-19).
- Pipe: `greengate land --json | head -c1` in the refused state exits without a SIGPIPE panic or an `EPIPE` message, stdout stays one JSON document, and all diagnostics stay on stderr → `a_refusal_read_through_a_closed_pipe_is_quiet`: read end closed before the write, no panic or EPIPE text, SIGPIPE or exit 1; open pipe gives one JSON line (observed 2026-12-19).
- Carry timeout: a stubbed git that sleeps past 10 s → `carry == "unknown"`, and the refusal still exits 1 → `a_carry_that_outlasts_its_timeout_reads_unknown_and_still_refuses` passed (observed 2026-12-19).
- Unit: `base_verdict` over hand-written git answers (ancestor yes or no;
  merge-tree exit 0, 1 or 129; a path with a space; patch-ids equal or not; rule paths moved or not; the reflog missing (exit 128, read as foreign) or empty; the PUSH_AGAIN retry keeps the lease) gives each verdict and `carry` value → `land_base::tests` (ancestor, merge-tree 0/1/129, a space, patch-ids, rule paths) passed, 50 land unit tests in all (observed 2026-12-19); the reflog and lease cases are Phase 3, not run.
- Pre-push advisory (Phase 4): a branch on `upstream`, pushed, with `upstream/main` one commit ahead → the hook passes and prints `git rebase upstream/main` then `greengate land --force` on consecutive lines, and no `git merge` → `the_advisory_uses_the_branch_s_own_remote` passed (observed 2026-12-20).

## Measure after release

- Baseline: 3 rebase cycles on 3 branches in one week (relais f133, relais t08, greenrack f421). Target: at most 1 cycle per behind branch, read from the journal lines.
- `carry` agreement with the hook verdict, from the journal. Hide `carry` if agreement is below 90% over 20 refusals.
- Roll back if any `behind-base` refusal fires on a branch that `merge-when-green` step 1d would have merged.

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

## Implementation review

- implementation-review: approve-with-changes, Delta approve-with-changes, confirming Delta approve; flag args, output param, banner, `let _` reasons, pipe and `--force` tests fixed; plan rows recorded here (114k+56k+39k, 100+52+41 s).
- backend: approve-with-changes, Delta approve; pipe test, journal failure line fixed; deliberate: no fetch-timeout flow test, two bounded 10 s windows (62k+28k, 68+13 s).
- lang:rust: approve-with-changes, Delta approve-with-changes, confirming Delta approve; `reason` Option, flag enums, journal inside the refusal; deliberate until Phase 3: typed fetch error, `BaseCheck` enum (46k+28k, 32+10 s).
- unix, tui, architect: approve-with-changes, Delta approve / approve-with-changes / approve; cycle removed, Phase 3 comment on `--force`; deliberate: the plan's wording (until f428, line widths), git-runner split filed as a follow-up (47k+39k+50k, ~25 s each).
- Phase 4 (2026-12-20): implementation-review, backend, lang:rust, unix, tui and architect approve-with-changes, then all six Delta approve. Fixed: `holds-until` marker on the `--force`, the ref shell-quoted through land's `shell_word`, one command per line, an ordered whole-line test, the Behaviour line and a Verification row. Deliberate: `--force` kept (the advisory only runs for a pushed branch; it matches land's `next`), the diverged-branch advice untouched, no shared command builder for a wording phase (57k+27k, 39k+17k each profile).

## Decision log

- 2026-12-18 — Written as a plan only. Per the brief, no `/plan-review` was
  run when this was written; the panel has since been seated (plan-id and machine comment present). `greenbelay plan-panel --code-review` needs that comment, so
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
- 2026-12-19 — Phase 2 built in a new module, `crates/greengate-runtime/src/land_base.rs` (the pure `base_verdict` and the bounded git answers), with the refusal text and the journal in `land.rs` and the JSON fields on `Report` there, not in `land_outcomes.rs`: the architect review removed a `land` ⇄ `land_base` import cycle. `--quiet` was added to `land` because the fetch rule names it. The changes fragment rides Phase 2 since the change is user-visible. The relais run ran out of wall time behind the host-slot queue; its candidate was applied by hand and tested through `greengate slot run`.

## Full reviews (reference)

- Round 1: backend, lang:rust, tui, unix all approve-with-changes (21–32k tokens, 20–55 s). Backend#1 (blocking, `adds=contract`) applied; backend#6 (merge Phase 4 into Phase 2) rejected: it keeps the advisory wording reviewable on its own.
- Round 2 after `adds=contract`: architect and po round 1, backend, lang:rust, tui, unix deltas, all approve-with-changes. Person decisions: `carry` advisory until f428; Phase 3 its own release.
- Final backend deltas: two high findings (advisory label, `--force` in `next` until Phase 3) applied.
- Codex (high effort): approve-with-changes; blocking (a refused dry run lets an unjudged land push) split into greenbelay's plan on the person's choice; two high (2 s dry-run deadline, Git's reflog window) applied.
- Split delta: backend and architect, approve-with-changes, the refusal contract (`pushed`, `dst`) and the released-and-installed ordering applied.
- Carried into implementation: verification rows for the Phase 2 `--force` form, a stray comma in Phase 1, unix's non-TTY row, rust's tip-race row, tui's 80-column carry line, the shared-fixture carry comparison.

<!-- panel: repos=greengate adds=contract reviewers=backend,lang:rust,tui,unix,architect,po,codex body-sha=5b00e5e413b3 -->

