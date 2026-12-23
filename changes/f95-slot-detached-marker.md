- A command run by `greengate slot run --detach` no longer sees
  `GREENGATE_SLOT_DETACHED`. A `slot run` inside it that queues on its own now
  waits to its own `--wait` instead of ending on the detached worker's stall
  window. It also follows the foreground rules: a `--wait` above 570 s now exits
  2, even under a held slot.
