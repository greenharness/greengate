**An `rnd` release reuses main's evidence (ADR-0041, ADR-0094).** In the JS
CI templates, a `v*` tag in project mode `rnd` no longer runs the `js` job.
A new `evidence` job looks for main's `greensummit/main-tests` status of
`success` on a commit of main's first-parent line (its last 50) with the
tagged tree, and prints `release reuses main's evidence for tree <tree>`.
It waits up to 30 minutes for main's run, then refuses; it refuses at once
when main failed on that tree, when the commit is `[skip ci]`, when the tree
is not on main, or when the token gets HTTP 401, 403 or 404. `audit` still
runs on the tag. A job you add to publish what ships should need `evidence`.
The snippet sits between `# >>> greengate release evidence` markers; copy it
verbatim.
