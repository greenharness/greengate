---
status: done
branch: prog/follow-ups/f97-land-tag-refuses-off-default-line
repos: [greengate]
ticket: greengate:follow-ups/f97-land-tag-refuses-off-default-line
---
# land --tag refuses a v tag off the default line

## Goal

A `v*` tag on a PR branch commit (relais v0.117.0 incident) is refused by `greengate land --tag` and `--detach --tag`, naming the merge commit to tag; a tag on the merge commit or a direct push passes; `greengate.releaseBranch` overrides.

## Steps

1. `land_base::tag_line` reads `git log --first-parent` of `<remote>/<line>` from local refs; `land::refuse_off_line` runs inside `resolve_tag` (so the dry run and the detached worker share it).
2. Existing tag tests set the override; new tests cover refusal, merge commit, direct push, override.
3. Document in `docs/configuration.md`, `agents_md.rs`, CHANGELOG.

## Verification

`cargo test -p greengate --test it -- land_detach push_gates::land_tag`: refusal naming the merge commit (foreground and `--detach`), merge-commit and direct-push lands, `any` override and an unknown `releaseBranch` all pass; clippy clean.
