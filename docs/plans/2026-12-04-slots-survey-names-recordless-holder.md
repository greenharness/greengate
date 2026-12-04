---
status: done
branch: prog/follow-ups/f32-slots-survey-names-a-recordless-holder
repos: [greengate]
adrs: [ADR-0014, ADR-0022]
ticket: greengate:follow-ups/f32-slots-survey-names-a-recordless-holder
plan-id: p-01M919BBWEVE1D6WA0P5Y0ADSA
---
# Slots survey names a recordless holder

## Review panel

👉 **Decide:** none — approve if naming the slot file's openers (`lsof`, `ps`) and retrying a lost record write is the right answer.
📍 greengate · 2 phases · next: Phase 1. Panel: backend, lang:rust, tui, unix, architect, po (sonnet), codex.
**Changed by review:** one `lsof -F0pcfn` and one `ps` for every slot, 3 s total; `adds=contract`; failure causes named in text and JSON.
**Verdicts:** round 2: 2 approve-with-changes, 1 approve, backend and unix re-approved on the final body; codex 1 high filed as a follow-up; 16 carried; words 831 → 1139 (×1.37, accepted high findings that state contracts); remove 0, merge 0.
📄 Full reviews: [2026-12-04-slots-survey-names-recordless-holder.reviews.md](2026-12-04-slots-survey-names-recordless-holder.reviews.md)

## Picture

```
greengate slots (survey)              greenharness-slots (crate)
  status_in_on  ------------------->    probe the held slots
                                        read holders/slot-N.who
  Status.unrecorded {slot, cause} <-    live record: a Holder
                                        else NoRecord, Stale, OldClient
  one lsof +c 0 -F0pcfn over every
    unrecorded slot file (3 s total)
  one ps -o pid=,etime= -p P1,P2
  "slot 0: no record; open by pid P (amont, running 1h17m)"

grant (poll returns Granted)
  write_record(holders/slot-N.who)
    NotFound: safe_dir(dir), retry once
    still failing: Lease::record_error(), greengate stderr once
```

The survey asks the crate why each held slot has no live record, then
asks `lsof` and `ps` once each who has those slot files open; the grant no
longer drops a record write when `holders/` is missing.

## Goal

On 2026-12-02 `greengate slots` printed `1 unknown (old client)` for over an
hour, while the holder was a current greengate whose `holders/slot-0.who`
record was gone. After this change the survey says what it can read for a
held slot with no live record: which processes have the slot file open
(found as `lsof` finds them), how long each has been running, and why the
record does not count (`no record`, `stale record`, or `old client` only for
a record the reader cannot parse). And a grant no longer loses its record
silently when `holders/` is missing.

## Non-goals

- relais's own `behind()` copy (`relais/crates/relais/src/verify/heavy.rs`)
  keeps its wording; a follow-up in relais if wanted.
- The queue-ticket line's `old client` (`slot_cmd.rs` `line_of`) is about a
  ticket an older client wrote, and stays.
- No `lsof` call in the wait loop, the queued line or the slots crate
  (`scripts/check-no-deps.sh` keeps the crate dependency-free).
- Finding who removed `/tmp/greenharness-slots-501` at 00:04 on 2026-12-02:
  the reboot of 2026-12-03 10:03 wiped the directory and its journal, so
  the trail is gone (see Decision log).

## Code review

- greengate: backend, lang:rust, unix, tui

## Behaviour

`greengate slots`, a held slot with no live record:

```
host slots: 3 of 3 held (auto: load 4.1, 10 cores)
  relais: cargo test (greengate-wt-x, 4m)  pid 123  jobs 4  session ab12cd34
  slot 0: no record; open by pid 50795 (amont, running 1h17m)
waiting: 0
```

- One line per such slot: `slot N: <cause>; open by <openers>`, each
  opener `pid P (<command>, running <age>)`, joined with `, `: every pid
  other than the survey's own that has the slot file open. `running` is
  the process's age, an upper bound on the hold, never called the hold
  time. The command is `lsof`'s `c` field, untruncated (`+c 0`), with
  control characters stripped. A line wider than the terminal wraps;
  nothing rides on column position.
