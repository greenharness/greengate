+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["amont"]
+++
# A land refuses evidence-missing right after its own pre-stage stamped the tree

## Question

Twice on 2026-11-26, on greengate 5.2.0, `land --detach` printed
"cargo-test is declared at commit time, but N pushed commits carry no record
of it — running it here", ran it in pre-stage, printed "✓ stamped
pre-push-cargo-test … for this tree" and "✓ rehearsal of <sha> passed", and
then refused with `evidence-missing` for `pre-push-cargo-test`. A second
`land` of the same tree passed at once. Why does the pre-stage's own stamp
not count as its evidence on the first land, and should land read the stamp
it just wrote?

## Look at

- greenbelay `chore/release-6.18.1` at `988c4747`, and greengate
  `chore/t21-rename` at `a84488f8` (a merge commit: two pushed commits with no
  commit-time record). The land logs are under each worktree's
  `greengate/land/`, gone with the worktrees; the excerpts are in decisions
  topo-spotter-rename t21's Resolution, finding 1.
- The inbox line of 2026-11-25 (greenrack, `pre-push-registry` on the
  cluster executor) refuses `evidence-missing` the same way, for another
  cause.

## Answer looks like

A merged change and a test: a land whose pre-stage runs a commit-time gate
for unrecorded commits and passes it pushes on its first attempt.

## Resolution

gist: not reproduced with one greengate; the sighted tree's notes show the first stamp was another version's, so the hook refused it. A regression test pins the same-version case.

- Answer to the question: the pre-stage's stamp did not count because a built-in gate's token seals the running binary's version (`gate_identity::builtin_token`: `builtin\0<gate>\0<version>`), and the stamp the first pre-stage wrote carried another version than the hook's. Evidence, greengate's `a84488f8` (tree `c9c74730`): `git notes --ref=greengate-gate show a84488f8` lists `pre-push-cargo-test@1a412c1f905ca181` and `pre-push-cargo-test@2653670353ffc0f5`, two `run … pre-push-cargo-test pass` lines 2194 s apart. `printf 'builtin\0pre-push-cargo-test\0%s' <v> | git hash-object --stdin | cut -c1-16` gives `1a412c1f905ca181` for 5.1.1 and `2653670353ffc0f5` for 5.2.0. So the first land ran under 5.1.1 while its hook judged under 5.2.0; the second land re-ran the gate under 5.2.0 (it did not "pass at once"). The f06 guard (`land_hook::split`) compares land with the pre-push hook and did not fire on that machine; why is not in the notes (the worktrees and logs are gone).
- Not reproduced: a land whose pre-stage runs the built-in `cargo-test` paired with an unrecorded commit-time `cargo-test`, over a merge tip, with and without `greengate.testPushedTree`, on main and on v5.2.0 pushes at its first attempt. Pinned by `land_with_an_unrecorded_commit_time_namesake_pushes_on_its_first_attempt` in `crates/greengate/tests/it/push_gates.rs` (same-version case only; it cannot catch the split).
- Should land read the stamp it just wrote? Land's pre-stage already trusts `rehearse --wait`'s exit; a check of each owed gate's token under land's own version would need the hook's `decide` (pair, twin, warn and cluster answers), so it is not a small change. Follow-up for the driver to file: when the hook refuses `evidence-missing` after a pre-stage that passed, name both versions (stamp's and hook's) and the re-run command, on stderr, with the existing exit code; and find how the f06 guard missed a 5.1.1/5.2.0 split.
- Plan: docs/plans/2026-12-04-land-own-stamp-regression.md.
