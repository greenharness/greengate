+++
status = "standing"
+++
# Follow-ups

## Destination

Work noticed while doing something else in greengate is a ticket here, and each one is closed, or knowingly dropped, by a merged change.

## Notes

- Lines filed from the repository inbox at a session boundary (worktree-task Handoff).
- One pull request per ticket, unless two tickets touch the same function.

## Decisions so far

2026-12-21: filed f80 (afk, a copied `sign evidence` step without `GATE:` fails with an unbound variable, not a pointed hint) and f81 (afk, run the full greengate workspace test suite after the marked-block change; f346's run did not finish), leftovers of decisions f346 (greengate#805, merged 88d156c).

- [f01 lock-route polish](f01-lock-route-polish.md): the production export is asked lazily, once per lock directory and only on findings; every lock-route warning names its Next step. greengate#501, unreleased.
- [f03 unchecked cache masks an upgrade](f03-unchecked-cache-masks-upgrade.md): an `unchecked` record carries the version that wrote it and answers only to that version; clean and findings records still answer across versions. Unreleased.
- [f04 lock-route names](f04-lock-route-names.md): the registry parameter stays `ctx` in all 15 checks (one name for one type); the test scratch directories are `scratch_dir`.
- [f05 rehearsal uses the live venv](f05-rehearsal-uses-live-venv.md): a push snapshot puts its own copies of the borrowed venv's editable `.pth` directories first on `PYTHONPATH`. Unreleased.
- [f06 land version split](f06-land-version-split-with-hook.md): land refuses before its pre-stage when the pre-push hook would run another greengate version, naming both and the re-bake; `greengate init` from a worktree's `node_modules` keeps re-baking the shared hooks (the repository's pinned version). Unreleased.
- [f34 land shows unpassed owed gates](f34-land-shows-unpassed-owed-gates.md): land keeps `gates.owed` and adds `gates.unpassed` (gate and outcome) for owed gates that did not pass, one stderr line each, exit codes unchanged; relais needs no change. greengate#611, released in 6.11.0.
- [f55 tree-parity skipped step](f55-tree-parity-skipped-step.md): tree-parity also compares a step skipped on a built-in test gate with the blocking `pre-commit` declaration the gate defers to, and warns on a difference. greengate#695, unreleased.
- [f56 failed gate did not block](f56-failed-gate-did-not-block.md): a `failed` owed gate blocks a land only when declared `block`; a `warn` gate that fails is shown and the land goes through (relais PR 870's probe gate is `warn`). `docs/configuration.md` says so; no code change. greengate#698.
- [f58 stamp skipped twin](f58-stamp-skipped-commit-twin.md): `token_for`, `twin_of` and the PreCommit arm of `verdict_ids` pair a skipped commit-time declaration with its push twin (`paired_commit_decls`), so `run --stamp cargo-test` exits 0 on a docs-only tree; stages, `default_gates` and owed gates keep the skip. greengate#710, unreleased.
- [f60 post-release npm check](f60-post-release-npm-check-retries.md): no greengate change. The immediate npm read is step 5 of the user's `tag-release` skill, a single `npm view` right after the run's `conclusion` check; its retry bound is 5 minutes, every 10 s, a timeout meaning "not yet published". greengate#714, merged 2026-12-13.
- [f62 worktree sweep removed a claimed worktree](f62-worktree-sweep-removed-claimed-worktree.md): no greengate change. The sweep is the user's global `worktree-sweep` skill, which no repository versions; its `SKILL.md` was last modified 2026-12-12, and it now has a live-claim check (`live_claim()` in `sweep.py`, reading `greenbelay board --repo <name> --json`) that holds a removal; whether the check was absent on 2026-12-11 is inferred, not proven. greengate#736, merged 2026-12-14; the t42 removal itself was not reproduced.
- [f63 placement signal](f63-placement-signal-supersedes-adr-0016.md): ADR-0024 (`hooks.cluster-placement`) supersedes ADR-0016's "cluster first" for `platform=any` gates only: in a repository with `executor cluster`, such a gate goes to the cluster at `load5 / ncpu` ≥ 0.75 and returns to the laptop below 0.5, holding its last place in between; each hook process decides once and a placed run never moves. `--cluster` and `greengate.rehearse.cluster` still override the load; `platform=x86_64-linux` gates keep their lane and ADR-0013's deferral. `GREENGATE_PLACEMENT_RATIO` (thousandths) stands in for the load in tests. Chosen on purpose: a broken cluster setup (missing kubeconfig path, unpinned image) warns only once the load sends a gate to the cluster; an idle laptop runs it here silently. greengate#734, merged 2026-12-14, unreleased.
- [f69 skipped tests fail in CI](f69-skipped-tests-fail-in-ci-rust-go.md): `ban_terms` refuses a raw Go test skip (`t.Skip(`, `t.Skipf(`, `t.SkipNow(`) and a Rust print-and-return skip in test code; the convention is ADR-0117 (`code.test-skip-in-ci`), helpers in `docs/test-skips.md`. greengate#764, unreleased.
- [f33 release version drift](f33-release-guard-version-drift.md): `scripts/check-release-versions.py` exits 1 when `Cargo.toml` and `greenharness.toml` versions differ; `make lint` and CI's `rust` job run it and its drifted-fixture test. The `## v<version>` CHANGELOG heading stays with the release guard (it does not exist before the release is cut). greengate#747, merged 2026-12-16.
- [f71 bare early return](f71-bare-early-return-skip-unseen.md): a bare early `return` in a Rust or Go test stays with review; `ban_terms` does not refuse it, since it reads blanked text and cannot tell a guard clause from a silent skip. No code change; `docs/test-skips.md` gives the reason beside its "not seen" note. greengate#766, merged 2026-12-19.
- [f72 holds-until clause](f72-spawn-budget-holds-until.md): the `27 -> 29` comment in `crates/greengate/tests/it/spawn_budget.rs` carries a `holds-until:` clause (terms sharing a language share one `git diff -G` prefilter; the budget then returns to 27), in ADR-0020's form; the value stays 29. greengate#772, merged 2026-12-19.
- [f75 Forgejo templates canary](f75-forgejo-templates-canary-run.md): the canary cannot run on this Forgejo: its runners serve `:host` labels only, none named `docker`, so a `runs-on: docker` job waits and no image was run. No code change. greengate#800, merged 2026-12-21.
- [f77 ship lost race](f77-ship-lost-race-merges-green-pr.md): `ship` now asks again, up to 3 merge rounds, on a Forgejo 409/405 "try again later" or a GitHub 405 "Base branch was modified", each pinned and read back (greengate ADR-0030, replacing ADR-0023's one-request rule); a green PR that loses the race merges with no new push. Documented in `docs/ship.md`. greengate#803, merged 2026-12-21.
- [f79 Forgejo templates on this fleet](f79-forgejo-runner-for-templates.md): the templates are exercised host-mode on `ubuntu-latest` with the `container:` block dropped; no `docker` runner is added, since the fleet is host-only by design and the images carry no Node (f78). The published templates keep `runs-on: docker` and `container:`, a path left unexercised here. greengate#808, merged 2026-12-21.
- [f78 Forgejo images and Node 24](f78-forgejo-images-node24.md): none of `golang:latest`, `python:3.12` and `rust:latest` carries Node (layers read with `skopeo` on 2026-12-21), so `checkout` and `cache` would fail with `node: not found` in the 12 go, python and rust jobs. No code change. greengate#802, merged 2026-12-21.
- [f80 sign evidence GATE hint](f80-greengate-ci-gate-unbound-hint.md): the `sign evidence` snippet and its eight template copies start with `: "${GATE:?…}"`, so a copy without `GATE:` stops naming the env var and `ci-main-<family>` instead of `unbound variable`. The test is `#[cfg(unix)]`, since it failed on the Windows runner; the hint under Git Bash is unchecked (f87). greengate#812, merged 2026-12-21.
- [f89 Forgejo canary sign and evidence](f89-forgejo-templates-canary-unreached-steps.md): host-mode on `ubuntu-latest`, with go, python 3.12 and rust installed in user space, every test, `audit`, `sign` and `evidence` job of the three templates runs green; the runner has no `cc`, so rust needs a C compiler in place (a zig `cc` wrapper in the canary). `evidence`'s late-note, refusal and `pre-push-*` skip paths are unexercised (f94). No code change. greengate#830, merged 2026-12-22.

## Handoff

2026-11-21, boundary: greengate 4.12.0 released (PR #498, release #499), with `pre-push-audit-python` reading `uv.lock` when there is no virtualenv. It is installed on this machine and verified on a fresh sre-agent clone: 1 private package skipped, 10 known findings. sre-agent's own findings are its ticket t32, due 2026-11-27. The four tickets below came from that work. Next, in order: f03 (the cache masks an upgrade, the one users hit), then f02 (ADR-0055 on the venv route, due 2026-12-05), then f01, then f04.

2026-11-21: f01 closed first, on the relay's prompt (lazy production export, Next lines; unreleased). f03 is still the one users hit; next, in order: f03, f02, f04, then f05 (the rehearsal tests against the live venv; filed from the inbox). f01 merged as greengate#501 and is not released yet: it ships with the next release.

2026-11-21: f03 closed (unchecked records carry their writer's version; unreleased, ships with f01 in the next release). Next, in order: f02 (ADR-0055 on the venv route, due 2026-12-05), f04, then f05.

2026-11-21: f04 closed on the relay's prompt (`ctx` kept, test `tmp` renamed `scratch_dir`; test-only, nothing to release). Next, in order: f02 (ADR-0055 on the venv route, due 2026-12-05), then f05. f01 and f03 still ship with the next release.

2026-11-21: f05 closed on the relay's prompt (a push snapshot puts its own copies of the borrowed venv's editable `.pth` directories first on `PYTHONPATH`; unreleased, ships with f01 and f03 in the next release). Filed f07 (`uv run` in a `testPushedTree` snapshot runs a `PATH` pytest; numbered f06 at first, renumbered because #505 filed its own f06 meanwhile). Next, in order: f06 (land refuses at once when the hook runs another greengate), f02 (ADR-0055 on the venv route, due 2026-12-05), then f07.

2026-11-22: f06 closed on the relay's prompt (land refuses at once on a hook/land version split; `init` unchanged; unreleased, ships with f01, f03 and f05 in the next release). Next, in order: f02 (ADR-0055 on the venv route, due 2026-12-05), then f07.

2026-11-24: filed f08, f09 and f10 from the inbox. They are four tests that failed the host-slot-admission t11 lands at load 40–150 and pass alone; the branch touched none of them. Next, in order: f02 (due 2026-12-05), f07, then f09, f08 and f10. f09 comes first of the three because its fix (count waits, not seconds) is already clear.

2026-11-26: filed f13 (a land refuses `evidence-missing` right after its own pre-stage stamped the tree; seen twice on 5.2.0) and f14 (`cluster_gates::concurrent_gates_each_get_their_own_job` flaked on release PR #534), from decisions topo-spotter-rename t21. Next, in order: f02 (due 2026-12-05), f13, f07, then f09, f08, f10, f14.

2026-11-28: filed f15 (`slot_run::a_session_moves_its_own_waiting_job_to_the_head` failed once on macOS CI on host-slot-admission t15's phase-1 PR #536, then passed on rerun), from host-slot-admission t15. Also from t15: f16 (`rehearsal::stop_cancels_the_worker_and_removes_its_snapshot` failed once in the phase-2 commit gate's suite at load, a 2 s worker likely finished before `--stop`), and f14 seen again on #542. Next, in order: f02 (due 2026-12-05), f13, f07, then f09, f08, f10, f14, f15, f16.

2026-11-28: filed f17 (Homebrew rust 1.100 shadows the 1.94.1 pin, so clippy fails on `posix_signal.rs`), f18 (`tree_gates` load flakes, names unknown), f19 (the promote off switch's docs, unset and error text), f20 (the heartbeat live row's wait bounds) and f21 (the heartbeat's pilot and tests), from host-slot-admission t15, t20 and t23.

2026-11-28 (later): filed f22 (the `slot_run` promote test flakes on CI, two runs), from the host-slot-admission drive's inbox.

2026-11-28 (wave t25–t31): filed f23 (a `git::probe_tests` flake on release PR #557), f24 (29 private doc-link errors block `cargo doc -D warnings`) and f25 (t30's test-import tidy, from the inbox), from host-slot-admission t25, t31 and t30. Next, in order: f02 (due 2026-12-05), f13, f07, then the flakes f09, f08, f10, f14, f15, f16, f18, f22, f23, then f17, f19, f20, f21, f11, f12, f24, f25.

2026-11-30: filed f26 (bump the vendored greengate `^4.11` in duro-app, duro-design-system and greenrack, due 2026-12-03) and f27 (the marker refusal hint names `relais slots`, which does not exist), from host-slot-admission t15 phase 3. f26 goes first, before f02.

2026-12-04: f34 closed (greengate#611, released in 6.11.0 by #612; the plan is done). Filed its review's carried findings: f35 (count `unknown` outcomes a week after the release, refused lands left out, due 2026-12-11), f36 (an end-to-end lost-note test), f37 (the same-second `since` collision), f38 (more invisible characters in gate names) and f39 (outcome type tidy-ups). Next, in order: f26 (overdue), f02 (due 2026-12-05), f35 (due 2026-12-11), f33 (due 2026-12-16), f13, f07, then f36, f37, f38, f39 and the flakes as listed above.

2026-12-05, drive stop: the drive that began 2026-12-04 closed 42 tickets: f02, f07, f08, f09, f11–f17, f19–f32, f36–f45, f47–f51, f53 and f54 (PRs #614–#666), with f22 closed as f15's duplicate. It filed f40–f54 from the sessions' follow-ups. Everything merged after v6.12.0 is unreleased, including f27's `refused_line_with`; the next greengate release ships it. Held: f10 (linter tests time out under load) and f18 (`tree_gates` load flakes), both not reproduced at load 40–600 and with no failing names on record; each needs the output of a real failing land before a session can act. Waiting on a release: f46 and f52 (relais work that needs a greengate release carrying f27 and f32). Due: f35 on 2026-12-11, f33 on 2026-12-16. Next: cut a greengate release, then drive f46 and f52 with f35 when it falls due.

2026-12-05, drive stop (later): released greengate 6.13.0 (#668, tag v6.13.0, crates.io greenharness-slots 6.13.0), which ships f27's `refused_line_with` and f32's "unrecorded" with the other follow-ups merged since 6.12.0. Then f46 (relais#721, relais raises greenharness-slots to 6.13 and its refusal names no `see:` survey) and f52 (relais#720, relais says "N unrecorded"; a wording change only, it needed no greengate release) closed; both are unreleased in relais. Still held: f10 and f18, which need the output of a real failing land. Due: f35 on 2026-12-11, f33 on 2026-12-16.

2026-12-13: filed f58 from the inbox: `run --stamp <short name>` misses a skipped commit-time twin, so `relais.toml` files name `pre-commit-cargo-test` (decisions ADR-0100 plan).

2026-12-13: f58 closed (greengate#710, merged 2026-12-13; unreleased, ships with the next greengate release). Its follow-up waits on that release, so it is not filed yet: once a release carries the fix, file one ticket per repository (greenbelay, relais, greengate) to move `relais.toml` back from `pre-commit-cargo-test` to `cargo-test`.

2026-12-13: filed f59 (a failed `publish to npm` burns a version: can it recover without one?) and f60 (a read of npm right after publish saw the old version; npm listed 6.15.2 about two minutes after the publish job ended), from relais programme f81 (relais #850; greengate 6.15.2 on npm). Next, in order: f59, then f60.

2026-12-13: f60 closed (greengate#714, merged 2026-12-13; no greengate change: the immediate npm read is the user's `tag-release` skill step 5, outside any repository). Its one follow-up is the step 5 retry wording in `~/.claude/skills/tag-release/SKILL.md`, which no repository versions, so it is out of scope here (below). Nothing else is open on f60.

2026-12-14: f62 closed (greengate#736, merged 2026-12-14; no greengate change: the sweep is the user-global `worktree-sweep` skill, outside any repository, and its claim check is out of scope here (below)). Renumbered the placement ticket f61 to f63: f61 was taken twice on origin/main (`relais programme check` refused it), and f61's npm ticket is the older one. Nothing else is open on f62.

2026-12-14: f63 closed (greengate#734, merged 2026-12-14; unreleased, ships with the next greengate release). Filed f64 (a real hook run at a chosen load, which f63 left untested because it needs a trusted cluster configuration on this machine). Not filed: f63's plan omits the "no `kubectl create`" check in one of its two lists, a wording nit in a done plan. Next: f64.

2026-12-14: f64 closed (greengate#740, merged 2026-12-14; no code change: a real pre-commit hook places a `platform=any` gate as ADR-0024 says, at 0.9, real load, 0.4, 0.3 and holding at 0.6). Nothing to file: the one thing a hook run does not show, a placed gate not moving inside one hook process, stays covered by f63's unit tests. Nothing else is open on f64.

2026-12-16: f33 closed (greengate#747, merged 2026-12-16). Filed f65 (the macOS `load` CI job hung and was cancelled on three attempts of #747, passing on the fourth, and had hung once on 2026-12-14) and f66 (the release guard reads the first `^version = ` line of `Cargo.toml`, the new check reads the `[workspace.package]` key).

2026-12-18: filed f69 (a skipped Rust or Go test passes CI unseen: the named-predicate convention, a decisions ADR, and greengate checks for the raw `t.Skip` and print-and-return forms), from a read of Agent Substrate's `ci-fail-closed.md`.

2026-12-18: filed f70 (a detached `slot run` worker ends on t02's stalled-line rule with a 3600 s ceiling, not at a fixed 1800 s), from host-slot-admission t41.

2026-12-19: f71 closed (greengate#766, merged 2026-12-19; no code change: a bare early `return` stays with review). Nothing filed from its answer, and nothing left open on f71. The order of the open tickets is unchanged.

2026-12-19: f70 closed (greengate#768, merged 2026-12-19; released in 6.22.0): a detached `slot run` worker ends on a stalled line or at 3600 s. Filed f73 from its Resolution (count the detached rows by `end` a week after the release, due 2026-12-26).

2026-12-21: f75 closed (greengate#800, merged 2026-12-21; no code change: the Forgejo fleet's runners serve `:host` labels only, so the canary never started). Filed from its leftovers: f78 (afk, check whether `golang:latest`, `python:3.12` and `rust:latest` carry Node 24) and f79 (grilling, how the templates are exercised on this fleet: a `docker` runner or host-mode templates).

2026-12-21: f78 closed (greengate#802, merged 2026-12-21; no code change: the three template images carry no Node). Filed f82 from its leftovers (afk: give the go, python and rust jobs a Node 24 in the container; f79's host-mode choice keeps it, since the published templates keep `container:`).

2026-12-21: f79 closed (greengate#808, merged 2026-12-21; no code change: the templates are exercised host-mode on `ubuntu-latest`, and no `docker` runner is added to the fleet). Filed f84 from its leftovers (afk: run the host-mode canary of the go, python and rust templates in a scratch repository). The Node-in-container change it held is f82, already filed.

2026-12-23: f97 closed (greengate#846, merged 2026-12-23; unreleased): `land --tag v*` (and `--detach`) refuses a tag off `<remote>/<default>`'s first-parent line, naming the merge commit; `greengate.releaseBranch` overrides, `any` disables. Filed from its leftovers: sugary-cape (afk: the suggested re-tag keeps an annotated tag), fast-ocean (afk: a failed ref lookup in `tag_line` refuses as `Unreadable`, with a test) and sober-newt (afk: a dry run on relais `v0.117.0` names its merge commit, once released).

2026-12-23: grey-tent-outside-load-starves-host-slots-2-and-3 closed (greengate#856, merged 2026-12-23; no code change). Decided-by: agent (ADR-0080): take its recommendation, a floor of 2 holders with a memory guard. Filed exact-plow (afk: build it, with a `git config` off switch), obtuse-zephyr (afk: journal CPU busy share, memory pressure and CPU speed limit in `waits.jsonl`) and tidal-mirror (afk: why `CPU_Speed_Limit` read 51 to 53 on AC power).

2026-12-23: fast-ocean closed (greengate#859, merged 2026-12-23 as `557a6d461`; unreleased): `land --tag v<x>` refuses as `TagLine::Unreadable` when git does not answer the release line's ref lookup (any exit other than 0 or 1, a timeout, or git not running); a missing default ref still passes, and an unanswered `<remote>/HEAD` refuses even when `<remote>/main` reads. Decided-by: agent (ADR-0080). Filed lyric-button (afk: confirm the `hooks (macos-latest)` job on `557a6d461`, which GitHub cancelled before a runner took it and never ran on any push).

2026-12-24: lyric-button closed (greengate#867, merged 2026-12-24 as `f44f5d664`; no code change): `hooks (macos-latest)` passes on `557a6d461` on its rerun (run 51409968479, 1086 integration tests passed, `land_detach` and `TagLine` included); attempt 1 never got a runner. Filed nothing: its one leftover, `greenbelay board --repo greengate --json` outlasting the worktree sweep's 30 s claim check, is greenbelay t104 and greenharness/skills t31, already open (see Out of scope).

2026-12-27: filed ebony-bolt (afk, `ship` reads a macOS job cancelled before a runner took it as red; four hand merges followed such a verdict), from greenharness/skills t08 (skills PR #183).

## Not yet specified

(none)

## Out of scope

- Moving the test helpers of relais, homelab bootstrap and the other repositories to `docs/test-skips.md` (f69's Resolution): that is work in other repositories, gated on the next greengate release carrying f69. Filed per repository then, not from this map.
- Moving the `relais.toml` files of greenbelay, relais and greengate back to `cargo-test`: work in other repositories, gated on a greengate release carrying f58. Filed per repository then, not from this map.
- Adding a `docker` label or a job-container runner to the homelab Forgejo fleet (`kubernetes/homelab/apps/forgejo-runners/`, f75's Resolution): the runner config lives in the homelab repository, outside greengate. f79 decided greengate does not need it (host-mode on `ubuntu-latest`), so no homelab ticket is filed.
- The `tag-release` skill's step 5 (`npm view <pkg>@<version>`) retrying for up to 5 minutes, every 10 s, a timeout meaning "not yet published" (f60's Resolution): the file is `~/.claude/skills/tag-release/SKILL.md`, a user-global file that no repository versions, so no greengate PR can change it. The person makes that one-line edit.
- The `worktree-sweep` skill's "merged and released" verdict ignoring a ticket's live claim (f62's Resolution): the file is `~/.claude/skills/worktree-sweep/` (`SKILL.md`, `sweep.py`), a user-global skill that no repository versions. It now has a live-claim check (its `SKILL.md` was last modified 2026-12-12), so no greengate PR can change it, and no owning-repository ticket exists to file. The t42 removal itself was not reproduced; that is the person's to confirm. Corrected by f93: the skill is versioned in greenharness/skills (`parts/workflow/skills/worktree-sweep/`), where its fixes are filed.
- Step 1d of `merge-when-green` accepting a head behind its base when no path overlaps (f96's Resolution, option (a), the skills half): the file is `parts/gate/skills/merge-when-green/SKILL.md` in greenharness/skills, which versions the user-global skill. Filed there as `t35`, in that repository's follow-ups map, not here.
- The sweep keeping a worktree when `greenbelay board` cannot answer, the board's flag that skips the sibling plan scan, and the audit of past removals after a board timeout (f93's Resolution): work in greenharness/skills (t30, t31, t32) and greenharness/greenbelay (t104), filed in their follow-ups maps, not here.

2026-12-21: filed f74 (afk, own workflows: upload/download-artifact, pages, attest-build-provenance still on Node 20), f75 (afk, Forgejo templates canary on the real runner) and f76 (afk, read the next release run's annotations for a Node 20 warning), leftovers of decisions f311 (greengate#796).

2026-12-21: filed f77 (afk, does `greengate ship` merge a green PR that loses a race with a sibling merge), a leftover of homelab t162.

2026-12-21: f77 closed (greengate#803, merged 2026-12-21). Filed from its leftovers: f83 (renumbered from f80, which f346's fold also took; afk, does `ship`'s opening read wait for a Forgejo PR still being re-tested).

2026-12-22: filed f85 (afk, `ship` requests a Forgejo merge while the required `CI green` aggregate is still pending, and counts 30 checks of 46), from homelab's agents-many-nodes Handoff (homelab PR 2402).

2026-12-22: f81 closed (greengate#815, merged 2026-12-21; docs only: the full workspace run on `3c8e0e7d2` failed 6 `slot_run::` tests at load ~350, all passing alone at 35/35; nothing points at f346's marked-block change). Filed f86 from its leftovers (afk: reproduce the six under induced load and give each a verdict, flake of f08/f09/f15's kind or a slot-queue defect).
2026-12-22: f80 closed (greengate#812, merged 2026-12-21; the `sign evidence` GATE hint, no further code change). Filed f87 from its leftovers (afk: check whether the GATE hint prints under a Windows runner's Git Bash, and un-gate the test if it does; the test is `#[cfg(unix)]` since it failed on Windows CI).
2026-12-22: f84 closed (greengate#823, merged 2026-12-22; no code change: the host-mode canary is red on this fleet, its Node install step cannot write `/usr/local` and each test job lacks its toolchain). Filed f88 (afk: `gofmt -l` in the go templates passes when `gofmt` is missing, a false green) and f89 (afk: run the canary's unreached `sign` and `evidence` jobs, with toolchains in user space), from its leftovers. The Forgejo client certificate's expiry stays held in homelab t182, so nothing is filed here.

2026-12-22: f85 closed (greengate#822, merged 2026-12-22; `ship` reads every page of a Forgejo head's statuses and waits while any is pending; a required context that posted on no page stays invisible, see f90). Filed f90 from its leftovers (afk: `ship` reads the branch protection's `status_check_contexts` and treats an absent required context as pending). Filed f91 from its leftovers (afk: run the full `cargo test -p greengate-runtime -p greengate` on the merged tree, and check `ship` against a real Forgejo head with more than 50 contexts).

2026-12-22: f89 closed (greengate#830, merged 2026-12-22; no code change: host-mode, with go, python 3.12 and rust in user space, every test, `audit`, `sign` and `evidence` job of the three Forgejo templates runs green; the runner has no `cc`, so the rust jobs needed a zig `cc` wrapper). Filed f94 from its leftovers (afk: exercise the `evidence` paths the canary skipped: a late note, a missing or wrongly signed `ci@main` note, and a test skipped by a `pre-push-*` note).

2026-12-22: f88 closed (greengate#829, merged 2026-12-22; `gofmt -l` keeps its exit status in both go templates, so a missing or failing `gofmt` fails the format step). Filed f92 from its leftovers (task: run the format step on a real Forgejo runner without Go and confirm it goes red with 127) and f93 (research: `greenbelay board --repo greengate --json` exceeded 30 s in the worktree sweep's claim check, so the sweep ran without it).

2026-12-23: f91 held: the full packages ran on origin/main 211076035, 2309 passed, 3 failed and 10 ignored, and all 34 `ship::` tests passed. The real-head check waits for the renewed Forgejo client certificate (homelab t182, `hitl`). Filed f95 from its leftovers (afk: a detached `slot run` worker passes `GREENGATE_SLOT_DETACHED` to its command, which fails 3 `slot_run::` tests under `--detach`).

2026-12-23: f93 closed (greengate#834, merged 2026-12-22; no code change: `greenbelay board` spends most of its 50 to 64 s scanning sibling repositories for plans, and the sweep treats an unreadable board as "no claims"). Its leftovers lie in other repositories and are filed there: greenharness/skills t30 (an unreadable board keeps the worktree), t31 (the sweep passes the board's no-siblings flag) and t32 (were claimed worktrees removed after a board timeout), and greenharness/greenbelay t104 (a `board` flag that skips the sibling scan). Out of scope gains that line, and f62's line is corrected: the sweep skill is versioned in greenharness/skills.

2026-12-26: sober-newt closed (greengate#880, merged 2026-12-25 as `06bfda5`): on greengate 6.25.2, `greengate land --dry-run --tag v0.117.0` refuses relais `v0.117.0` on branch commit `01a8b3b92` and names merge `2e2b46728` (relais PR #1280), as its Resolution records. Filed daily-grape (afk: run `greengate agents-md` in a task worktree and land the regenerated AGENTS.md and CLAUDE.md, since greengate's commit warned that AGENTS.md is behind what 6.25.2 generates).

2026-12-23: f95 closed (greengate#840, merged 2026-12-23; `spawn` removes `GREENGATE_SLOT_DETACHED` from the command's environment and the worker keeps it, so a nested `slot run` waits to its own `--wait`). One behaviour change, accepted as decided-by: agent (ADR-0080): a `slot run` inside a detached command follows the 570 s foreground cap, so `--wait` above 570 exits 2 there. No leftovers, so nothing is filed from it.
2026-12-23: f96 closed (greengate#843, merged 2026-12-23; docs only: 1550 merged PRs in two weeks, 478 rebase rounds, 274 of them with no path overlap, so option (a) is kept and (b) and (c) are dropped). Filed f98 from its leftovers (afk: `greengate land` accepts a head behind its base when a trial merge is clean and no path overlaps, with a replacing record for ADR-0029's refusal). The skills half of the same option is out of scope here: it is filed as `t35` in greenharness/skills.
2026-12-23: f98 closed (greengate#849, merged 2026-12-23; `land` accepts a head behind its base when the trial merge is clean and no path changed on both sides, ADR-0031 replacing ADR-0029's refusal for that case). Filed "Release greengate after t35 and count behind-base merges" (sage-coyote, afk: hold the release until `t35` closes, then cut it and count the behind-base red runs two weeks later) and "Assert the rebase-first headline in the behind refusal test" (eager-marsh, afk, low).
2026-12-24: filed sudden-cellar (afk, `ship` checks whether the base branch already contains the head after a cut or 405 merge), from homelab exotic-star.

2026-12-24: exact-plow-admit-a-second-host-slot-at-a-floor-of-2-with-a closed (greengate#870, merged 2026-12-24; unreleased): the second host slot floor with its memory guard and the `greengate.hostSecondSlot 0` switch, decided-by: agent (ADR-0080), taking grey-tent's option 1. Filed from its leftovers: curly-hound (afk, relais takes the new `greenharness-slots` API so its queue and `relais slots` apply the floor; it lands before the release, since the API breaks relais's build without `--locked`), stocky-thorn (afk, cut the next greengate release once curly-hound has landed; blocked by curly-hound), and dandy-creek (afk, the one-week measurement against the rollback trigger; blocked by stocky-thorn, due a week after the release).

2026-12-26: f73 closed (greengate#888, merged 2026-12-26; docs only): 85 detached waits ended `stalled` in the week after 6.22.0, none at the 3600 s bound, 71 followed by a same-session rerun; the window should be 900 s. Filed slow-wool (afk, raise the stall window to 900 s) and crafty-gorge (afk, recount a week after install; blocked by slow-wool).
2026-12-28: filed lacy-ledge (afk, an orphaned envtest `etcd` left running since 2026-12-26 by a test in a `greengate-push` snapshot), from homelab native-puma.