- Causes: `no record` (no `holders/slot-N.who`), `stale record (pid P
  exited)` (a parsable record naming a dead pid), `old client` (a record
  that does not parse: a shape this reader does not write).
- One `lsof +c 0 -F0pcfn -- <files>` call covers every unrecorded slot
  file, NUL-terminated fields parsed per `p` set, each `n` matched to its
  slot path so a pid is named only on the slots it has open, stdin and stderr null, `LC_ALL=C`, one 3 s budget
  for the whole survey; on timeout the child is killed and reaped. Exit 0
  or 1 with parsable output is an answer (empty: `open by: none`). Else
  `open by: unknown (lsof missing|failed|timed out)`. One `ps -o
  pid=,etime=` call for every opener; `etime` (`[[dd-]hh:]mm:ss`) gives
  whole seconds, and a pid `ps` does not list prints with no age.
- `greengate slots` still exits 0 whatever `lsof` and `ps` answer;
  `--json` stays alone on stdout.
- `--json` keeps `"unknown"` (the count, for compatibility, always equal
  to the number of `unrecorded` entries) and adds `"unrecorded":[{"slot":0,
  "cause":"no_record","record_pid":null,"open_by":[{"pid":50795,
  "command":"amont","age_s":4620}],"open_by_error":null}]`; `open_by` is
  `null` when `lsof` could not answer, and `open_by_error` is then
  `missing`, `failed` or `timeout`; `age_s` is `null` when `ps` gave none.
- The queued line (`queued behind …`) says `N unrecorded` instead of
  `N unknown (old client)`.
- A grant whose `holders/` directory is missing recreates it through
  `safe_dir` and writes the record. A record that still cannot be written
  (`holders` a regular file, say) is kept on the lease as
  `Lease::record_error()`, and greengate prints it once on stderr as one
  plain line through its hook warning (`host slots: the holder record was
  not written: <error>; see greengate slots`); the grant stands.

## Phases

`greenharness-slots` is published: `Status.unrecorded`, the `Unrecorded`
type with its cause enum and `Lease::record_error()` are additive public
API (no outside crate builds a `Status`), shipped with the next minor
release of the workspace version; `unknown` stays.

- [x] Phase 1 — the crate tells why a held slot has no live record
  (`Status.unrecorded`), and the grant retries the record write through
  `safe_dir` and keeps a remaining error as `Lease::record_error()`:
  `crates/greenharness-slots/src/lib.rs`
- [x] Phase 2 — the survey prints the cause and the slot files' openers
  through one `lsof` and one `ps`, behind a runner function the tests
  replace; the queued line says `unrecorded`; a lost record is reported:
  `crates/greengate-runtime/src/slot_cmd.rs`,
  `crates/greengate-runtime/src/host_slots.rs`,
  `changes/f32-slots-survey-unrecorded.md`,
  `docs/programmes/follow-ups/f32-slots-survey-names-a-recordless-holder.md`

## Decision log

- 2026-12-04 — Why the record went missing: a hypothesis the Phase 1 test reproduces,
  not a finding. Every file of the slots
  directory on this machine today was born at one instant (2026-12-03
  10:10:57), seven minutes after the 10:03 reboot: the directory is
  recreated whole when something removes it, and on 2026-12-02 00:04 (no
  reboot then) something did. `try_lock` opens slot files with `O_CREAT`,
  so a poll racing a removal recreates `admission` and `slot-N` in a
  surviving directory without `holders/`; the grant's `write_record` then
  fails with ENOENT and `let _` drops it, until the next `Waiter::new`
  (`safe_dir`) puts `holders/` back, which is why later holders had
  records. The record write is no longer silent: the grant recreates
  `holders/` and retries, and a remaining failure reaches greengate's
  stderr. The remover itself is not named: its journal went with the
  reboot.
- 2026-12-04 — `lsof` lists openers, not the flock owner: probes open slot
  files for an instant. The survey lists every opener other than itself
  and does not pick one.

