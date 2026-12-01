+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["amont"]
+++
# The audit holds a whole requirements directory for one direct reference

## Question

Since f142, `audit-python` holds a whole requirements directory when one of
its files has a direct reference (`-e .`, `name @ url`, or a path). The
rest of that file goes unchecked, and the report says NOT checked. Should
it instead send the file's public pins and hold only the direct references?

## Look at

- The `audit-python` requirements handling in `crates/`, after f142.

## Answer looks like

- A requirements file with one direct reference is audited on its public
  pins; only the direct references are held.
- A test pins a file with one direct reference and one public pin.
