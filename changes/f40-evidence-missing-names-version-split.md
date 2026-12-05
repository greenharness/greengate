- **A version split during a land is named, not a bare `evidence-missing`
  (f40).** Land asks the pre-push hook's greengate its version again once
  the pre-stage passed, and always asks, even when the hook's binary is
  land's own path (a Homebrew upgrade replaces it in place). A binary
  upgraded during the pre-stage refuses with `the pre-push hook's greengate
  changed during the pre-stage, from <L> to <H>; the stamps just made would
  not count there; nothing was pushed`, and
  names `<hook binary> land` first. When the hook still refuses
  `evidence-missing` and an owed built-in gate passed under another
  version, it says which (`GREENGATE_LAND_VERSION`, set by land on its
  push; `not recorded` from an older land), this hook's version, and the
  `land` to run under the hook's binary. Exit codes unchanged.
