---
status: done
branch: prog/follow-ups/f189-greengate-branch-audit-judges-shipped-ids
repos: [amont]
adrs: [ADR-0055]
plan-id: p-01M8KPR7B9Q16DDN11P87EMM2Y
---
# audit-js branch run judges shipped ids

## Review panel

👉 **Decide:** none — approve if a branch audit-js run re-audits findings with `--prod` and judges only shipped ids.
📍 amont · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** `package.json` joins the js branch key (retires old records); an unanswered re-audit is incomplete and says so; rust/python get a second line.
**Verdicts:** round 1 4 approve-with-changes; round 2 2 approve, 2 approve-with-changes; 4 carried; words 595 → 824 (×1.38, high fixes); remove 0, merge 0.
📄 Full reviews: [2026-11-29-audit-js-branch-judges-shipped.reviews.md](2026-11-29-audit-js-branch-judges-shipped.reviews.md)

## Picture

```
            whole tree   --prod      judged on
 branch now   yes        never       every id
 branch new   yes        on findings shipped ids
 v* tag       yes        on findings shipped ids
```

A branch run now re-audits findings with the production flag, as a tag does.

## Goal

Ticket f189 (follow-ups programme). On a branch, `greengate run audit-js`
and the push gate audit the whole JS tree, dev dependencies included, and
match waivers against every id. website-builder after f180: 8 ids on the
branch, 6 in the production tree, all 6 waived; the branch run printed
"this will BLOCK a v* tag push" while the tag would have passed. An agent
cannot check a waiver file with a branch run.

After this plan a branch run of audit-js judges the same split a tag does:
the whole-tree findings are re-audited with `--prod` / `--omit=dev`, and the
verdict is about the shipped ids. All shipped ids waived prints "a v* tag
push will pass while it holds"; dev-only ids print the existing "dev-only …
not blocking" line; a shipped id not waived still prints "will BLOCK".

## Non-goals

- audit-rust and audit-python branch runs keep judging the whole tree (their
  split needs `cargo tree` per crate and a uv resolve, and their branch
  records are keyed by lockfiles alone). Their branch warning says so
  instead (below). A follow-up ticket may give them the split.
- The release verdict, waiver parsing and the record format: untouched. A tag
  does change in three places (Behaviour): an unanswered re-audit is not
  recorded, the audit-js key gains a `split` line, and a mixed project names
  its dev-only ids.
- A release: owed separately.

## Code review

- amont: backend, lang:rust, unix

## Behaviour

- `js_run`: for every project with findings, the production re-audit
  (`--prod` / `--omit=dev`) runs on a branch push as it already does on a
  tag; the `release` binding in `js_run` goes.
- The audit-js branch record key gains every tracked `package.json`
  (`inputs_of`): npm's `--omit=dev` reads the manifest as well as the
  lockfile, so a dependency moved between dev and prod re-audits. The
  audit-js key material, branch and release, also gains a `split` line, so
  every audit-js record written before (a tree without `package.json`, or a
  release that recorded an unanswered split) misses. `AUDIT_FORMAT` stays:
  the rust, go and python records are unchanged.
- A production re-audit that cannot answer keeps the whole-tree finding, on
  a branch as on a tag (an unknown is not a pass), prints first
  `audit-js: could not audit production dependencies in <dir>; judged the
  whole tree`, and makes the result incomplete, so it is never recorded
  and the next push audits again (today `js_run` hard-codes `complete:
  true`).
- Mixed result: the dev-only line prints first, the verdict line last.
- Cost: one more `npm|pnpm audit` per project with findings (1 for
  website-builder), none for a clean project. `greengate.timeout` bounds
  each call, so the worst case is twice the limit per project with findings.
- A replayed record stores the shipped report only, so a replay prints no
  dev-only line (as on a tag today): accepted, recorded in the Decision log.
- `conclude_waivable`'s branch "will BLOCK" line stays as it is; for
  `audit-rust` and `audit-python` a second warn line follows:
  `<tool>: this list is the whole tree; a tag judges only what ships`.

## Phases

- [x] Phase 1 — split on a branch, key on the manifests, incomplete on an
  unanswered re-audit, rust/python note:
  `crates/greengate-runtime/src/hooks/audit.rs`,
  `crates/greengate/tests/it/audit.rs`,
  `crates/greengate/tests/it/push_gates.rs`, `CHANGELOG.md`

## Decision log

- 2026-11-29 — the branch run does the split itself rather than printing a
  caveat, because the caveat would still leave an agent unable to check a
  waiver file with a branch run.
- 2026-11-29 — rust and python get wording only: their split costs a tree or
  a resolve per finding and their branch records would need the manifests as
  inputs.
