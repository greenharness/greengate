+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# A land's snapshot installs JS dependencies no owed gate needs

## Question

On 2026-12-16, two `greengate land` runs of branches in one large yarn
(v1) monorepo were each owed a single push gate, `pre-push-audit-rust`. The
JavaScript test gate was skipped there through `hook.skip`. Each run still
prepared its snapshot with `yarn install --frozen-lockfile` in the root
("yarn snapshots always install"). In that repository the install writes 7
to 10 GB of `node_modules`. Both runs waited about 14 minutes for a host
slot, got one at about the same moment, and both installs failed in yarn's
shared cache (`~/.cache/yarn/v6`): `ENOENT … .yarn-tarball.tgz`, and "the
file appears to be corrupt" on another package. Nothing was pushed. The host
had 27 GB free at the time, so two such installs at once leave less room
than a 20 GiB free-space floor needs.

1. Should the snapshot prepare skip the dependency install when no owed
   gate reads the language's dependencies? Here `audit-rust` reads
   `Cargo.lock` and never `node_modules`.
2. When two prepares do install, how do they keep off each other's cache
   entries: a per-cache lock, a per-snapshot cache folder, or `--mutex`?
3. Does the prepare check free disk against the install size before it
   starts, so a land cannot push the host under its floor?

## Look at

- The snapshot prepare: the "yarn snapshots always install" branch and the
  per-language prepare it sits beside.
- [t28](../host-slot-admission/t28-rehearsal-bootstrap-queued.md) and
  [t30](../host-slot-admission/t30-build-snapshot-prepare-slot.md): the
  prepare takes a heavy host slot. A slot each does not keep two installs
  off the same cache.
- yarn v1's `--mutex file:<path>` and `--cache-folder`.

## Answer looks like

- A land owed only gates that read no JavaScript dependencies prepares its
  snapshot without `yarn install`, and a test pins it.
- Two concurrent prepares that do install no longer fail on the shared
  cache, shown by a test that runs two at once.
- The ticket says whether a disk check before the install was added, and
  why or why not.

## Resolution
