---
status: done
branch: prog/follow-ups/f12-slot-flag-allowlist
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f12-slot-flag-allowlist
plan-id: p-01M90N5GT1HNF23CENRMZNR79N
---
# f12: each verb owns its flag list

## Review panel

👉 **Decide:** none — approve if one list per verb, read by its parser and the dispatcher, closes the #530 drift.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex (gpt-5).
**Changed by review:** `refused_flag` shared by `run_sub` and the test; gate scope over values and `--`; cross-verb and refusal cases pinned.
**Verdicts:** round 1 four approve-with-changes; round 2 backend, tui, unix approve, lang:rust approve-with-changes; codex approve-with-changes; 5 carried; words 744 → 1041 (×1.40, verification rows taken by the agent in the drive); remove 0, merge 0.
📄 Full reviews: [2026-12-04-slot-flag-allowlist.reviews.md](2026-12-04-slot-flag-allowlist.reviews.md)

## Picture

```
before                                after
main.rs known_flags(Slot)             slot_cmd::SLOT_SWITCHES, SLOT_VALUED
  ["--reason","--to",...]  (a copy)     (RUN_VALUED ++ PROMOTE_VALUED)
slot_cmd parse_promote                  |                |
  match "--reason" | "--to"         main.rs reads   parse_promote gates
  -> drifts from the copy           the same list   on PROMOTE_VALUED first
```

One list per verb, read by both the dispatcher and the verb's parser: a new flag is either on it, or refused by both.

