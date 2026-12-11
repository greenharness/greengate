# Full reviews: slot run detach

Round 2, all four approve-with-changes, carried into implementation:

- the sh wrapper takes argv as `"$@"`, traps TERM and forwards it (`kill <pid>` frees the place; `exited 143`), writes the exit marker on its own line, and the worker re-execs without `--detach`;
- prune logs older than 7 days on each `--detach`; `--now` refusal text `--detach cannot be used with --now: --now never queues; drop --detach`; foreground hint reads `greengate slot run --detach -- <cmd>`;
- tests: argument with spaces and a quote, the `--max-wait` default (1800 with `--detach`), `why` absent with `--max-wait 0`, `kill <pid>` releases the place;
- readers of `waits.jsonl` named in the change note; process group (not session) accepted because SIGHUP is ignored.
