+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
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
