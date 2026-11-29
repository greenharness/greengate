+++
type = "task"
mode = "afk"
status = "open"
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
