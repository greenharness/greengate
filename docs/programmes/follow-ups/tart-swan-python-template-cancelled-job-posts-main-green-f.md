+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Python template: cancelled job posts main green, failed mode posts no status

## Question



greengate's Python template (and any sibling with the same step) posts `main green` for a cancelled job, because the `main-tests` POST overrides a green report only on `failure`; and a failed `mode` on main posts no status. rnd-ci-rollout t06 fixed both in stealth-fetch and trade-agents (the join job posts `always()`) and the cancelled case in sre-agent. Fix the templates the same way. Source: decisions docs/programmes/rnd-ci-rollout/t06-migrate-python-forgejo.md.
