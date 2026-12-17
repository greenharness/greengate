# `greengate commit`

```sh
greengate commit <path>… -m <subject> [-m <body>]… [--trailer <line>] [--json]
```

Stages the named paths, commits exactly them, and proves HEAD moved. The
caller names the paths and writes the message; the verb never picks either.

- Refuses no paths, a pattern, an unknown path, and a directory that holds
  untracked files (it would sweep them in): name the files.
- Prints `git status --short` of the named paths before staging.
- Checks the subject before staging: a conventional prefix, no emoji (the
  commit-msg hook adds it), at most 50 characters (`greengate.commit.subjectMax`
  may lower it).
- `--trailer` adds its line only when the `origin` owner is listed in the
  multi-valued `greengate.commit.ownOwners`; otherwise it says it was not added.
- Other staged paths stay out of the commit.
- Prints the new sha and `--stat`; `--json` prints one object.

Exit codes: 0 committed, 10 refused before staging, 11 git (a hook) rejected
the commit, 12 git reported success and HEAD did not advance, 1 environment,
2 usage.
