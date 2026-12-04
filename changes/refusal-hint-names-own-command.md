- **`greenharness-slots` adds `refused_line_with`, so a caller names its own
  survey command, or none (f27).** `refused_line(bin, marker)` ends the
  `bare`, `dead_pid`, `slot_free`, `io` and `bad_record` hints with
  `see: <bin> slots`, which is right only for greengate: relais has no
  `slots` command. `refused_line_with(bin, survey, marker)` takes the survey
  command separately; with `None` (or a blank one) those hints are the reason
  alone, so a tool's line names only its own commands (ADR-0073).
  `refused_line` keeps its signature and its output, and greengate's lines
  read as before. relais switches to `refused_line_with("relais", None, …)`
  once it requires this release.
