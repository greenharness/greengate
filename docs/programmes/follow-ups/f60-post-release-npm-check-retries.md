+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# A post-release npm check must retry the registry

## Question

On the v6.15.2 release (run 48784064710, tag v6.15.2) every job finished `success`, `publish to npm` included, but npm listed `6.15.2` only about two minutes after the publish job ended. A post-release check that reads the registry right away sees the old version and reports a failure that is not one.

Which check read the registry right after the release, and should it retry for a bounded time before it fails? The greengate workflow has no `npm view` step of its own; `scripts/publish-npm.sh` already reads the registry with retries (`views`, `sleep` 10 s). Find where the immediate read ran (the `tag-release` skill, or a manual step of the relais f81 session), and decide the bound.

## Look at

- `scripts/publish-npm.sh`: its registry read runs only after a failed publish and lasts about 30 s (4 reads, 10 s apart), so it does not cover a read right after a successful release.
- The `tag-release` skill: its post-release verification step, if it reads npm.
- Run 48784064710: the time `publish to npm` ended against the time npm listed 6.15.2.

## Answer looks like

A Resolution that names where the immediate read ran and the bound it needs. If a change is needed, a merged PR in which that read retries for the stated bound and fails once it passes. 