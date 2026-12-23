+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Outside load starves host slots 2 and 3

## Question

A second holder is admitted only while `load1 < cores + 4 x holder jobs` (14
here with one 2-job holder). That load includes work the queue does not own, so
slots 2 and 3 stay shut on a busy day even when free. From the `released` rows
of `waits.jsonl`, the share of busy slot time with only one slot held was 94 to
96% on 2026-12-22 and 12-23, against 41% on 12-11. On 12-23 the load reached
about 490 with 17 jobs waiting; 7 of the 8 cargo commands seen then ran outside
the slots, and 13.4 of 15.4 GB of swap was in use. What should admission do
about load it does not own?

## Look at

- `docs/programmes/host-slot-admission/`: t01 (the load rule), t04 (heavy work
  outside the queue); the cap of 3 is decided and stays
- plan `2026-12-09-host-slots-light-lane.md`, Phase 2 (CPU admission)
- greenbelay's `heavy-build-unqueued`, which advises and does not refuse
- `~/.local/state/greenharness-slots/waits.jsonl`

## Answer looks like

One recommendation backed by the journal, among: admit on CPU share instead of
raw load; make heavy commands outside the queue go through it; add memory as an
input. It says how much of the lost slot time the choice would recover, and
what it risks when the host is truly saturated. A change to the admission rule
is the person's decision, put to them as options.
