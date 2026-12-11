---
status: done
plan-id: p-01M9J7AJEZE8N0DZ3EWYYZS4P7
branch: fix/land-publishes-cluster-block
repos: [greengate]
adrs: [ADR-0015, ADR-0104]
ticket: relais:homelab-offload/t39-land-publishes-cluster-block
---
# Land publishes the cluster block

## Review panel

📄 Full reviews: [`2026-12-11-land-publishes-cluster-block.reviews.md`](2026-12-11-land-publishes-cluster-block.reviews.md)

👉 **Decide:** none — approve if the bet is that publishing every verified filed block on `in-cluster` machines is safe without a dispatch-level test.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, rust, tui, unix (all sonnet).
**Changed by review:** Verification section, publish-loop failure and idempotency wording, ADRs listed.
**Verdicts:** 4 approve (round 2); 0 carried; words 311 → 560; remove 0, merge 0.

## Picture

```
collect (pod signed)          land -> pre-push hook
  |                              |
  v                              v
refs/notes/greensummit-local   attest_push_per_tip
  (x86_64-linux block)  ---->   publish filed blocks of the tip's tree
                                 |  (new: also when no gate passed here)
                                 v
                          origin refs/notes/greensummit
                                 |
                                 v
                          CI Linux leg skips the suite
```

The picture shows a filed cluster block travelling from the local-only notes to origin at land.

## Goal

After `greengate land`, `refs/notes/greensummit` on origin carries the
`cluster-signer@x86_64-linux` block a collect filed for the landed tree, also
when the laptop skipped every gate (a `platform=x86_64-linux` gate such as
relais's `cargo-test-linux`), so CI's Linux leg skips on it.

## Non-goals

- No hand push of a note; the push hook still refuses one.
- No wait for a collect still running: the push publishes what `collect_if_declared` filed at its start; CI runs the suite for a tree with no block yet.
- A block never satisfies the laptop's own gate (ADR-0015, ADR-0104): it says `platform x86_64-linux`.

## Code review

- greengate: backend, lang:rust, unix, tui

## Behaviour

`attest_push_per_tip` published a filed signer block only for a gate the
cluster proved in the same process, and `pre_push` called it only when a gate
passed there. A skipped linux gate left both empty, so the block stayed in
`refs/notes/greensummit-local/greensummit`. Now, when `greengate.cluster.signer`
is `in-cluster`, every pushed tip publishes each block filed on its tree that
still verifies (signer principal bound to `x86_64-linux`, tree matching), under
the tree and the commit, and the summary names the gates it covers. Without
`in-cluster` nothing changes. The publish goes through the existing `publish`
loop (fetch, append the blocks not already there, push, retry on a lost race):
a repeat is idempotent, and a failed note push leaves the land and the hook's
exit untouched, since CI then runs the suite. The summary stays the existing
`attested … on x86_64-linux` line.

## Verification

- Filed signer block, `in-cluster`, no local gate passed -> the push publishes it byte for byte under the tree and the commit (unit test `a_push_with_no_local_gate_publishes_the_filed_signer_block`).
- `in-cluster` unset, same filed block -> nothing published (unit test `a_filed_signer_block_is_not_published_without_in_cluster`).
- A block with a principal not bound to `x86_64-linux` or another tree is dropped by `filed_signer_blocks` before this point (existing tests `a_signer_block_is_read_only_under_greensummit_names` and `a_signer_block_for_another_tree_is_refused`; both passed).
- A push that attests nothing (no gate, no `in-cluster`) returns before the key check, so a missing key says nothing new; observed by reading the early return, no output assertion.
- A failed publish leaves the hook's exit untouched: `attest_push_per_tip` returns `()` and the `publish` loop is unchanged; unverified by a new test.
- After release (the only coverage of the `dispatch.rs` call site): a real `greengate land` of relais#841's tree, then `git notes --ref greensummit show <tree>` on origin lists `cluster-signer@x86_64-linux`; the captured push output (`NO_COLOR=1`, piped) carries the `attested … on x86_64-linux for CI (…)` line, with no colour codes.

## Phases

- [x] Phase 1 — publish filed blocks regardless of local passes: `crates/greengate-runtime/src/attest.rs`, `crates/greengate-runtime/src/dispatch.rs`, `changes/fix-land-publishes-cluster-block.md`

## Implementation review

- implementation-review: round 1 approve-with-changes (stale comment, key warning on no-gate pushes, plan ticks) fixed; delta approve. Kept: deletion-only push on an in-cluster machine can still warn (`deliberate: pre-existing path`).
- backend, lang:rust, unix, tui: round 1 approve or approve-with-changes (key warning, redundant chain, holds-until wording) fixed; delta approve. Negative test strengthening `deliberate: the early return carries it`.

## Decision log

- 2026-12-11 — review: the dispatch-level test is not written, as no fixture makes a linux-bound gate pass nothing in the hook (a first attempt was refused at push, a scoped-out gate is not submitted); recorded as a `holds-until` note in `dispatch.rs`. Rejected: a "no filed block" line (noise on every push), SIGINT atomicity (`publish` is the existing loop).
- 2026-12-11 — both gate ids (`pre-push-cargo-test`, `pre-push-cargo-test-linux`) stay accepted by relais's CI skip; the `-linux` name keeps pre-commit's `cargo-test` distinct. A rename is a relais decision, not this change's.
<!-- panel: repos=greengate reviewers=backend,language,tui,unix body-sha=d1cae3f5ba38 -->
