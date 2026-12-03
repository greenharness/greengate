- **Maintenance narrows the tests once a selector is declared (ADR-0094).**
  In project mode `maintenance` (the default), a trusted, blocking
  `test-selected` declaration replaces its stack's full test gate: a `rust`
  selector drops `cargo-test` (the built-in and a declared one, at either
  stage), a `vitest` selector drops `run-tests-js`. The stage says
  `N checks replaced by test-selected: <ids>`, and `greengate list` reads
  `replaced by test-selected`. The full gate is dropped as a skip, never
  paired, so the attestation never names it and CI's full PR suite still
  runs. A skipped or warn-only selector replaces nothing, and without a
  selector `maintenance` runs the full suite as before. `rnd` now drops
  `test-selected` with the other test gates. The generated AGENTS.md block
  gains a paragraph on answering a test-selection request when the manifest
  declares the gate.
