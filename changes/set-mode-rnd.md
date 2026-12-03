greengate 6.5.0 adds the project mode of decisions ADR-0094: `set mode rnd`
or `set mode maintenance` in a trusted `greengate.conf`, strict and set once,
read only from the committed file (no `git config` override). `set mode rnd`
drops the test gates at both stages (`pre-push-run-tests-js`,
`pre-push-cargo-test`, `pre-push-go-test`, `pre-push-pytest`, and any declared
check of the same short name, such as a `pre-commit cargo-test` line); clippy,
go-vet, pyright and every other gate still run. A dropped gate is announced
once per stage (`checks skipped by mode rnd`), is not owed by a push or `run
--stamp`, and shows in `greengate list` as `skipped via mode rnd`; `greengate
list --json` adds `mode` and `mode_declared`, and an untrusted declared mode
is named as not applied. The generated AGENTS.md block gains a paragraph only
where a mode is declared, so every other repository's block is unchanged. The
JS CI templates read the mode: an `rnd` pull request runs one job that
verifies the push gate's signed note and posts `greensummit/push-gate`, and
main runs the full set and posts `greensummit/main-tests` with each failing
test labelled new or still failing. A repository that declares `set mode`
needs greengate 6.5.0 on every host that commits to it: an older greengate
refuses the key.
