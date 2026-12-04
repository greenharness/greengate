- **`slot run` ends with its parent (f31).** A `greengate slot run` whose
  parent exits (a killed hook, a test that died, a closed terminal) no longer
  outlives it holding a slot. Running, it stops its command (SIGTERM, then
  SIGKILL after 2 s), frees the slot (journalled `released`) and exits.
  Waiting in line, it leaves the line, journals the wait as `orphaned` and
  runs nothing. A SIGTERM or SIGHUP sent to the run itself takes the same
  path, forwarded to the command. `nohup greengate slot run -- …` (SIGHUP
  ignored) and a run started by init (ppid 1) keep running. Exit codes: the
  command's status; 75 when `--max-wait` runs out; 129 when the parent exited
  while the run waited; 128 plus the signal when the command was stopped or
  the run itself was signalled. A stderr nobody reads no longer panics the
  run.
