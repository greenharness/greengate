+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The spawn budget's 27 -> 29 comment has no holds-until clause

## Question

f69 raised the git-spawn budget in `crates/greengate/tests/it/spawn_budget.rs`
from 27 to 29, because the Go and Rust skip terms each add one `git diff -G`
prefilter. The comment says the shared prefilter is "a later change". The
implementation review suggested a `holds-until:` clause on that comment, naming
the condition under which the extra spawns can go. That was left out in f69.
Should the comment carry one, and what condition should it name?

## Look at

- `crates/greengate/tests/it/spawn_budget.rs`: the `27 -> 29 (ban-terms, f69)`
  comment and the `spawns <= 29` assert.
- Existing `holds-until:` clauses elsewhere in the repository, for the wording.

## Answer looks like

The comment carries a `holds-until:` clause naming a concrete condition (for
example, terms sharing a language share one prefilter), or the Resolution says
why the clause is not needed. The budget value does not change.

## Resolution

gist: the 27 -> 29 comment carries `holds-until: terms sharing a language share one git diff -G prefilter; the budget then returns to 27`; the value stays 29.

The wording follows ADR-0020's `holds-until:` form (`greenharness-quiet/src/lib.rs`). Comment-only change in `crates/greengate/tests/it/spawn_budget.rs`.
