- **`greengate slots` names who has a recordless slot open, and why it has
  no record (f32).** A held slot whose holder record is missing, stale or
  unparsable used to print `unknown (old client)`, even for a current
  greengate whose record was lost. It now prints one line per slot, `slot N:
  no record; open by pid P (amont, running 1h17m)`, from one `lsof` and one
  `ps` within 3 s (`open by: unknown (lsof missing|failed|timed out)` when
  `lsof` gives no answer; the command still exits 0). `--json` keeps
  `unknown` and adds `unrecorded` (`slot`, `cause`, `record_pid`, `open_by`,
  `open_by_error`). The queued line says `N with no record`. A grant whose
  `holders/` directory is gone makes it again before writing its record,
  and a record that still cannot be written is printed once on stderr.
  `greenharness-slots` adds `Status.unrecorded`, `Unrecorded`, `RecordCause`
  and `Lease::record_error()`.
