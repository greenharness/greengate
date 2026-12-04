---
status: done
branch: prog/follow-ups/f40-evidence-missing-names-version-split
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f40-evidence-missing-names-version-split
plan-id: p-01M91ERHV0EF2B5SN3QYR2M877
---
# f40: an evidence-missing refusal names the version split

## Review panel

👉 **Decide:** none — approve if re-asking the hook's version after the pre-stage, and naming the split at the hook, close f13's silent refusal.
📍 greengate · 2 phases · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet); codex: not run (ticket session).
**Changed by review:** detection rule and env lifecycle stated; `split_with` unit test for the same-path case; one wrapped hook block, command last.
**Verdicts:** round 2 unix approve, three approve-with-changes (low); 6 carried; words 883 → 1161 (×1.31, mostly high findings); remove 0, merge 0.
📄 Full reviews: [2026-12-04-evidence-missing-names-version-split.reviews.md](2026-12-04-evidence-missing-names-version-split.reviews.md)

## Picture

```
land 5.1.1     pre-stage (35 min)          push
  split()?  -> cargo-test pass @5.1.1  -> hook runs 5.2.0
  hook 5.1.1   brew upgrade to 5.2.0      no token @5.2.0
  no split                                "evidence-missing"
after: split() again here ---------^      hook names both
```

The guard asked once, before the binary changed; land asks again after the
pre-stage, and the hook names both versions when the race still slips by.

## Goal

When a land's push is refused `evidence-missing` because the stamp was sealed
under another greengate version, the refusal says so: the stamp's version,
the hook's version, and the command that re-runs the gate under the hook's
version, with the exit code unchanged. And land itself catches a hook binary
that changed during its pre-stage, the case the f06 guard missed in f13.

## Non-goals

- Recording a stamp's version in the note: an older binary's stamps would
  still carry none, and the land-side check catches the land case first.
- Changing land's own `Next` lines for `evidence-missing`.
- A bare `git push` refusal (`push_refusal`): only land's push is in scope.
- Closing the race between the post-pre-stage check and the hook's run: the
  hook's own lines (Phase 2) name it when it happens.
- Refusing on a failed `--version` probe, even mid Homebrew swap: a probe
  that fails is never a new way to refuse (f06); the hook's lines are the net.

## Code review

- greengate: backend, lang:rust (unix, tui left out: one refusal reason and a few stderr lines added to existing refusals, no new command)

## Behaviour

How the guard missed f13, from the sighted tree's own notes (`c9c74730`): the
first `pre-push-cargo-test` pass ended at 1795724409 after 2072896 ms, so the
pre-stage ran from about 20:45:36 to 21:20:09 (+0100) on 2026-11-26. v5.2.0
was published at 21:18:13 (+0100). greengate is installed here through
Homebrew (`/usr/local/bin/amont` and `/usr/local/bin/greengate` are symlinks
into `Cellar/greengate/<version>`, which an upgrade swaps). The guard asks
once, before the pre-stage, when the hook's binary was still 5.1.1; the
upgrade landed during the 35-minute pre-stage; the hook then ran 5.2.0.

A second blind spot makes a later check miss the same shape: `split` skips
the `--version` probe when the hook's binary and land's own are the same
file after `canonicalize`. A binary replaced at the same path (or a symlink
re-pointed, when `current_exe` is the link) reads as the same file, so its
new version is never asked.

After the change:

- `split()` becomes a wrapper over `split_with(hook_bin, me, probe)` and
  always asks the hook's binary `--version` (5-second bound): the same-file
  shortcut is removed, so a binary replaced at the same path, or a
  re-pointed symlink, is asked. A same-version answer, or a probe that fails
  (no binary, timeout, unparsable output), is no split, as before.
