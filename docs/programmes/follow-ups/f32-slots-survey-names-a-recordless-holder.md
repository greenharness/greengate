+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `greengate slots` calls a held slot with no record an old client

## Question

On 2026-12-02 `greengate slots` printed `1 unknown (old client)` for over
an hour. `lsof` on `/tmp/greenharness-slots-501/slot-0` named the holder:
pid 50795, `amont --hooks-dir …/relais/.git/hooks pre-push`, the same
greengate 6.2.0 binary as every other holder (`amont` is a symlink to it).
It had no `holders/slot-0.who` record. Every holder admitted after 00:04
had one, and the slot files and the admission lock were all touched at
00:04, so the record was most likely dropped by whatever reset the
directory then; the record write is best-effort (`host_slots.rs`, "a
missing record shows unknown"). Should the survey stop naming a cause it
does not know, and say instead what it can read: which pid holds the
slot's flock, and for how long?

## Look at

- `crates/greenharness-slots/src/lib.rs`, `read_holders`: a held slot
  whose record is missing, unparsable or names a dead pid all count
  `unknown`.
- `crates/greengate-runtime/src/slot_cmd.rs`, the `unknown (old client)`
  lines of the survey and its JSON.
- `crates/greengate-runtime/src/host_slots.rs`, the best-effort record
  write, and what touched `admission` and `slot-*` at 00:04.
- t09 (journal holders and hold time), for the hold-time column the
  survey already has for recorded holders.

## Evidence

- Survey at 00:40 and 00:58 on 2026-12-02: `3 of 3 held`, then
  `2 of 3 held`, each with `1 unknown (old client)`; `lsof -F pcn` on the
  three slot files: `p50795 camont … slot-0`, no `.who` beside it.
- `ls -la /tmp/greenharness-slots-501`: `admission`, `slot-0`, `slot-1`,
  `slot-2` all dated `Dec 2 00:04`; pid 50795 started about 23:43 the
  evening before; the two recorded holders started after 00:04.

## Answer looks like

- A held slot with no readable record prints the flock holder's pid and
  its age, found as `lsof` finds it, and says `no record`, not
  `old client`; `old client` stays for a record of a shape the reader no
  longer writes.
- Why the record went missing is found, and either the record write is
  no longer best-effort or the reset that removed it is named in the
  ticket's closing commit.

## Resolution

gist: `greengate slots` names a held slot's cause (`no record`, `stale record`, `old client`, `unreadable record`) and the processes that have its slot file open (one `lsof`, one `ps`, 3 s); a grant whose `holders/` is gone makes it again, and a record still not written reaches stderr.

- The survey line is `slot N: <cause>; open by pid P (<command>, running <age>)`. `running` is the process's age, an upper bound on the hold: no record means the hold time itself is not known. `lsof` lists openers, not the flock owner, so every opener but the survey itself is named. `--json` keeps `unknown` and adds `unrecorded`. `old client` stays only for a record that does not parse; a record that cannot be read is `unreadable record` (added at the implementation review).
- Why the record went missing, a hypothesis the new crate test reproduces: the slots directory was removed at 00:04 on 2026-12-02 and its files made again at once. `try_lock` opens a slot file with `O_CREAT`, so a probe racing the removal recreates `admission` and `slot-N` without `holders/`; the grant's record write then failed with ENOENT and was dropped (`let _`), until the next `Waiter::new` made `holders/` again, which is why later holders had records. The remover is not named: the reboot of 2026-12-03 10:03 wiped the directory and its journal (every file there today was born at 10:10:57). The record write is no longer best-effort: `write_grant_record` makes `holders/` again through `safe_dir` and retries once, and `Lease::record_error()` carries a remaining failure to greengate's stderr.
- Pinned by `a_held_slot_without_a_live_record_says_why`, `a_grant_makes_holders_again_and_writes_its_record` and `a_record_that_cannot_be_written_is_kept_on_the_lease` (crate), and the `slot_cmd` tests for `etime`, `lsof -F0` parsing, opener matching, failures and the runner's timeout.
- Plan: `docs/plans/2026-12-04-slots-survey-names-recordless-holder.md`.
- Follow-ups, filed to the inbox: with the admission lock busy the survey reads records only and shows no unrecorded slot (codex on the plan); relais's own `behind()` still says `unknown (old client)`.
