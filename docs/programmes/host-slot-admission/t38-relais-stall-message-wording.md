+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["relais"]
+++
# relais's stall message: its wording, its position, and its length

## Question

relais#659 ([t36](t36-relais-stall-window-edges.md)) added a next step to the
host-slot stall message. Its review left three points, each a small relais
change or a line saying why it stays:

1. The message says "run the task again once the line moves", but relais has
   no command that shows the line. Should it say "later"?
2. "position <p>" is 0-based ([t32](t32-relais-host-slot-wait-stall.md)).
   Should it say 1-based, or name the jobs ahead? t34 may match on the
   message's start, so any change keeps or updates that match.
3. The message is now about three times longer. Does a ledger column or the
   relais pane cut it? No test pins the full `blocked
   (admission_wait_exhausted)` text.

## Look at

- relais `crates/relais/src/verify/heavy.rs` (the `LeaseStop::SlotLine(Stalled)`
  message), the ledger's `transitions.reason` and the pane that shows a
  blocked run.
- relais#659's plan and review in relais `docs/plans/`.

## Answer looks like

- One relais PR, with a test that pins the full message, or a line per item
  saying why it stays as it is.

## Resolution

**Decided: one wording change, two items stay.** One relais PR (relais#660, `fix(verify): the stall reason says later`), with a test that pins the whole
message.

1. **"once the line moves" becomes "later".** relais has no command that
   shows the line, and the plan's own non-goal keeps `greengate slots` out of
   the message (every Green Harness part is optional). "Later" promises
   nothing relais cannot show. The message's start is unchanged, so t34's
   match on it holds.
2. **"position <p>" stays 0-based, and the prefix stays word for word.**
   The pane's own `still queued for <class> at position <p>` event
   (`heavy.rs`, `Holding::Slot`) uses the same number, so a 1-based stall
   message would disagree with the line above it on the same screen. t34 may
   match on the prefix. Naming the jobs ahead needs the holders' list, which
   `LineEnd::Stalled` does not carry: a crate change, not filed (nobody
   asked for it; `greengate slots` shows the holders).
3. **Length: nothing cuts it, and a test now pins it.** The message is 238
   characters at `window_s` 1800 and `position` 3, against about 80 before
   t36. The ledger keeps `transitions.reason` whole (no cut in the writer).
   The pane draws the latest decision as one row,
   `decision admission_queue_ended · <message>`, and the plugin does not clip
   it (`pane.ts:133`); the 60-character `shownDetail` cut applies to a
   step's detail, not to a decision. How a narrow terminal wraps that row is
   the host's, and was not checked in a real pane. `the_stall_reason_reads_whole`
   in `verify/heavy/tests.rs` pins the whole text, which no test did.

relais `CHANGELOG.md`'s Unreleased line for t36 carries the new wording; the
change ships with the next relais release, whoever cuts it.
