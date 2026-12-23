- `greengate ship` waits up to 300 s for a Forgejo merge instead of hanging up
  after 25 s, which made Forgejo abort the merge and could leave the pull
  request answering 405. Give the call a 600 s timeout whatever `--wait` is. On
  Forgejo, checks that turn green after about 240 s now end exit 75 with the
  `rerun:` command, which merges at once.
