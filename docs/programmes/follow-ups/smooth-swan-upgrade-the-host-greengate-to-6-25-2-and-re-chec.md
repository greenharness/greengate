+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Upgrade the host greengate to 6.25.2 and re-check ship on Forgejo

## Question

From homelab's agents-many-nodes fold of an-t227 (PR 2484, 2026-12-24).
`greengate ship` and `ci wait` failed on Forgejo with "response has no usable
`statuses`" when a head's status page past the last one answers
`"statuses": null`. The fix is on greengate main (47212d8ff, "fix(ship): read
null Forgejo status page"), released as v6.25.2. The host's greengate was
6.25.1, so `ship` cannot merge homelab PRs until it is upgraded. Upgrade the
host binary to 6.25.2, then check that `ship` reads a null status page on a
homelab PR.

## Look at

- greengate `crates/greengate-runtime/src/forge.rs` and `crates/greengate/tests/it/ship.rs` at 47212d8ff.
- `greengate --version` on the host (6.25.1 when filed; 6.25.2 on
  2026-12-25, so only the re-check on a homelab PR is left).
- onyx-ferry-greengate-ship-and-ci-wait-read-no-statuses-on-f.md, the
  diagnosis this upgrade carries to the host.

## Answer looks like

`greengate --version` prints 6.25.2 or later on the host, and `greengate ci
wait` (or `ship --dry-run`) on a homelab PR with a null status page reads its
checks without the "no usable `statuses`" error.
