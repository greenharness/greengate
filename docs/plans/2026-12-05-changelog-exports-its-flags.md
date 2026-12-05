---
status: done
branch: prog/follow-ups/f43-changelog-exports-its-flags
repos: [greengate]
adrs: []
ticket: greengate:follow-ups/f43-changelog-exports-its-flags
plan-id: p-01M92M2HG4FKG6D77BYEPM29HQ
---
# f43: `changelog` exports its own flag list

## Review panel

Round 1: backend, rust, unix, tui (sonnet): all approve or approve-with-changes, low findings applied.

## Context

f12 made `slot`, `land` and `test-selected` export their flag lists so
`known_flags` cannot fall behind them. `changelog` kept its list in `main.rs`.

## Change

- Phase 1: `crates/greengate-runtime/src/changelog.rs` exports `SWITCHES`
  (`--dry-run`, `--help`, `-h`, `--`) and `VALUED` (`--base`);
  `crates/greengate/src/main.rs` `known_flags` reads them. No flag, message or
  exit code changes.
- Tests in `crates/greengate/src/main.rs`: each `SWITCHES` entry alone and each
  `VALUED` entry with a value pass `refused_flag`, as does `--base=<ref>`;
  `changelog check --bogus` is refused. The parser's own flag literals are not
  derived from the consts (known limit).

## Phases

- Phase 1: `crates/greengate-runtime/src/changelog.rs`, `crates/greengate/src/main.rs`.

## Verification

- `cargo test -p greengate` (dispatcher tests), clippy, fmt.

## Non-goals

Making the dispatcher stop at `--` for `changelog` (it does not today). `--` stays in `SWITCHES` only so the allowlist keeps accepting it, as before.

## Code review
- greengate: backend, lang:rust

<!-- panel: repos=greengate adds= -->
