---
status: active
branch: prog/follow-ups/f85-ship-merges-before-required-aggregate
repos: [greengate]
ticket: greengate:follow-ups/f85-ship-merges-before-required-aggregate
---
# ship reads every page of a Forgejo head's statuses

## Goal

`greengate ship` merged while a required aggregate was still pending: it read
only the first page (30) of Forgejo's combined status, so a pending context on a
later page was never seen. Done when `ship` does not request a merge while any
status it can read, on any page, is pending.

## Phase 1

- `forge::forgejo_status_argv` takes a page and asks `?page=N&limit=50`.
- `CliGateway::forgejo_checks` reads pages until one adds nothing new (or 40
  pages, or one call deadline for the whole read, then an error), and judges the union.
- Test: a fake `curl` whose page 2 holds a pending aggregate; `ship` makes no
  merge call.
- Verify: `cargo test -p greengate-runtime -p greengate`.