- 2026-12-04 — At the implementation review, three departures from the
  Behaviour above: a fourth cause, `unreadable record` (`unreadable` in
  JSON), for a record that exists but cannot be read, so `old client`
  means only a record that does not parse (lang:rust, backend, tui,
  codex); the queued line says `N with no record`, not `N unrecorded`
  (tui: the survey's own word); the lost-record line reads `a host slot
  is held, but its holder record was not written: <error>; see greengate
  slots` (tui: no double prefix). `docs/host-slots.md` documents the
  survey, though no phase named it: the plan body was bound by its panel.
  The `lsof` reader thread is dropped, not joined, after a kill, so a
  grandchild holding the pipe cannot hold the survey past 3 s.

## Verification

- Phase 1: a crate test removes `holders/` after `Waiter::new` and before
  the granting poll → the record exists and `record_error()` is `None` →
  passed (`a_grant_makes_holders_again_and_writes_its_record`); without the `safe_dir` retry it fails, so the lost-record hypothesis reproduces. A second test makes `holders` a regular file → the grant
  stands and `record_error()` is `Some` → passed (`a_record_that_cannot_be_written_is_kept_on_the_lease`). Held slots with no
  record, with `{`, with a dead pid → causes `NoRecord`, `OldClient`,
  `Stale`, and `unknown == unrecorded.len()` → passed (`a_held_slot_without_a_live_record_says_why`, with a fourth case: a directory at the record path → `Unreadable`).
- Phase 2: unit tests feed the runner canned `-F0` output, a missing
  binary and a timeout, and `etime` values `05:03`, `1:02:03`,
  `3-01:02:03` → the lines and JSON above → passed (`etime_reads_minutes_hours_and_days`, `lsof_fields_name_each_pid_with_its_files`, `openers_are_matched_to_their_slot_file_with_ages`, `lsof_failures_are_named_and_exit_one_is_an_answer`, `an_unrecorded_slot_reads_its_cause_and_openers`, `the_runner_names_a_missing_program_and_kills_a_slow_one`). A held slot with no
  record in a scratch `GREENHARNESS_SLOT_DIR` (another process holding
  the flock): `greengate slots` and `--json` name its pid, exit 0 →
  `slot 0: no record; open by pid 77205 (Python, running <1m)`, and JSON `"unrecorded":[{"slot":0,"cause":"no_record","record_pid":null,"open_by":[{"pid":77205,"command":"Python","age_s":3}],"open_by_error":null}]`, exit 0 both; with `PATH` lacking `lsof` → `open by: unknown (lsof
  missing)`, exit 0 → `slot 0: no record; open by: unknown (lsof missing)`, exit 0.

## Implementation review

- implementation-review (opus): round 1 approve-with-changes (exhaustive match fixed; plan record here); Delta approve-with-changes (`value` → `field_text`, comment placement fixed), re-run approve-with-changes with only this record left; 88k, 260 s.
- backend (sonnet): approve-with-changes → approve; unreadable cause fixed, probing waiters documented; deliberate: no end-to-end test (hand pilot above), grant window (record written under the admission lock).
- lang:rust (sonnet): approve-with-changes → approve; `Unreadable`, `pub(crate)`, reader not joined, `Some(0 | 1)`; deliberate: `record_error` stays a `String`.
- unix (sonnet): approve-with-changes → approve; reader not joined after a kill; deliberate: `lsof` found on `PATH`.
- tui (sonnet): approve-with-changes → approve; `with no record`, `unreadable record`, one prefix, 80 columns documented; deliberate: no next-step hint.

## Outcome

Shipped both phases in one PR: the survey names each recordless slot's cause and openers, and a grant makes `holders/` again before writing its record. Not shipped: the admission-busy survey still reads records only (codex; follow-ups f51), and relais's own queued line still says `old client` (f52). Surprise: the 2026-12-03 reboot had already wiped the evidence, so the cause stays a hypothesis the test reproduces.

<!-- panel: repos=greengate adds=contract reviewers=backend,lang:rust,tui,unix,architect,po body-sha=38a5403243fd -->
