+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A merge to main no longer cancels the run a release waits on

## Question

A release waits for main's CI run on the commit it tags. But `ci.yaml` cancels the run in progress whenever a newer commit lands on main (`concurrency: ci-${{ github.ref }}`, `cancel-in-progress: true`, at about line 39), so a merge in between drops the run the release is waiting on. v6.12.0 needed four reruns of main CI on 8e181576 before it could publish (f11).

How should the CI concurrency change so that the run a release waits on is never cancelled? Candidates:

- don't cancel on `refs/heads/main`, so `cancel-in-progress` applies only to PR refs;
- put the commit's sha in the group for main;
- have the release run its own checks.

PRs should keep cancelling superseded runs.

## Look at

- `.github/workflows/ci.yaml`: the `concurrency` block and the `platform` step, which runs macOS and Windows only on main.
- The release workflow, and how it waits on main CI for the tagged commit.
- f11's Resolution: the v6.12.0 reruns.

## Answer looks like

A merged PR in which a merge to main during a release no longer cancels the run that release waits on, while a newer push to a PR still cancels that PR's older run. Prove it from a pair of runs, or from the workflow's documented semantics.

## Resolution

gist: main's CI group carries the commit sha and does not cancel; PR refs still cancel their superseded run.

`ci.yaml`: `group: ci-${{ github.ref }}` plus `-<sha>` on `refs/heads/main`, and `cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}`. Not-cancelling alone is not enough: a group holds one running and one pending run and drops older pending ones, so the sha in the group is what keeps every main run. The release keeps waiting on main's run for its commit (`ci-release-gates.sh --wait`) and no longer needs a rerun. Semantics: a main push gives group `ci-refs/heads/main-<sha>`, unique, never cancelled; a PR push gives `ci-refs/pull/N/merge` with cancel true.
