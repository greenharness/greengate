+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# greengate ship and ci wait read no statuses on Forgejo 6.25.1

## Question

`greengate ship` and `greengate ci wait` (greengate 6.25.1) fail on a
Forgejo PR with "forgejo commit status: response has no usable `statuses`"
(homelab PR 2483, 2026-12-24). The same `/commits/<sha>/status` endpoint
returns 30 to 47 statuses with curl. Find why the status reader sees no
usable `statuses` and make it read every page, as the Forgejo recipe does.

## Look at

- The status reader behind the "forgejo commit status" error in greengate
  (`forgejo_status_argv` and `CliGateway::forgejo_checks`, see
  f85-ship-merges-before-required-aggregate.md, which made it page).
- The recipe in `forgejo-recipes` ("Poll the checks"): `?page=N&limit=50`,
  one row per context, the value in `status`, never `/statuses` (plural).
- Reproduce against homelab PR 2483's head sha with curl, then with
  `greengate ci wait`, and compare the two.

## Answer looks like

A fix merged in greengate, with a test that a Forgejo response of several
pages (the status rows in `statuses`) is read to its end, and
`greengate ship` on a green homelab PR gets past the status read. Or a
written cause with the reproduction, if the fix is not small.
