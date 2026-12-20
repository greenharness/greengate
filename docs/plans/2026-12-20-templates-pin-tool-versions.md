---
status: active
branch: prog/follow-ups/f310-greengate-templates-float-tool-versions
repos: [greengate]
ticket: decisions:follow-ups/f310-greengate-templates-float-tool-versions
adrs: [ADR-0019, ADR-0080]
---
# The CI templates pin the tools they install

## Goal

After f197 every `uses:` is pinned by sha, but the templates still install or
select tools by a moving name. Each such input is either pinned to an exact
version or recorded as a deliberate float with its reason in the template.

## Decisions (decided-by: agent, ADR-0080)

- `govulncheck@latest` (both `go.yaml`) becomes `@v1.11.0`: a copied template
  should run the scanner it was copied with; a bump is a greengate commit.
- `node-version: lts/*` (github `js.yaml`) becomes `26`, and the Forgejo
  `js.yaml` `image: node:lts` (the ticket said it had none; it does) becomes
  `node:26`: the current LTS major, read from nodejs.org on 2026-12-20.
- `go-version: stable` (github `go.yaml`) becomes `go-version-file: go.mod`:
  the repository's own pin, so CI never holds a second one
  (`toolchain.one-pin-read-by-both`, ADR-0019). The Forgejo `image: golang:latest`
  stays a declared float (`# float:` comment): the image is only the launcher
  and `GOTOOLCHAIN=auto` runs the version go.mod names.
- Node stays a major (`26`), as the ticket names ("a Node major"): the
  templates cannot know a repository's exact Node, and `npm ci` locks the rest.
- Non-goals: `ubuntu-latest`, `rust:latest`, `python:3.12` runner/image names;
  filed as a follow-up. No change to the runtime's `@latest` install hint.

## Behaviour

A test scans the templates and `docs/ci.md`: no `go install …@latest`, no
`go-version: stable`, an undeclared `golang:latest`, `node-version: lts*` or `node:lts`.

## Verification

`cargo test -p greengate --test it ci_templates`: 256 s, green. The new test reads at least 10 pinned lines and no offender; putting `@latest` back or `go-version: stable` (mutation) makes it fail naming the line.

## Code review

- greengate: none — (workflow version selectors and one test; no runtime code, flag, exit code or output changes; implementation-review reads the diff against the platform rules in full)
