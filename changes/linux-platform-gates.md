- **A gate can be declared `platform=x86_64-linux`, and the detached cluster
  lane runs it in a pod of the size it asks for.** Write `platform=x86_64-linux
  cpu=4 memory=8Gi cargo test` (`cpu=` is 1 to 4 whole CPUs, `memory=` 1Gi to
  8Gi, defaults 2 and 4Gi). The lane runs it with `TMPDIR=/cache/tmp` beside
  `target/`, in the foreground under tini, and the in-cluster signer signs its
  pass as `x86_64-linux` (ADR-0104). Such a gate never satisfies this machine's
  own gate from a cluster token (ADR-0015), and a host that is not Linux does
  not run it: it prints `greengate: <id> skipped: needs x86_64-linux (host: ...)`
  on stderr and skips it (inert, never passed). `greengate list --json` gains `platform`, `cpu` and
  `memory_gib`. A gate with `platform=any` is unchanged, and a pending record
  written before this release still reads. A command whose first word is
  `cpu=...` or `memory=...` is now read as a size and refused without
  `platform=x86_64-linux`.