## Goal
A flag added to `slot`, `slots`, `land` or `test-selected` cannot be refused by greengate's dispatcher while the verb's own parser accepts it, the bug of host-slot-admission t13 (#530) that only the end-to-end test caught. The verb's module owns the list; `known_flags` in `crates/greengate/src/main.rs` reads it.

## Non-goals
- No change to any flag, message or exit code a user sees.
- The verbs whose flags are read in `main.rs` or by presence checks (`rehearse`, `changelog`, `stamps`, `attest`, `list`, `run`, and the rest) keep their lists in `known_flags`: their flags are not parsed by a second, strict parser, so there is no second list to drift from. The policy for a verb that gets a strict parser in its own module is written in the ticket's Resolution: the module exports its list and `known_flags` reads it.
- No generated allowlist (a derive or a macro over every verb).

## Code review
- greengate: backend, lang:rust (unix, tui left out: no output, flag or exit code changes)

## Behaviour
- `crates/greengate-runtime/src/slot_cmd.rs` keeps `RUN_SWITCHES` (`--now`), `RUN_VALUED` (`--weight`, `--max-wait`, `--on-timeout`) and `PROMOTE_VALUED` (`--reason`, `--to`) as separate consts, and exports `SLOT_SWITCHES` (the switches of every `slot` verb) and `SLOT_VALUED` (`RUN_VALUED` then `PROMOTE_VALUED`, joined by a small `const fn` into an array sized `RUN_VALUED.len() + PROMOTE_VALUED.len()`), so each flag is written once, in its own verb's list. The private `SWITCHES` and `VALUED` that are `slot run`'s today are renamed `RUN_SWITCHES` and `RUN_VALUED`; the exported `SLOT_*` names mean the union. `slot run`'s `parse` reads `RUN_SWITCHES` and `RUN_VALUED` as today. `parse_promote` refuses a `-` word not in `PROMOTE_VALUED` before its `match`, with today's text, `unknown argument {flag:?}`; a new `match` arm is unreachable until its flag is listed. In every parser the gate runs at the loop's head only, so a value an arm consumes (`--reason -x`) and the words after `--` (split off before the parser) never reach it; a parser test pins `--reason -x`. Promote still splits on `=` only in a word that starts with `--` (slot_cmd.rs:220-222); `run` still splits on any `=`. `slots_command` checks its own arguments against an exported `SLOTS_SWITCHES` (`--json`), where it compares with `--json` today.
- `crates/greengate-runtime/src/land.rs` exports `SWITCHES` (`--force`, `--json`, `--dry-run`, `--detach`, `--worker`) and `VALUED` (`--tag`, `--wait`, `--receipt`, `--lock-fd`). `parse_options` refuses a `-` word whose name (before any `=`) is not on either list, before its `match`, with today's refusal text; `--receipt=x` and `--lock-fd=3` still fail in the `match` as today (only `--tag=` and `--wait=` take `=`), pinned by a test. The dispatcher passes `land` the whole argument list (it strips at `--` only for `slot` and `test-selected`), so the gate sees the words the dispatcher saw. Each parser also gets a committed test that every listed flag is accepted.
- `crates/greengate-runtime/src/test_select.rs` exports `SWITCHES` (`--full`) and gates its loop the same way, with today's `unknown flag {other:?}` text.
- `known_flags` in `crates/greengate/src/main.rs` returns those consts for `Sub::Slot`, `Sub::Slots`, `Sub::Land` and `Sub::TestSelected`; its other arms are unchanged.
- A dispatcher test in `main.rs` runs the documented forms through `split_at_dashes`, `known_flags` and `unknown_flag`, through one extracted `refused_flag(sub, args)` that `run_sub` itself calls (so the test cannot drift from it): `slot promote 9-0 --reason r --to=1`, `slot promote 9-0 --reason r --to 1`, `slot run --weight 2 --now -- cargo test --nocapture`, `slots --json`, `land --tag v1 --json --receipt r --lock-fd 3 --wait=w` and `test-selected rust --full`. Each must give `None`; so must `slot run -- cargo --reason` (flags after `--` are the command's). `slot promote 9-0 --bogus`, `slots --bogus` and `land --bogus` must each give `Some("--bogus")`. A cross-verb case, `slot promote 9-0 --reason r --weight 2`, gives `None` at the dispatcher and is refused by `parse_promote` as `unknown argument "--weight"`: the dispatcher's `slot` list is the union of the verbs', as today, and that split is left as it is. This is the test #530 lacked: parser tests green, the dispatcher refusing.

## Phases
- [x] Phase 1 — own the lists in `crates/greengate-runtime/src/slot_cmd.rs`, `crates/greengate-runtime/src/land.rs` and `crates/greengate-runtime/src/test_select.rs`, read them in `crates/greengate/src/main.rs` with the dispatcher test, and write the Resolution in `docs/programmes/follow-ups/f12-slot-flag-allowlist.md`.

## Verification
- `cargo test -p greengate --bin greengate` (the dispatcher test) and `cargo test -p greengate-runtime --lib slot_cmd land test_select`: expected pass. A gate, not the check (the mutations and the pilot are): run as three commands, one filter each (a carried Codex finding), on the final tree after the review fixes: bin 8 passed (the dispatcher test 1 by name); `slot_cmd` 10, `land` 29, `test_select` 24 passed; `cargo fmt --check` clean; `cargo clippy --all-targets -p greengate -p greengate-runtime -- -D warnings` clean.
- The end-to-end tests that caught #530: `cargo test -p greengate --test it slot_run::` (the promote tests included): expected pass. Actual: 16 passed (14.9 s).
- Mutation 1, not committed: add a `"--foo"` arm to `parse_promote` without listing it, and call `parse_promote` with `--foo x`: expected `unknown argument "--foo"`. Actual: a test asserting exactly that error passed.
- Mutation 1b, not committed: add a `"--foo"` arm to `land::parse_options` and to `test_select::parse_args` without listing it: expected each to refuse `--foo` with today's text. Actual: both mutation tests passed (`unknown argument `--foo`; takes only …` and `unknown flag "--foo"`).
- Mutation 2, not committed: remove `--to` from `PROMOTE_VALUED`: expected the parser test `promote_takes_one_job_a_reason_and_an_optional_place` and the dispatcher test both red. Actual: both FAILED (slot_cmd.rs:894, main.rs:1804); the sources were restored from copies and `git diff --stat` matched before and after.
- Piloted on the built binary: `greengate slot promote 1-0 --reason r --to 1` reaches the promote parser (its error names the job or the queue, not `unknown flag`), and the first stderr line of `greengate slot promote 1-0 --bogus` is still `unknown flag "--bogus" for `slot``, exit 2. The cross-verb forms `slot run --reason r -- true` and `slot promote 1-0 --now` give the same exit code and stderr as on main, with empty stdout. Actual, on the built binary of the final tree, each compared with the installed greengate 6.10.0 (its slot code is main's): `--reason r --to 1` and `--reason=r --to=1` exit 1, `slot promote refused (not-queued): no waiting job 1-0`; `--bogus` exit 2, `unknown flag "--bogus" for `slot``; `slot run --reason r -- true` exit 2, `slot run: unknown argument "--reason"`; `slot promote 1-0 --now` exit 2, `slot promote: unknown argument "--now"`; `--foo=bar` exit 2, `unknown flag "--foo=bar" for `slot``. Same exit code and byte-identical stderr as 6.10.0 in all six, stdout empty. (The full USAGE after the refusal line scrolls it off an 80x24 terminal; unchanged here, filed as a follow-up.)

## Decision log
- 2026-12-04 — the verb's module owns its list and the dispatcher reads it, rather than a test comparing two lists, because a shared list cannot drift and needs no edit in two places; the parser's membership gate is what makes a new flag fail until it is listed.
- 2026-12-04 — the land and test_select gates are covered by the uncommitted Mutation 1b only: their trailing `other =>` arm already refuses an unlisted word, so a committed test of the gate alone would copy that arm (carried lang:rust round-2 finding).
- 2026-12-04 — `changelog` parses its own flags too (`collect` refuses unknown ones, `check` parses `--base`); it is not migrated here and is filed as a follow-up, with the USAGE scroll-off (carried Codex and tui findings).
- 2026-12-04 — review fixes: `slot_cmd`'s exported union is named `SLOT_SWITCHES` and `SLOT_VALUED` (not `SWITCHES`/`VALUED`, which read as one verb's list); the cross-verb refusal is pinned in the parser test. Kept: the `const fn` join over a literal plus an equality test, which would be a second copy; `parse_promote` names the flag without its `=value`, as it did before.
- 2026-12-04 — implemented inline in the ticket session (the programme ticket protocol runs worktree-task itself), not through a relais run.

## Outcome
`slot`, `slots`, `land` and `test-selected` own their flag lists; `known_flags` reads them and `refused_flag` is shared by `run_sub` and the dispatcher test. No flag, message or exit code changed. The Picture still shows only the `slot` path (carried backend finding).

## Implementation review
- implementation-review (opus): round 1 approve-with-changes (status, pilot shows the built binary, tautological assert, suite row as gate), all fixed; delta approve-with-changes, Behaviour renamed to `SLOT_*` here (103k, 86 s).
- code-review lang:rust (sonnet): round 1 approve-with-changes (`SLOT_*` rename fixed; literal `VALUED` and the split-name text kept deliberate); delta approve (42k, 29 s).
- code-review backend (sonnet): approve (53k, 27 s); cross-verb refusal pinned in the parser test; the gate-only test gap kept deliberate (Decision log).
- Candidates: 8 `names.reveal-intent` hits, all fine (short names in tiny scopes and closures).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=99b5cc37d129 -->
