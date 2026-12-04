+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# An evidence-missing refusal after a passed pre-stage names both versions

## Question

f13 found why a land refused `evidence-missing` right after its own pre-stage
stamped the tree: a built-in gate's token seals the binary's version
(`gate_identity::builtin_token`), and the pre-stage ran under 5.1.1 while the
pre-push hook judged under 5.2.0. The refusal said nothing of that. Two parts:

1. When the hook refuses `evidence-missing` for a gate whose note holds a
   `pass` line under another version's token, say so on stderr: the stamp's
   version, the hook's version, and the command that re-runs the gate under
   the hook's version. Keep the existing exit code.
2. Find how the f06 guard (`land_hook::split`) missed a 5.1.1 / 5.2.0 split
   between land and the hook, and fix it or record why it cannot see that
   case.

## Look at

- `docs/programmes/follow-ups/f13-land-refuses-its-own-stamp.md`, its
  Resolution (the evidence and the two tokens).
- `gate_identity::builtin_token` and the hook's `evidence-missing` refusal in
  `crates/greengate-runtime`.
- `land_hook::split` and f06's Resolution
  (`docs/programmes/follow-ups/f06-*.md`).

## Answer looks like

- A merged PR whose test makes the hook refuse a tree stamped under another
  version and asserts both versions and the re-run command on stderr, exit
  code unchanged.
- For part 2: the case the guard missed, named, with a test that the guard now
  fires on it; or the reason it cannot, written in the Resolution.

## Resolution

gist: land re-asks the hook's version after the pre-stage, always probing; the hook's evidence-missing names the stamp's version, its own and the re-run.

- **How the f06 guard missed f13.** It asks once, before the pre-stage. The
  sighted tree's note (`c9c74730`) dates the first `pre-push-cargo-test` pass
  at 1795724409 after 2072896 ms: the pre-stage ran from about 20:45:36 to
  21:20:09 (+0100) on 2026-11-26, and v5.2.0 was published at 21:18:13. This
  machine's greengate is Homebrew's (`/usr/local/bin/amont`, baked into the
  shim, is a symlink into `Cellar/greengate/<version>`), so the upgrade
  replaced the hook's binary inside the pre-stage: before it, the hook was
  5.1.1 and there was no split. A second blind spot would have hidden it from
  a later check too: `split` skipped the `--version` probe when the hook's
  binary and land's were the same file after `canonicalize`, which a binary
  replaced in place (or a re-pointed link) still is.
- **Fixed.** `split` always asks (`split_with`, unit test
  `land_hook_asks_the_version_even_of_lands_own_path`, which fails on the old
  shortcut), and land asks again after `rehearse --wait` passes, refusing
  with `the pre-push hook's greengate changed during the pre-stage, from <L>
  to <H>; nothing was pushed`, `<hook binary> land` first. Test:
  `land::land_refuses_when_the_hooks_greengate_changes_during_the_prestage`
  (the gate itself replaces the baked binary; nothing is pushed). A probe
  that fails is still no split (f06's rule).
- **The hook names the split.** Land sets `GREENGATE_LAND_VERSION` on its
  push (a separate variable: `GREENGATE_LAND`'s parse takes exactly two
  fields, so an older hook would refuse a third); the hook reads it once and
  removes it. On `evidence-missing`, an owed built-in gate whose tree note
  holds a `pass` run and a token of that gate that is not the hook's own is
  listed under `these passed under greengate <V>` (or `a different greengate
  version (not recorded)` from an older land), with `this hook is greengate
  <H>` and the `land` to run under the hook's binary, last. Sentinel and
  exit code unchanged. Tests:
  `push_gates::an_evidence_missing_refusal_names_the_version_the_stamp_passed_under`,
  `push_gates::an_older_lands_refusal_says_the_version_was_not_recorded`,
  `push_gates::a_gate_the_hook_runs_does_not_see_lands_version`;
  `builtin_token_for` reproduces f13's two tokens.
- Left: the race between land's re-check and the hook's own run; the hook's
  lines name it when it happens.
- Plan: docs/plans/2026-12-04-evidence-missing-names-version-split.md.
