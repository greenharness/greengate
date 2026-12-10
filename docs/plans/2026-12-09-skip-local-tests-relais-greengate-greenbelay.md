---
canonical: decisions:docs/plans/2026-12-09-skip-local-tests-relais-greengate-greenbelay.md
phases: [4]
status: done
---
Part of [Skip local tests in relais, greengate, greenbelay](https://github.com/fredericrous/decisions/blob/main/docs/plans/2026-12-09-skip-local-tests-relais-greengate-greenbelay.md).

## Code review

- greengate: none — config and markdown only

## Implementation review

- round 1: approve-with-changes (59k, 53 s); busy-host wording and command name fixed.
- rounds 2-4 (46k/78k/21k): approve-with-changes; short-name stamp still exits 4, so relais.toml names the full id (person's choice); Makefile comment and holds-until added; release check named `ci-rust`/`ci-windows-test` in the decisions amendment, which lands first.
- rounds 5-6 (56k/36k): CI showed macOS and Windows deferred to the push to main, so `AGENTS.md` and a `greengate.conf` comment name where each test leg runs (person re-trusted); approve.
