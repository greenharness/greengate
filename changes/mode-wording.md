- **Say what a project mode does, once and correctly (ADR-0094).** A stage
  run prints `N checks skipped by mode rnd: <ids>` once: the questions
  asked about a stage beside its run (the stamps a push owes, its audits,
  what `greengate land` must run first) no longer print it, nor the
  `hook.skip`, `replaced by test-selected`, `paused during` and
  `held back` lines, which a pre-push hook printed two to four times. The
  generated AGENTS.md paragraph now says what each mode runs: `rnd` names
  the test gates it drops at commit and push; `maintenance` says each gate
  runs at its declared stage, and that a gate declared at both runs once
  for a commit that passed it at commit. The rnd JS CI templates say
  `base branch <ref> could not be fetched` when the pull request's base
  cannot be fetched, and leave git's error on the log, instead of
  `base does not declare rnd yet`; the decision (`maintenance`, full run)
  is unchanged.
