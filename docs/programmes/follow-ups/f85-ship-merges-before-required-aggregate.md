+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `ship` asks Forgejo to merge before a required aggregate check posts

## Question

Filed 2026-12-22 from homelab's agents-many-nodes drained Handoff (homelab PR 2402, head 2d46e68). `greengate ship 2402 --wait 540` judged "30 checks: 28 pass, 2 pending, 0 red", then went on to merge, and Forgejo refused: "not allowed to merge [reason: Not all required status checks successful]" (exit 12). A second run did the same at 29 pass, 1 pending. The required context `PR Validation / CI green (pull_request)` was still `pending` on the commit's combined status (46 contexts there, against the 30 `ship` counted). Once it read `success`, a third `ship` merged. Why does `ship` merge while a check is pending, and why does it count 30 checks when the combined status holds 46, the branch protection's required contexts among them?

## Look at

- How `ship` lists a Forgejo head's checks (which API, which page size; Forgejo ignores `limit` without `page`, homelab memory `forgejo15_fork_pr_ci_quirks`) and how it decides "all judged" with some still pending.
- Branch protection `status_check_contexts` on `main` (`/repos/{owner}/{repo}/branch_protections`): a required context that has not posted yet, or posts last, as an aggregate does.

## Answer looks like

A test with a fake `curl` whose combined status has more contexts than one page and a required aggregate still `pending`: `ship` waits rather than merging. Then the fix.

## Done when

`ship` does not request a merge while any required context, or any context it can read, is pending, and exits 12 only on a real refusal.

## Resolution

gist: `ship` read only the first page of Forgejo's combined status (default 30), so a required aggregate posted on a later page was never seen; it now reads every page.

Cause: `commits/{sha}/status` pages, and `ship` asked for it with no `page`. It counted 30 of 46 contexts, and the pending `CI green` aggregate sat past page 1. Fix: `forgejo_status_argv` asks `?page=N&limit=50`; `CliGateway::forgejo_checks` reads pages until one adds nothing new (cap 40 pages, and one call deadline shared by the whole read, so the verb's 600 s budget holds). A pending status on any page now makes `ship` wait (exit 75). Tests: a fake `curl` with a pending aggregate on page 2 (no merge call, exit 75, context named) and one whose pages never end (exit 1, no merge). A required context that has not posted at all (absent from every page) stays invisible to `ship`; Forgejo then refuses and `ship` exits 12.
