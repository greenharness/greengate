- **`changelog` exports its own flag list (f43).** The top-level flag
  allowlist reads `changelog`'s list from its module, as it does for `slot`,
  `land` and `test-selected`, so a flag listed there is never hidden by it
  (the parser still matches its flags as literals). No flag, message or exit code changed.
