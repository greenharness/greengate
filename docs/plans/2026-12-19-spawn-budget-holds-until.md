---
status: approved
branch: prog/follow-ups/f72-spawn-budget-holds-until
repos: [greengate]
ticket: greengate:follow-ups/f72-spawn-budget-holds-until
---
# The spawn budget's 27 -> 29 comment names its holds-until

## Goal

ADR-0020 (`change.deferral-record`): a deferral in code carries a
`holds-until:` comment naming the condition that ends it. The 27 -> 29 comment
in `spawn_budget.rs` defers a shared prefilter ("a later change") without one.

## Steps

1. `crates/greengate/tests/it/spawn_budget.rs`: replace "that is a later
   change" with a `holds-until:` clause: the budget holds until `ban_terms`
   runs one `git diff -G` prefilter per language, not per term; the budget
   then returns to 27. The value 29 does not change.

## Verification

`cargo test -p greengate --test it spawn_budget` passes; comment only.
