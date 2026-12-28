+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Orphaned envtest etcd from a push snapshot

## Question

From homelab agents-many-nodes native-puma (closed 2026-12-28, homelab PR 2673),
filed by its fold. A kubebuilder envtest `etcd` (pid 49443, `envtest/k8s/1.29.0`,
data dir under `$TMPDIR/k8s_test_framework_*`, listening on 127.0.0.1:54241) has
run on the Mac since 2026-12-26 23:53, left by a test that ran in a
`greengate-push-*` snapshot worktree. The session that saw it did not start it
and left it running. Stop the orphan once nothing owns it, and decide whether a
push run should reap the processes its tests leave behind, as f31 did for
`slot run` holders whose parent died.

## Look at

- `ps -p 49443 -o pid,ppid,lstart,command` and the `greengate-push-*` worktrees
  under `$TMPDIR` (`greenbelay board`), for which repository's test started it.
- How the push gate runs a repository's test command in its snapshot, and
  whether it waits for or kills the process group when the run ends.
- f31 (a slot run whose parent died keeps running) for the same class of leak.

## Answer looks like

The orphan stopped and its data dir removed, the repository and test that
leaked it named, and either a change that reaps a push run's process group with
a test proving it, or a recorded reason why the gate should not.
