- **An unknown-flag refusal stays on screen (f44).** It is now three lines
  on stderr: the bad flag, the verb's own line from the usage text and
  ``see `greengate <verb> --help` ``, instead of the whole usage text that
  scrolled the flag off an 80x24 terminal. The exit code (2) is unchanged.
