- **`pre-push-audit-python` no longer blocks on a `requirements.txt` that is
  not a regular file (f30).** A FIFO under the tracked name made the hook
  wait for a writer, and the push with it. A FIFO, a device or a directory
  there is now never opened: the hook says `<path> is a FIFO (named pipe),
  not a regular file — the audit did NOT run`, with `Next: remove it, then
  git checkout -- <path>`, and does not start pip-audit. The directory is
  named NOT checked; neither a branch nor a release push is blocked.
