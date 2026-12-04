- **A refused marker's hint names `greengate slots` for every caller (f27).**
  `greenharness_slots::refused_line` printed `see: <bin> slots`, so relais's
  `bare`, `dead_pid`, `slot_free`, `io` and `bad_record` refusals pointed at
  `relais slots`, which does not exist. The hint now always names
  `greengate slots`, the survey of the host's slot directory; `bin` stays the
  line's prefix and the signature is unchanged, so relais gets the fix with a
  `cargo update`. greengate's own lines read as before.
