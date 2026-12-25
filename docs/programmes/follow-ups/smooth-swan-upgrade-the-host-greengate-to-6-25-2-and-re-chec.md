+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Re-check ship on Forgejo with greengate 6.25.2

## Question

From homelab's agents-many-nodes fold of an-t227 (PR 2484, 2026-12-24).
`greengate ship` and `ci wait` failed on Forgejo with "response has no usable
`statuses`" when a head's status page past the last one answers
`"statuses": null`. The fix is on greengate main (47212d8ff, "fix(ship): read
null Forgejo status page"), released in v6.25.2. The host's greengate was
6.25.1 when filed and is 6.25.2 since 2026-12-25. What is left is the live
check: does greengate 6.25.2 read a null status page on a homelab PR? This is
also the homelab check onyx-ferry's answer asks for, so closing this ticket
closes that part of onyx-ferry.

## Look at

- greengate `crates/greengate-runtime/src/forge.rs` and `crates/greengate/tests/it/ship.rs` at 47212d8ff.
- `greengate --version` on the host (6.25.2 on 2026-12-25).
- onyx-ferry-greengate-ship-and-ci-wait-read-no-statuses-on-f.md, the
  diagnosis this fix answers.

## Answer looks like

`greengate ci wait --pr <N>` (it only reads) on a homelab PR with a null
status page reads its checks without the "no usable `statuses`" error. To
prove `ship` itself, run it only on a green homelab PR that is meant to merge.
