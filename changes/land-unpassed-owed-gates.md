- **`greengate land` names the owed gates that did not pass (f34).** A land
  whose `warn` gate failed, warned, could not run, or was deferred to CI on a
  busy host used to report a plain `landed`. Land now prints
  `gate <name> did not pass (<outcome>)` on stderr, after the `next` commands
  and before the verdict. `--json` and a detached land's receipt carry
  `gates.unpassed` (`[{"gate", "outcome"}]`, always present). `outcome` is
  `deferred`, `warned`, `failed`, `unavailable` or `unknown`. Exit codes and
  `status` are unchanged. Land reads this back from the records the
  pre-stage left. The run notes gain a `covered <epoch> <gate>` line for
  gates the push skipped as already passed. Older greengate versions ignore
  that line, and it is never counted as a run.
  An older greengate that runs in the same repository (an older installed
  hook, say) drops that line when it rewrites the note, and land then
  reports such a gate as `unknown` rather than passed.
