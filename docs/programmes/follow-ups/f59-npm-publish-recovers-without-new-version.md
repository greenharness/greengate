+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A failed `publish to npm` burns a version: can it recover?

## Question

The v6.15.1 release run (tag v6.15.1, 2026-12-11) published the GitHub release, crates.io and the Homebrew tap, but its `publish to npm` job failed. A first attempt hit a Sigstore transparency-log 500. A later attempt found `@greenharness/greengate-linux-arm64-gnu@6.15.1` missing from npm while Sigstore had already logged that exact tarball (409), so npm never stored it. The workflow says no re-run can publish it with provenance, so 6.15.1 stays absent from npm and the fix shipped as 6.15.2 (relais #850, greengate#683).

Can `publish to npm` recover from this state without a new version? For example, publish the one missing package without provenance, or retry the store step alone. If not, say why and keep the version burn as the documented path.

## Look at

- greengate run 48761681304 (tag v6.15.1), job `publish to npm`: the first attempt's Sigstore 500 and the later 409.
- `scripts/publish-npm.sh`, the 409 branch (about lines 100-111: "No re-run can publish it with provenance") and its retry loop; `scripts/test_publish_npm.sh` for the cases it covers.
- `.github/workflows/release.yaml`, the `publish to npm` job that calls the script.
- `docs/plans/2026-12-11-npm-publish-tells-500-from-409.md`, where "lost, release the next patch version" was decided.
- The `tag-release` skill, and `npm view @greenharness/greengate versions` (6.15.0 is the last version on npm before 6.15.2).

## Answer looks like

A Resolution that decides between two paths: (a) a recovery the workflow can run without a new version, with a test or a dry run that shows it, or (b) the version burn kept as the rule, with the reason. A merged PR for either.

## Resolution

gist: A lost npm version stays burned (path b): publishing the one package without provenance would leave an unattested package in an attested release.

Retrying the store step alone cannot work: `--provenance` logs first and Sigstore answers 409 for the same bytes forever. A publish without provenance would work mechanically but is rejected for the reason above. `publish-npm.sh` states the reason and its 409 error says so; the test pins it. Plan: docs/plans/2026-12-13-npm-lost-version-stays-burned.md.
