+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `land --tag` refuses a v tag off the default branch's first-parent line

## Question

On 2026-12-23 relais v0.117.0 was tagged on the release PR's branch commit (`01a8b3b92`) instead of the PR's merge commit on main, and pushed with `amont land --tag v0.117.0` (greengate 6.24.0), which ran its release audits and let it through. relais's Release workflow then looked for push-to-main CI runs of the tagged commit, found none, failed after 40 minutes and published nothing. A tag cannot be moved, so v0.117.1 had to be cut.

Should `greengate land --tag <name>` (and its detached form) refuse a `v*` tag whose commit is not on `origin/<default>`'s first-parent history, naming the commit to tag instead: the merge on the default branch whose second parent is the tagged commit, when there is one? Repositories that release from another branch need a documented override.

## Look at

- `resolve_tag` and the `--tag` path in `crates/greengate-runtime/src/land.rs`, and the release audits it runs for a `v*` tag on the snapshot of the tagged commit.
- The tag-land paragraph in `docs/configuration.md` and the `agents_md.rs` text that names the release audits.
- The relais incident above: tag `v0.117.0` on `01a8b3b92`, whose merge commit on main was the commit to tag.
- `crates/greengate/tests/it/land_detach.rs`, for the detached form.

## Answer looks like

A merged change with tests: a tag on a merged PR's branch commit is refused with the merge commit's sha, a tag on the merge commit passes, and a tag on a commit pushed straight to the default branch passes. The override is documented in `docs/configuration.md`.

## Done when

`greengate land --tag v<x>` and `greengate land --detach --tag v<x>` refuse a tag off `origin/<default>`'s first-parent line, name the merge commit to tag when there is one, and accept the override for a repository that releases from another branch.

## Resolution

gist: `land --tag v*` (and `--detach`) refuses a tag off `<remote>/<default>`'s first-parent line, naming the merge commit; `greengate.releaseBranch` overrides (`any` disables). Documented in `docs/configuration.md`.

The question's answer is yes. A tag on a commit with no merge naming it as second parent is refused without a sha. The check reads local refs only (no fetch), so a new merge needs `git fetch` first; with no remote ref to judge by the tag passes.
