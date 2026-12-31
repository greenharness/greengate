---
status: done
branch: prog/follow-ups/f481-part2-evidence-message-cleanups
repos: [greengate]
adrs: [ADR-0041, ADR-0087]
ticket: decisions:follow-ups/f481-greengate-js-evidence-uses-shared-blocks
---
# Evidence and sign message cleanups

## Goal

Part two of the merged ticket (f482's list, from greengate#788): small message and test cleanups in the `main note` and `sign evidence` blocks and their tests.

## Decisions (decided-by: agent, ADR-0080)

Done: wait printed in minutes; the refusal says "a note exists but names no <gate>" and lists the gates it does name; the `sign` `::error::` goes to stderr; the waiting line prints at most every 5 minutes; the large test is split into four; the `main-note.txt` header is rewrapped.

Already gone: the `starts_with("900")` check in `longest_wait` left with the JS status wait (part one).

Done: the language-neutral snippet names are one constant in the tests (`LANGUAGE_NEUTRAL`, six names).

## Verification

`cargo test -p greengate --test it ci_` passes on this tree (107 tests): a 10 minute wait with a 30 s poll prints two waiting lines, at 0/10 and 5/10 min; a note naming `ci-main-js ci-main-rust2` refuses with `It names: ci-main-js ci-main-rust2` and the same why/next lines as no note; the sign refusal is on stderr, stdout empty.
