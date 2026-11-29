+++
type = "task"
mode = "afk"
status = "open"
blocked_by = ["t33-relais-stall-at-admission-budget"]
repos = ["relais", "amont"]
+++
# Count relais's host-slot stalls a workday after the t33 release

## Question

[t33](t33-relais-stall-at-admission-budget.md) made relais's host-slot wait
stall at `admission_wait_seconds` (1800 s) instead of 300 s, unreleased on
2026-11-29. Once the next relais release (after 0.96.1) is installed, does a
workday show no run blocked on a host-slot stall while the line was moving?

## Look at

- `relais --version`: it must print a release that contains relais#657. If
  not, the ticket waits.
- The relais ledger (`~/.local/state/relais/ledger.sqlite`,
  `transitions.reason = 'admission_wait_exhausted'`, messages "host slot line
  made no progress") for one workday after the install.
- `/tmp/greenharness-slots-501/waits.jsonl` for the same day: admissions in
  the 10 min after each stall. A killed waiter leaves no row there
  ([t35](t35-relais-killed-waiter-end-row.md)), and a coordinator cancel is a `deferred`
  row with no `end`: count it as a cancel, not a stall.
- Kills in line, from run events (`~/.local/state/relais/runs/*/events.jsonl`):
  a run whose last event is a host-slot wait. If any show up, file the crate's
  `abandoned` row (t35's Resolution) as a ticket.
- The release must also contain relais#659
  ([t36](t36-relais-stall-window-edges.md)): one live run with a non-UTF-8
  `GREENHARNESS_SLOT_STALL_S` prints `stall_window_ignored` with its bytes.

## Answer looks like

- The install time, the workday counted, and the number of host-slot stall
  blocks: the goal is 0 at position 0 with another job admitted in the next
  10 min. Each stall that is left, with its position, wait and the next
  admission.
- Whether t32's decision holds, or the window needs another look.
