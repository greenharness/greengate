---
status: active
branch: prog/follow-ups/f310-greengate-templates-float-tool-versions
repos: [greengate]
ticket: decisions:follow-ups/f310-greengate-templates-float-tool-versions
adrs: []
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
- `go-version: stable` and `image: golang:latest` become `1.27.5` (exact
  patch, the newest on go.dev 2026-12-20): fleet rule `toolchain.language-pinned`
  (ADR-0019) says a toolchain is pinned to a patch version, not floated.
- Non-goals: `ubuntu-latest`, `rust:latest`, `python:3.12` runner/image names;
  filed as a follow-up. No change to the runtime's `@latest` install hint.

## Behaviour

A test scans the templates and `docs/ci.md`: no `go install …@latest`, no
`go-version: stable`, `golang:latest`, `node-version: lts*` or `node:lts`.

## Verification

`cargo test -p greengate --test it ci_templates`: 256 s, green. The new test reads 6 Go pins and no offender; putting `@latest` back or `go-version: stable` (mutation) makes it fail naming the line.

## Code review

- greengate: platform (workflow refs and one test)
