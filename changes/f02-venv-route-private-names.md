- **`pre-push-audit-python` no longer sends private package names from a
  virtualenv to PyPI (f02, ADR-0055).** The venv route ran `pip-audit --path`,
  which looks up every installed name. It now reads the installed
  `*.dist-info` and sends exact pins of the public ones only: names a
  `uv.lock` gives another registry, and names installed from a URL, VCS or
  path, are skipped and counted in the usual `private/non-PyPI package(s)
  skipped` line. A virtualenv with only private packages says so and does
  not block. A private-index package in a venv with no `uv.lock` carries no
  mark and is still sent.
