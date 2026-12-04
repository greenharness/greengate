+++
type = "task"
mode = "afk"
status = "open"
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
