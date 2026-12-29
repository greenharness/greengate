---
status: done
branch: prog/follow-ups/f430-greengate-forgejo-pr-lookup-one-page
repos: [greengate]
ticket: decisions:follow-ups/f430-greengate-forgejo-pr-lookup-one-page
adrs: [decisions:ADR-0114]
plan-id: p-01MB1PEA47E8GPFT4GVD2P98Y0
---
# Forgejo PR lookup follows Link

## Review panel

👉 **Decide:** none — approve if asking `page=N` while `Link` says there is more is enough.
**Changed by review:** proxy CONNECT block suppressed; each exit 1 names its page and cause; deadline and header-shape tests.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet-5-6); codex (high).
**Verdicts:** 4 approve-with-changes, then backend again; codex 2 carried; words 482 → 684 (×1.42).

## Picture

```
 resolve_pr (ship with no <pr>), Forgejo
   page = 1
   GET pulls?state=open&limit=100&page=N   (curl --include)
        |
        +-- branch on this page ------------> the PR number
        +-- else Link has rel="next" -------> page = N+1, ask again
        +-- else (list read in full) -------> exit 3, no pull request
   call fails / page unreadable / 40 pages / time spent --> exit 1
```

Ship pages the list until the branch is found, the list ends, or a read fails.

## Goal

`greengate ship` with no argument reads the whole Forgejo list of open pull
requests, not one page. Exit 3 (unknown target) then means the list was read
to its end.

Today one page is read: with 50 entries or more and no match, ship exits 1,
and a forge configured to cap a page under 50 would give a false exit 3.

## Non-goals

- GitHub (`gh pr view` already answers by branch).
- Matching a pull request from a fork by owner as well as by branch name.
- A release of greengate.
- A list that changes while it is paged: a pull request closing between two
  pages can shift another past the reader (exit 3). Running ship again reads it.

## Code review

- greengate: backend, lang:rust, unix (tui left out: no rendering change)

## Behaviour

- Pages are asked as `page=1`, `page=2`, … on greengate's own URL. The next
  page is asked only when the response's `Link` header names `rel="next"`.
  The URL inside the header is never requested: the netrc and the client
  certificate go only to the configured host.
- A match stops the paging.
- The call passes `--include --suppress-connect-headers`, so a proxy's CONNECT
  block is not read as the response. The `link` header name is matched in any
  case, and `rel="next"` is found among several relations.
- Each exit 1 message names the page and the cause (curl's stderr on one line,
  so the client certificate hint applies; the page cap; the deadline).
- A page with no `rel="next"` ends the list: no match is exit 3, "no open
  pull request found for branch <b>".
- Exit 1, never 3, when the list was not read in full: a failed call, a
  response with no header block or a body that is not a JSON array, more than
  40 pages, or the pages together outlasting one call's deadline.
- The 50-entry floor (`FORGEJO_PAGE_FLOOR`) is removed.

## Phases

- [x] Phase 1: the list argv and the split of a `curl --include` response in
  `crates/greengate-runtime/src/forge.rs`; the paging loop in
  `crates/greengate-runtime/src/ship_gateway.rs`; the fake curl and the tests
  in `crates/greengate/tests/it/ship.rs`; the note
  `changes/forgejo-pr-lookup-follows-link.md`.

## Decision log

- 2026-12-29: `--include` rather than `--write-out '%header{link}'`, which
  needs curl 7.83 and prints literally on older ones (Ubuntu 22.04 ships 7.81).
- 2026-12-29: the header only says whether to go on; greengate builds the URL.
- 2026-12-29: a signal during the read exits 130 or 143 (code review); it is
  asked before and after each page, since `curl` has its own process group.

## Verification

- Phase 1: `ship` against the fake curl, branch on page 2 of 2 → it merges
  that PR, two list calls.
- Phase 1: two pages, branch on neither → exit 3; a full page with no `Link`
  → exit 3; `rel="next"` with a failing second page → exit 1; endless
  `rel="next"` → exit 1 after 40 pages (the test raises
  `GREENGATE_SHIP_TIME_UNIT_MS` so the deadline cannot fire first, and asserts
  the cap message and 40 list calls).
- Phase 1: match on page 1 with `rel="next"` → one list call; a `Link` URL on
  another host → every call still names the configured host; slow pages past
  the deadline → exit 1 naming the time; a TLS failure → the certificate hint.
- Phase 1: the fake curl answers with a CRLF header block (`HTTP/2 200`,
  lowercase `link`), so the not-JSON case reaches the JSON check; a response
  with no header block → exit 1. Unit tests cover `Link` casing and several
  relations, on a fixture copied from the real response.
- Phase 1: one real `curl --include` of the list on git.daddyshome.fr with
  `limit=1` → a `link` header with `rel="next"` in the shape the parser reads.

Observed on 2026-12-29, final tree:

- `cargo test -p greengate --test it ship::` (fake curl: match on page 2 and on
  page 1, neither page, full page without `Link`, failing page 2, 40-page cap,
  other-host `Link` URL, slow pages, TLS hint, header shapes, unreadable
  entries, SIGTERM) → all passed. `cargo test -p greengate-runtime forge::` →
  passed. `cargo clippy --all-targets -D warnings` on both crates → clean.
- git.daddyshome.fr, `homelab` pulls, `limit=1&state=open`, `curl --include` →
  `HTTP/1.1 200 OK`, `link: <…page=2…>; rel="next",<…page=29…>; rel="last"`.
- Same list, `limit=100&state=all` (the forge caps a page at 50) →
  `rel="next"` present, `page=56`, `x-total-count: 2757`.
- Built binary, `ship --wait 0` on a branch with no pull request against
  `homelab` → "no open pull request found for branch …", exit 3, 1.7 s.

## Implementation review

- implementation-review: approve-with-changes twice; plan closed here, test assertion fixed (opus; 150k, 105 s).
- backend: approve-with-changes → approve; assertions and holds-until marker fixed (sonnet; 101k, 89 s).
- lang:rust: approve-with-changes → approve; borrowed `head_ref`, curl exit code fixed (sonnet; 76k, 35 s).
- unix: approve-with-changes twice; signal check fixed (sonnet; 98k, 62 s).
- unix delta low, deliberate: interrupt `next:` omits `--wait`, JSON `rerun` empty; a follow-up, not this ticket.

## Full reviews (reference)

- plan-review-backend (53k, 51 s; round 2 37k, 42 s): approve-with-changes twice. Proxy CONNECT block, offset paging limit, missing tests, live-check precondition (carried).
- plan-review-language rust (50k, 58 s): approve-with-changes. CONNECT block, untested claims, fake curl shape.
- plan-review-tui (27k, 31 s): approve-with-changes. Exit 1 messages (accepted); stderr progress line (rejected: same silence as today).
- plan-review-unix (37k, 66 s): approve-with-changes. CONNECT block, per-cause messages, header case, page-cap test, paging limit.
- codex (high): approve-with-changes, two medium, carried into implementation: skip 1xx blocks and require HTTP 200; an entry with no readable `head.ref` is exit 1, not absence.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=a3a4b80fc67e -->
