# Full reviews: a second host slot with a memory guard

Seats ran on sonnet. Codex did not run: `You've hit your usage limit`, until 2026-12-26.

## Round 1 (body 6fb6102a5e53): six `approve-with-changes`

- architect (63k, 113 s): an environment `1` undid the rollback; doctor named the wrong source; the crate break reaches relais on any resolve, mark `Probe` non-exhaustive.
- backend (58k, 90 s): the rollback trigger could not be observed; merge phases 1 and 2; the lock file claim was wrong; `memory_ms` was unverified; the picture's caption was wrong.
- lang:rust (59k, 71 s): the live read could pass on `None`; tests on `..w.probe()` read the host's memory; the reason was undefined when ramp and memory both block; the lock file claim; `--max-wait` missing.
- po (32k, 44 s): `--max-wait` missing; no release named; the rollback trigger; no number after release.
- tui (59k, 70 s): `--max-wait` missing; the ramp and memory overlap; doctor's source; what `slots` shows. Rejected: printing a hook's queue line again when its reason turns to memory, since it prints once for every reason today.
- unix (41k, 64 s): the environment must only turn the floor off; doctor's source; what `slots` prints.

## Round 2 (body 83b66073a342)

- tui, unix, lang:rust: `approve`.
- backend, architect: `approve-with-changes`, one medium each, the same one. relais cannot adopt the floor before greengate is released, because it takes the crate from the registry.
- po: `approve-with-changes`, two low: "swap thrash" has no reading; the leftovers are not in a phase's files.

## Carried into implementation

- The relais leftover has two steps: before the next greengate release, bound both requirements to `~6.13`; after it, raise them and adopt the floor. This replaces the Decision log's "to land before the next greengate release".
- "Swap thrash" is read as `greengate slots` printing `memory pressure: critical` while two jobs hold.
