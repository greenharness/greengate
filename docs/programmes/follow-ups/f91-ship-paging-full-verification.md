+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Verify f85's status paging with the full test suite and a real head of more than 50 contexts

## Question

f85 (greengate#822) changed `ship` to read every page of a Forgejo head's statuses. Its session ran `cargo test -p greengate --test it ship` and the `greengate-runtime` forge tests, and the earlier all-package `ship` run passed before the review fixes. It did not run the plan's full `cargo test -p greengate-runtime -p greengate`, and it did not run `ship` against a real Forgejo head with more than 50 contexts; only a fake `curl` has exercised the paging. Do the full test packages pass on the merged tree, and does `ship` page through a real head with more than 50 contexts?

## Look at

- f85's Resolution: the verification it ran and the gap it names.
- The plan's Verification item for the full packages.
- A Forgejo head with more than 50 statuses on the homelab Forgejo (the homelab PR 2402 head had 46; look for a head that exceeds 50, or record that none exists).

## Answer looks like

The full `cargo test -p greengate-runtime -p greengate` output on origin/main, with its pass or failure counts. For the real head: the `ship` run's page requests and its judgment, or a note that no head above 50 contexts exists and so the real-head check cannot run.

## Done when

The full package run's result is recorded with its counts, and the real-head check is either passed with its page evidence or recorded as not possible, with the reason.

## Handoff

held: the Forgejo client certificate `~/.config/mtls/daddyshome-client.crt` expired on 2026-12-22 16:22:40 GMT, so `ship` stops at `certificate expired` before it reads a status page; renewing it needs the person's Authelia login.

2026-12-23: the commands are in homelab follow-ups t182-renew-daddyshome-client-certificate (`hitl`), and doing it lifts this hold. The full-package half is done: on origin/main 211076035, 2309 passed, 3 failed and 10 ignored. All 34 `ship::` tests passed. The 3 `slot_run::` failures come from the `--detach` launcher's `GREENGATE_SLOT_DETACHED` (f95). The counts, the choice of a head above 50 contexts and the next steps are on the branch `prog/follow-ups/f91-ship-paging-full-verification` (`33d8289ce`). To continue, from the greengate checkout: `relais programme relaunch follow-ups f91-ship-paging-full-verification`.
