---
status: active
branch: prog/follow-ups/f90-ship-reads-branch-protection-contexts
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f90-ship-reads-branch-protection-contexts
plan-id: p-01MAF3VP9YM5Q10EJMKGB9PTG2
---
# ship waits for required contexts

## Review panel

👉 **Decide:** none — approve if waiting on never-posted required contexts beats Forgejo's refusal.
📍 greengate · 2 phases · next: Phase 1. Panel: backend, rust, unix, tui (sonnet-5-5), codex.
**Changed by review:** shared deadline and budget; entries added after dedupe; notes name them.
**Verdicts:** 1 approve, 7 approve-with-changes; 8 carried; words 489 → 727 (×1.49), blocking and correctness fixes.

## Picture

```
opening view (base.ref) -> branches/{base} -> required patterns
commits/{sha}/status (all pages) -------> reports
    a required pattern no report matches -> "pending" entry
    -> decide() = Pending -> wait; at the cap exit 75, named; no merge
```

The required list from the base branch is compared with what was posted.

## Goal

`greengate ship` on Forgejo does not request a merge while a context the base
branch's protection requires is absent or pending. Today an absent one is
invisible: `ship` asks, Forgejo refuses, `ship` exits 12.

## Non-goals

- GitHub: unchanged.
- `ci wait`: unchanged; it judges what was posted for a commit.
- Re-reading the protection during one wait, or after a retarget: Forgejo still
  refuses such a merge (exit 12), as today.

## Code review

- greengate: backend, lang:rust, unix (tui left out: no new output shape, one more name in an existing line)

## Behaviour

Reading the protection:

- `{base}` is the `base.ref` of the opening `pulls/N` read, carried in `PrView`
  (no second call; a Forgejo answer without it is unreadable), percent-encoded
  except `/`.
- The required contexts come from `GET /repos/{o}/{r}/branches/{base}`
  (`enable_status_check`, `status_check_contexts`). Not `branch_protections`:
  this endpoint resolves which rule covers the base, and needs only read access.
  An unprotected base or a disabled status check requires nothing.
- `Gateway::checks(head, base)` returns the posted reports and, apart, the
  result of the protection read. `CliGateway` reads the status pages, then the
  protection with what is left of the same call deadline, until it has succeeded
  once per flow. `ci wait` passes no base and reads no protection.

A failed protection read:

- No merge is asked without it. A round resets the five-try budget and counts
  as read only when both reads succeeded, so a protection that never reads ends
  exit 1 (11 after an earlier good round). Its note and `why:` say
  `branch protection`, not `checks`.
- A posted check that is red or unreadable still ends the flow (10 or 11).

Judging:

- A required entry is a glob, as in Forgejo's
  `MergeRequiredContextsCommitStatus`: `*` matches any run (`/` included), `?`
  one character.
- An entry no posted report matches is added after `ship::dedupe` as a pending
  check under its own text. The posted reports stay as read, so a conflicting
  pull request with no status still exits 12.
- An entry using `[`, `{` or `\` is not waited for, with no guess at its
  meaning: a wrong "absent" would hold a mergeable pull request forever. Forgejo
  still judges it.

What a person reads (progress lines only count, so):

- One stderr note, once: `required by <base>, not reported yet: <entries>`.
- One stderr note, once: `required entry not waited for, unsupported pattern:
  <entry>`.
- At the deadline `why:` lists them as `required but never posted`, apart from
  posted checks still pending, and a `next:` line says to check that the
  workflow runs for this pull request and that the protection entry is current.

## Phases

- [ ] Phase 1 — red test, then fix: `crates/greengate-runtime/src/ship.rs`
  (pure matching), `crates/greengate-runtime/src/forge.rs` (argv, parsing),
  `crates/greengate-runtime/src/ship_run.rs` (`Gateway::checks` takes the base and
  returns both reads; the loop), `crates/greengate/tests/it/ship.rs`
  (fake `curl` answers `pulls/N` with `base.ref` and `branches/{base}`)
- [ ] Phase 2 — release note `changes/ship-waits-for-required-contexts.md` and the
  ticket's Resolution in
  `docs/programmes/follow-ups/f90-ship-reads-branch-protection-contexts.md`

## Decision log

- 2026-12-22 — read `branches/{base}`, not `branch_protections`, for the reason
  in Behaviour; decided-by: agent (ADR-0080).

## Verification

- Phase 1, red before the fix: a required context on no status page,
  `ship --wait 5` → exit 75, the note and `why:` name it, no merge call.
- Phase 1: every required entry posted success (one through `*`) → one merge,
  one `branches/` call.
- Phase 1: protection always fails, checks green → exit 1 after five tries, no
  merge call; fails once then answers → one merge; fails with a red check → 10.
- Phase 1: conflicting pull request, a required context, no status → exit 12.
- Phase 1: unprotected base, and a disabled status check → one merge; base
  `release/a#b` is asked as `release/a%23b`.
- Phase 1: pure tests for `?`, `*` across `/` and unsupported patterns.
- Phase 1: the real `branches/main` answer of a protected Forgejo repository
  parses, and each entry matches a status of a merged head (read-only).
- Phase 1: `cargo test -p greengate-runtime -p greengate`.

## Implementation review

- Held handoff (no code): implementation-review, lang:rust, unix approve; backend approve-with-changes.
- deliberate: wording; the Resolution also names the Non-goals exit 12 (protection changed or retargeted mid-wait).
- deliberate: wording; disk is enough when the Phase 1 `cargo test` run completes.

## Full reviews (reference)

Round 1: backend, lang:rust, unix, tui: approve-with-changes (47k, 50k, 57k, 35k
tokens). Round 2: backend, lang:rust, tui approve-with-changes, unix approve.
codex: approve-with-changes.

Carried into implementation:

1. Phase 1 also touches `crates/greengate-runtime/src/ci_wait.rs` (no base).
2. Only `ship` on Forgejo treats a missing `base.ref` as unreadable.
3. A protection failure after a good round cannot happen through `CliGateway`.
4. The opening line counts `posted checks`; test the `next:` line and the
   `branch protection` wording, the unsupported-entry note, `ci wait` making no
   `branches/` call.
5. (codex) Parse strictly: a missing or wrongly typed `enable_status_check` or
   `status_check_contexts` is a failed read; null contexts is an empty list.
6. (codex) Recompute absent entries every round; test absent → pending → success.

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=9c80ea50ecc4 -->
