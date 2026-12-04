- **`audit-python` audits a requirements file beside its direct references
  (f29).** Since f142, one `-e .`, `name @ url`, path or archive line
  held its whole directory: nothing was sent and it read "did NOT run".
  When direct references on the file's own lines are its only non-PyPI
  sources, they alone are held, named by line (`1 direct reference not sent
  (requirements.txt line 1)`, then `its own dependencies NOT checked`), and the
  rest is audited: a hashed file's pins in batches, an unhashed file's kept
  lines resolved from a private copy. Findings refuse a tag as any finding
  does; the directory reads NOT fully checked, which blocks no branch push.
  An include, a `${VAR}`, two options on one line, or any other non-PyPI
  source keep today's whole-directory hold.
