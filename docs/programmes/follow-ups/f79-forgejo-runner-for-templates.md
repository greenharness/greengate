+++
type = "grilling"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# How greengate's Forgejo templates get exercised on this fleet

## Question

f75 (greengate#800) could not run the Forgejo templates. The homelab Forgejo runners (`kubernetes/homelab/apps/forgejo-runners/config-*.yaml`) register only `:host` labels (`ubuntu-latest`, `homelab`, `homelab-ci`, `live-eval`, per-repository names), and `scaledjob-standard.yaml` says "No docker daemon, no DinD, no job container". The templates use `runs-on: docker` with a `container:` image, so a job waits forever. How should the templates be exercised: give the fleet a `docker`-backed runner for a canary, or make the templates host-mode on `ubuntu-latest` (which drops the container image from what runs)? Which of the two, and does the choice depend on f78's answer about Node 24 in the images?

## Look at

- f75's Resolution and the homelab runner configs it names.
- f78: whether the three images carry Node 24. If none does, host-mode is the only path that runs `checkout` v7.0.1 without a Node-bearing image, and the question narrows.
- The templates' `runs-on` and `container:` lines in `templates/ci/forgejo/*.yaml`.

## Answer looks like

One option chosen with its reason, recorded as `decided-by: agent (ADR-0080)`, or a split: the runner work named as a homelab ticket for that repository, and the template change named as an afk ticket here. Going to the homelab runners is a change in another repository, so it is filed there, not decided here.

## Resolution

gist: no `docker` runner for the fleet; exercise the Forgejo templates host-mode on `ubuntu-latest` with the `container:` block dropped, as a canary filed as a greengate ticket.

- Chosen: host-mode on `ubuntu-latest`. The fleet's runners are host-only by design (`scaledjob-standard.yaml`: "No docker daemon, no DinD, no job container"); a `docker` label would need a daemon or DinD, a security and capacity change in the homelab repository that nothing here requires.
- It does depend on f78, and f78 settles it: none of `golang:latest`, `python:3.12` and `rust:latest` carries Node, so even on a docker runner `checkout` v7.0.1 would fail with `node: not found` until the templates install Node. Host-mode sidesteps that, since the runner supplies Node for actions.
- What the canary shows and does not: it exercises the workflow steps, the action pins and the commands on the host's toolchains. It does not run the published container images; the published templates keep `runs-on: docker` and `container:` for users with a docker runner, and that path stays unexercised here.
- No homelab ticket: no runner change is asked.
- Follow-up (file): an afk greengate ticket to run a canary of `templates/ci/forgejo/{go,python,rust}.yaml` on this Forgejo with `runs-on: ubuntu-latest` and the `container:` block removed (a scratch private repository, deleted after), recording each job's conclusion and the checkout and cache step results, and noting which host toolchains (go, python 3.12, rust) are missing. Separately, the f78 template change (Node before `checkout` in the container jobs) is still the template owner's ticket.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f79-forgejo-runner-for-templates.md
