+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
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

## Resolution

gist: a requirements file whose only non-PyPI sources are its own direct-reference lines is audited on the rest; only those lines are held, and the directory reads NOT fully checked.

Yes, with a gap. When every non-PyPI source in sight is a direct reference
(`-e`, `name @ url`, a path or archive) on a line of the top
`requirements.txt`, those lines are held, named by line, and the rest is
audited: a hashed file's pins through the batch route, with the references
added to the skipped count; an unhashed file's kept lines resolved from a
0700 private copy. Findings count and refuse a tag. The directory keeps the
gap `direct references not sent` on both routes: hashes on the kept pins do
not show a reference's own dependencies are among them. An include, a
`${VAR}`, two options on one line, nothing left to send, or any other
non-PyPI source keep the whole-directory hold. Plan:
`docs/plans/2026-12-04-audit-public-pins-beside-references.md`. Tests:
`a_direct_reference_is_held_and_the_rest_is_audited` and the split unit
tests in `audit.rs`. `repos` was `amont`; the code is greengate's.
Unreleased.
