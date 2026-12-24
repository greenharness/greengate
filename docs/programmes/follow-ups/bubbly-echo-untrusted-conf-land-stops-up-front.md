+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# untrusted conf land stops up front

## Question

An untrusted greengate.conf (a PR that edits it, before the person trusts) silently runs the repo in maintenance mode: relais#1310 ran the full cargo-test at load 178 for a 2-line conf change in an rnd repo. land could stop up front: "conf not trusted: run greengate trust in <worktree>, then land", naming the worktree path

## Look at

The code paths the text above names.

## Answer looks like

A merged change that resolves what the text above describes, with a test or a measurement showing it.

## Resolution
