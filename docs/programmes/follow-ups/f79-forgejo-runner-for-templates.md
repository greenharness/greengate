+++
type = "grilling"
mode = "afk"
status = "open"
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