- 2026-11-29 — old records retired by the key change, not an `AUDIT_FORMAT`
  bump, so rust, go and python records keep replaying (plan panel).
- 2026-11-29 — a mixed project now names its dev-only ids on a `v*` tag too
  (one shared arm; the verdict and the waiver match are unchanged), and only
  when the production report names ids itself: npm's summary names none, so
  no whole-tree id is called dev-only on that evidence (implementation
  review).
- 2026-11-29 — a replay prints no dev-only line; storing it would change the
  record format for a line the fresh run already showed (plan panel).

## Verification

- Regression test: website-builder's shape on a pnpm workspace, whole tree
  2 ids, `--prod` 1 waived GHSA id; branch push → exit 0, the dev-only line,
  then "a v* tag push will pass while it holds", no "will BLOCK"; red on main.
  Observed: `audit::a_branch_push_judges_the_ids_a_release_ships` passes on
  077000e2 and fails on origin/main (asserts at audit.rs:1270).
- Regression test: whole-tree ids, `--prod` clean, branch push → "only in
  development dependencies", no "will BLOCK".
- Regression test: a shipped, unwaived id on a branch → "will BLOCK", exit 0.
- Regression test: `--prod` fails on a branch → "could not audit production
  dependencies", "will BLOCK", exit 0, and a second push runs the audit
  again (the shim counts calls).
- Regression test (real commits through the pre-push hook, records in
  git notes): a complete branch audit is recorded and replays with no
  auditor call; a `package.json`-only commit re-audits; an unanswered
  `--prod` leaves no record, on a branch and on a `v*` tag.
- Existing `an_npm_release_audits_what_it_ships` branch half updated to the
  dev-only line; the rust branch test asserts the whole-tree note.
- Piloted run: the branch binary on website-builder's tree (origin/main
  46b9d24, detached worktree, since removed), branch push and `v*` tag line.
  Observed: branch exit 0, `audit-js: dev-only … .: GHSA-qxg6-89mg-rqv8,
  GHSA-xp26-3454-mjgp; spikes/S2: 1 vulnerabilities found (1 low)`, then
  `covered by a reviewed waiver (.greengate-audit-waivers), so a v* tag push
  will pass while it holds: GHSA-3g3m-2fjr-6pw4 until 2026-12-19 …`. Tag
  exit 0, the same dev-only line, `shipped under a reviewed waiver … not
  blocking this release`. Before the fix, the installed 6.1.2 binary on the same
  tree printed `this will BLOCK a v* tag push` for the branch run.
- Test run: `audit::` and `push_gates::` 80 + 30 unit tests pass on
  077000e2; `cargo fmt --check` clean.

## Implementation review

- implementation-review: round 1 approve-with-changes (60k, 136 s): plan record (tick, file list, observed results) fixed; npm-summary hand-check led to a guard plus test (44f1d9d6).
- implementation-review: delta approve (28k, 31 s); deliberate: no tag-ref variant of the npm-summary test, both refs reach the one arm and a test edit would unbind the review.
- backend: approve (44k, 20 s); deliberate: the second-call cost is the plan's stated 2x `greengate.timeout` worst case, and the npm no-ids case over-blocks on purpose (tested).
- lang:rust: approve-with-changes (47k, 16 s), 4 low; deliberate: `matches!` on two tool names, local `unsplit` flag, and the `split\n` literal stay as written (one match site, one key site; a const or enum would touch every auditor for no behaviour change); a follow-up may type the scope.
- unix: approve (47k, 14 s); deliberate: no CHANGELOG sentence on the offline worst case (the plan states it); replay prints no dev-only line, as on a tag.
- An earlier round 1 on a pre-rename tree (names.reveal-intent candidates on `(code, o, e)` and `r`) did not count; the names were fixed in 077000e2 and the candidate block is now empty.

## Outcome

A branch push of `pre-push-audit-js` judges what a `v*` tag would: findings
are re-audited with `--prod` / `--omit=dev`, so a branch run can check a
waiver file. On website-builder's tree it now reports the 2 dev-only ids and
that the 6 shipped ones are waived, as the tag does. An unanswered re-audit is
named and never recorded; the audit-js record keys gain `package.json` and a
`split` line (one extra audit after the upgrade). audit-rust and audit-python
still judge the whole tree on a branch and say so. Not done: giving those two
the split (a follow-up). A greengate release is owed for it to reach the Mac.
Surprise: the unanswered-split gap was recorded as complete on tags too, so
a network blip could replay for a day.

<!-- panel: repos=amont reviewers=backend,lang:rust,tui,unix body-sha=84b18b9cf20a -->
