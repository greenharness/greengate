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

Should the release's post-release check retry the registry read for a bounded time before it fails? If yes, what bound, and what does it read?

## Look at

- `.github/workflows/release.yaml`: the step after `publish to npm` that reads `npm view @greenharness/greengate version`, if there is one.
- Run 48784064710: the time `publish to npm` ended against the time npm listed 6.15.2.

## Answer looks like

A merged PR in which the post-release npm read retries for a bounded time (the bound stated in the Resolution) and fails once that bound passes. The Resolution names the bound and shows a run where the read passed after a delay.