- Land asks `split()` again in `prestage`, after `rehearse --wait` exits 0
  and before it returns `Ready`, so before `push()`. A split there refuses on
  land's existing refused path with one reason line, `the pre-push hook's
  greengate changed during the pre-stage, from <L> to <H>; the stamps just
  made would not count there; nothing was pushed`, and the Next lines, the
  one to run first: `<hook bin> land [--tag <t>]` (the hook's version runs
  the pre-stage and judges the push), then `greengate land [--tag <t>]`. No
  `init`: the upgrade was deliberate. The arguments come from `again_for`;
  the path is shell-quoted (`shell_word`) and alone on its line.
- Land sets `GREENGATE_LAND_VERSION` to its own version on the push child
  `Command` only (`push()`), overwriting any inherited value. The hook reads
  it once and removes it, as `land_env()` does for `GREENGATE_LAND`, so a
  gate's own fixture pushes do not inherit it; it is read only when
  `GREENGATE_LAND` parses, and an empty or non-version value reads as not
  recorded. It changes wording only, never a verdict. `GREENGATE_LAND` is
  not extended: `LandEnv::parse` takes exactly two fields, so an older hook
  would read a third as malformed and refuse, which is exactly the split.
- The hook, in `land_refusal`'s evidence-missing branch: a missing gate is
  stale when it is a built-in (not declared in the manifest's externals) and
  a pushed tip's tree note holds a `run … <gate> pass` line and a token
  whose base is that gate but differs from the hook's own token. Any such
  token counts; `builtin_token_for(gate, <land's version>)` only names it,
  and a hash that fails reads as not recorded. After the gate-name lines,
  once, whatever the number of stale gates:

  ```
  greengate: these passed under greengate <V>, this hook is <H>:
         <stale gate names, through wrap_names>
      a built-in gate's stamp counts only under the version that ran it;
      re-run them under this hook's version:
          <hook exe> land [--tag <t>]
  ```

  `<V>` is land's version when its token matches, else `a different version
  (not recorded)`: never a version that was not read. Every line but the
  command fits 80 columns; the path is shell-quoted. The sentinel stays the
  first line and land matches it with `contains`, so the exit code and
  land's classification are unchanged.

## Phases

- [x] Phase 1 — land re-checks after the pre-stage (in `prestage`, after `rehearse --wait` exits 0, before `push()`), and `split` always probes through `split_with`: `crates/greengate-runtime/src/land.rs`, `crates/greengate-runtime/src/land_hook.rs`; the f13-shape test in `crates/greengate/tests/it/land.rs`.
- [x] Phase 2 — the hook names the split: `gate_identity::builtin_token_for` in `crates/greengate-runtime/src/gate_identity.rs`, the env var in `crates/greengate-runtime/src/rehearsal.rs` and `crates/greengate-runtime/src/land.rs`, the lines in `crates/greengate-runtime/src/dispatch.rs` and `crates/greengate-runtime/src/land_hook.rs`; the tests in `crates/greengate/tests/it/push_gates.rs`; a fragment under `changes/`; the Resolution in `docs/programmes/follow-ups/f40-evidence-missing-names-version-split.md`.

## Verification

- Unit: `builtin_token_for("pre-push-cargo-test", v)` equals f13's recipe: `1a412c1f905ca181` for 5.1.1, `2653670353ffc0f5` for 5.2.0. Actual: equal (`land_hook_seals_another_version_as_f13_measured`).
- Unit: `split_with` with `hook_bin == me` and a probe answering another version reports a split (it fails on the old shortcut); a failing probe reports none. Actual: passes (`land_hook_asks_the_version_even_of_lands_own_path`); with the shortcut, `hook_bin == me` returned before the probe.
- Unit: `land_refusal` with stale gates: the new lines follow the names, the sentinel stays first, every line but the command fits 80 columns, no ESC byte (the line-set test in `dispatch.rs`). Actual: passes; `stale_in`'s cases (named, not recorded, own token, no pass, other gate, failed seal) pass too.
- Integration, hook: a tree stamped with a built-in gate's token sealed under `0.0.1` plus a `run … pass` line; a push with `GREENGATE_LAND` and `GREENGATE_LAND_VERSION=0.0.1` is refused with the same exit as before, and stderr holds `evidence-missing`, `greengate 0.0.1`, the hook's version and the `land` re-run line. The same push with `GREENGATE_LAND_VERSION` unset says `a different version (not recorded)`. Actual: both pass, same exit as the push without the variable; the wording shipped is `a different greengate version (not recorded)`.
- Integration, land (unix only): a scratch copy of greengate baked into the pre-push shim; the gate's own command replaces that file with a script answering `greengate 0.0.1`; land refuses after the pre-stage, stderr holds `changed during the pre-stage` and both versions, and the remote ref is unchanged (`git ls-remote`). Actual: passes, checked with `git rev-parse` in the bare remote, as f06's test does; the sentence is printed only by the new re-check.
- A gate command run by the hook does not see `GREENGATE_LAND_VERSION`. Actual: the inline gate wrote `unset`.
- `cargo clippy -p greengate-runtime --all-targets -- -D warnings`: exit 0. Actual: exit 0 with `-p greengate` too; `cargo fmt --check` clean. After the review fixes: `cargo test -p greengate-runtime --lib` 993 passed; `cargo test -p greengate --test it -- push_gates:: land::` 61 passed, f06's test among them.
- The refusal text is the field signal; no new metric.

## Decision log

- 2026-12-04 — the f13 cause is the timing (a Homebrew upgrade inside a 35-minute pre-stage), read from the note's run lines and the release time; the same-file shortcut is a second blind spot, fixed with it. `main.rs` primes `land_version()` beside `land_env()` (not named in the phases).
- 2026-12-04 — the hook block ships as `these passed under greengate <V>:`, the names, then `this hook is greengate <H>, …` on its own lines, so the first line fits 80 columns with `a different greengate version (not recorded)`.
- 2026-12-04 — f06's own `next()` now shell-quotes both binaries' paths through `shell_word`, as the new lines do: a path with a space copied unquoted did not run.
- 2026-12-04 — land's version rides on `Ctx::land_version` beside `Ctx::land` (implementation review), read and removed in `main`; a gate whose own token is on the tree is never named stale.

## Outcome

Land refuses a hook binary that changed during its pre-stage, naming both versions and the hook's land first; `split` always asks. The hook's `evidence-missing` names the stamp's version (or not recorded), its own and the re-run, sentinel and exit unchanged.

## Implementation review

- implementation-review (opus): round 1 approve-with-changes (76k, 63 s), blocking `land_version` via a static fixed onto `Ctx`; 3 lows fixed or logged; Delta approve (45k, 47 s).
- backend (sonnet): round 1 approve-with-changes (41k, 35 s), own-token skip fixed; deliberate: the `missing("cargo")` guard, since these tests run under cargo; Delta approve (17k, 7 s).
- lang:rust (sonnet): round 1 approve-with-changes (52k, 23 s), 4 lows fixed; deliberate: `to_string_lossy` paths, as the module already spells hook paths; Delta approve (17k, 8 s).

<!-- panel: repos=greengate reviewers=backend,lang:rust,tui,unix body-sha=1bd96f53ab4c -->
