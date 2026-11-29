---
status: active
branch: fix/audit-requirements-provenance
repos: [amont, decisions]
adrs: [ADR-0055]
plan-id: p-01M8KQ293J9DWK217H85JQJ1A4
---
# Requirements names sent by provenance

## Review panel
👉 **Decide:** none — approve if a name reaches pip-audit only when the route can show it public, else the directory reads NOT checked.
📍 amont, decisions · 2 phases · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet), codex.
**Changed by review:** annotation holds a name with no source configured; hostless sources, escaped strings, FIFO includes; XDG dirs and direct references (Codex).
**Verdicts:** round 2: 3 approve, 1 approve-with-changes; codex approve-with-changes (2 high applied); 4 carried; words 1436 → 1906 (×1.33, Codex wrong-statement and ADR-leak fixes); remove 0, merge 0.
📄 Full reviews: [2026-11-29-requirements-names-sent-by-provenance.reviews.md](2026-11-29-requirements-names-sent-by-provenance.reviews.md)

## Picture

```
requirements.txt (per directory)
  sources = file option lines (+ -r/-c includes), PIP_* env, pip.conf
  every source is PyPI (or none) ...... unchanged: f108 / f118 routes
  a non-PyPI source, not hashed ....... nothing sent; dir NOT checked
  hashed file, per name:
    `# from https://pypi.org/simple` .. sent
    `# from <other index>` ............ held: private, "skipped"
    no annotation, non-PyPI source .... held: unproven, NOT fully checked
    -> sent names only, f118 batch route (private 0700 dir)
```

The last three rows are new. A `# from <other index>` annotation holds its
name even with no non-PyPI source configured (laya-decisions' torch); a
directory with neither takes exactly the argv it takes today.

## Goal

ADR-0055 says private names are never sent to a vulnerability service. The
audit-python requirements route sends every name in a `requirements.txt` to
pip-audit (which asks PyPI) whatever index the name comes from. After this
change, a name is sent only when the route can show it is public: no
non-PyPI index is configured anywhere pip would read it, or uv's
`--emit-index-annotation` line says it came from PyPI. Held names are named
in the output; a name the route cannot classify leaves the directory NOT
fully checked, never clean.

## Non-goals

- An index set only where the file is installed (a Dockerfile's
  `--extra-index-url`, a CI runner's pip config) is invisible from the
  push host; the route judges what the push host can read.
- `UV_*` index variables and `uv.toml`: pip installs a requirements.txt,
  and uv's own resolution is recorded by its `# from` annotation.
- The uv.lock and virtualenv routes, rust, go and js audits do not change.
- No allowlist of "public-looking" hosts (download.pytorch.org): public
  means the exact PyPI registry the lock route already trusts.
- A name is never probed on PyPI to learn whether it exists there: that
  probe would send it.
- Auditing the rest of a file that holds a direct URL, path or `-e`
  requirement: such a file is held whole (Behaviour); a finer split is a
  follow-up. No fleet file has one.

## Code review

- amont: backend, lang:rust, unix (tui left out: no new command or flag, output keeps the existing warning shapes)
- decisions: none — the ticket file and one map line

## Behaviour

**Sources.** For each directory holding a `requirements.txt`, the route
collects every index source pip would use for it:

- option lines of the file: `-i`/`--index-url`, `--extra-index-url`,
  `-f`/`--find-links`, `--no-index` (both `--opt value` and `--opt=value`),
  and the same lines in every `-r`/`--requirement`/`-c`/`--constraint`
  include, followed recursively (relative to the including file, a visited
  set, depth at most 8). An include that cannot be read, or a deeper one, is
  itself an unproven source (fail closed). An include is opened only when
  it is a regular file; a FIFO, a device (`/dev/stdin`) or a URL is an
  unproven source, never read or fetched, so the hook cannot block.
- direct references in the file or an include: `-e`/`--editable`, a
  `name @ <url>` requirement, a URL, archive or path requirement. Each is
  a non-PyPI source (`a direct reference`), so the directory is held even
  with no index configured: pip-audit would send the package's name.
- environment: `PIP_INDEX_URL`, `PIP_EXTRA_INDEX_URL`, `PIP_FIND_LINKS`
  (whitespace-separated lists), and `PIP_NO_INDEX` when true (`1`, `true`,
  `yes`, `on`, any case; anything else is off).
- pip config files, every section, keys `index-url`, `extra-index-url`,
  `find-links`, `no-index` (`-` or `_`), values over continuation lines:
  `$PIP_CONFIG_FILE`, `/etc/pip.conf`, `pip/pip.conf` under each
  `$XDG_CONFIG_DIRS` entry (default `/etc/xdg`),
  `/Library/Application Support/pip/pip.conf`, `~/.pip/pip.conf`,
  `$XDG_CONFIG_HOME/pip/pip.conf` (default `~/.config`),
  `~/Library/Application Support/pip/pip.conf`, `$VIRTUAL_ENV/pip.conf`.
  These are pip's documented global, user and site files on Linux and
  macOS; pip-audit's resolve runs in a fresh virtualenv of its own, whose
  site file is empty. A file that exists but cannot be read is an unproven
  source. Reading more than pip reads only ever holds more names back.
  `PIP_CONFIG_FILE=/dev/null` (pip's "no config") skips the files. The
  environment and config files are read once per run, not per directory.

A source is PyPI when its URL, trailing slash trimmed, equals
`https://pypi.org/simple` — the lock route's `PYPI_REGISTRY`, through one
predicate both routes call (`is_pypi_url`, which `is_pypi_source` uses).
`--find-links` and `--no-index` are never PyPI. `--trusted-host` is not a
source.

**Precedence.**

| file | source | name | result |
| --- | --- | --- | --- |
| any | only PyPI, or none | no pin annotated with another index | sent, as today |
| not hashed | a non-PyPI one | all | nothing sent; directory NOT checked |
| hashed | a non-PyPI one | `# from <PyPI>` on every pin of the name | sent |
| hashed | any | `# from <other>` on a pin of the name | held, private (skipped) |
| hashed | a non-PyPI one | a pin of the name without annotation | held, unproven (gap) |

An annotation counts only on the hashed route: a hash pins the wheel, so a
copy of the name from another index cannot be installed in its place, and
the annotation is uv's record of where it resolved. An unhashed file is
resolved by pip-audit, which sends transitive names the route never sees,
so one non-PyPI source holds the whole directory. `hashed_pins_in` now
accepts the index option lines above (still refusing `-r`, `-c`, `-e` and
any other option), and reads a `# from <url>` comment line as the
annotation of the requirement before it. `HashedPins` keeps, per name, the
annotation of each of its pins (`Option<url>`): a name is held private when
any pin is annotated with another index; else held unproven when a pin has
no annotation and a non-PyPI source exists; else sent.

**What is sent.** With nothing held, the argv is today's (f108's single run
or f118's batches). With names held on a hashed file, the sent pins go
through the f118 batch route (`audit_marked_pins`, renamed
`audit_hashed_pins`): written to the 0700 private directory, one version of
a name per batch, `--no-deps --disable-pip`. The held names reach no argv
and no batch file.

**What is said.** Sources are named by label and host only, never by URL:
index URLs carry `user:token@` credentials (CLAUDE.md, secrets in URLs).
The label is `requirements.txt line N`, `<include> line N`, the variable
name, or the config file's path with `$HOME` written `~`. The host is the
URL's authority after its last `@` (userinfo dropped, a password holding
`@` included), with or without a scheme. A source with no host reads as
what it is: `a local path`, `--no-index`, `an unread include`. Every string
taken from a file, a variable or a path (label, host, name) has control
characters escaped, so each message stays its own lines. The lines go
through `common::warn`, like every audit warning; exit codes do not change.

- Held private names join pip-audit's own skip table in the existing single
  line: `audit-python: <prefix>N private/non-PyPI package(s) skipped (a, b)`,
  named as `skipped_line` names them (at most 3, then `+K more`, within 80
  columns). Not a gap, as in the lock route.
- Held unproven names: `audit-python: <prefix>N package(s) not sent (a, b
  +K more): no index shown for them, and <source> (<label>)[ +K more
  sources] is not PyPI — NOT fully checked`, where `<source>` is the host
  or the hostless phrase; then `Next: recompile it with uv pip compile
  --generate-hashes --emit-index-annotation, so each pin names its index`
  (the compile's input is the repository's, so the flags are what the line
  can name). The directory's gap is `names not shown public`.
- Unhashed file with a non-PyPI source: `audit-python: <prefix>not sent:
  <source> (<label>) is not PyPI, and a resolve sends every dependency —
  did NOT run`, with the same Next line. The directory is CouldNotCheck
  with that gap.
- Every name held (none to send): as the lock route, `no PyPI package to
  audit — the audit did NOT run`, CouldNotCheck.
- The "every pin skipped" check counts the names sent, and the skip count
  of the `audited … (N package versions, K skipped)` line adds the held
  names. These warnings are the signal; no counter is added.

A gap stays what f118 made it: a warning on a branch push, never clean,
never waivable, never recorded; `Outcome::Unavailable` blocks no push
(dispatch: "announced, never fatal").

**Tests stay off the host.** The provenance reader is pure: it takes the
file text, an include reader, an env lookup closure and the config paths,
so no unit test sets a process variable. The end-to-end harness's
`pin_host_env` sets `PIP_CONFIG_FILE=/dev/null` and removes the four
`PIP_*` variables, so a developer's pip config cannot change any audit
test; the new tests set their own.

## Phases

- [ ] Phase 1 — provenance read and held names:
  `crates/greengate-runtime/src/hooks/audit.rs` (unit tests there),
  `crates/greengate/tests/it/audit.rs`, `crates/greengate/tests/common/mod.rs`,
  `CHANGELOG.md`
- [ ] Phase 2 — the ticket's Resolution and Decisions line:
  `docs/programmes/follow-ups/f142-greengate-requirements-names-provenance.md`,
  `docs/programmes/follow-ups/map.md` (decisions)

## Decision log

- 2026-11-29 — Code, not an ADR-0055 exemption, because the one fleet file
  with a non-PyPI index (homelab laya-decisions, torch from
  download.pytorch.org) already carries uv's per-pin `# from` annotations,
  so per-name provenance is real and cheap.
- 2026-11-29 — An unproven name is a gap, not a skip, because the code base
  holds that an unknown is not a pass, and a gap blocks no push.

## Verification

- Unit, provenance: a file with `--extra-index-url https://u:tok@pkgs.example/simple`
  → one non-PyPI source labelled `requirements.txt line 1`, host
  `pkgs.example`; `--index-url=https://pypi.org/simple/` → PyPI;
  `https://u:p@ss@h.example/simple` and scheme-less `u:tok@h.example/x` →
  host `h.example`, no userinfo in any label; a label holding `\x1b` →
  escaped;
  `-f ./wheels` and `--no-index` → non-PyPI; an include carrying the index
  line → found; a missing include, a FIFO include and an include cycle →
  unproven source, no loop, no block. Env closure with `PIP_EXTRA_INDEX_URL="https://pypi.org/simple
  https://x.example/simple"` → one non-PyPI source; config text with a
  continuation line under `[install]` → found; `PIP_CONFIG_FILE=/dev/null`
  → no file read; a config path under `$HOME` labelled with `~`; an index
  set only in an `$XDG_CONFIG_DIRS` file → found; an unreadable config
  file → unproven; `-e .`, `lib @ git+https://…` and `./pkg.tar.gz`, in
  the file or an include → a direct-reference source.
- Unit, annotation: one name pinned twice, one pin `# from` PyPI and one
  from another index → held private; a PyPI annotation without the
  trailing slash → PyPI; laya-decisions' real text → torch held, every
  other name sent.
- Unit, parse: `hashed_pins_in` on laya-decisions' shape (hashes, `# via`,
  `# from`) → each name's annotation; with an `--extra-index-url` line →
  still Some; with `-r` → None. `is_pypi_url` is the one predicate of both
  routes (the lock route's tests unchanged).
- End to end (shim records every argv and batch file): hashed file with
  `six` (from PyPI), `torch` (from download.pytorch.org), env
  `PIP_EXTRA_INDEX_URL=https://u:tok@pkgs.example/simple` and an
  unannotated `internal-lib` → `torch` and `internal-lib` in no recorded
  argv or batch, `six` sent, the skipped line names torch, the not-sent line
  names `pkgs.example (PIP_EXTRA_INDEX_URL)`, NOT fully checked, the
  branch push exits 0, `tok` nowhere in the output, the Next line as
  written above. Unhashed file with that env → pip-audit never invoked,
  did NOT run. Every name held → did NOT run. No source → today's argv
  (the f108 test unchanged).
- Pilot: built binary, real pip-audit, a `git worktree add --detach` of
  homelab: laya-decisions → torch in no argv and named once as skipped,
  every other pin sent (finding counts informational: advisories drift);
  rag-api with `PIP_EXTRA_INDEX_URL=https://u:tok@example.invalid/simple`
  → NOT checked, pip-audit not run, no `tok` in the output; rag-api
  without it → argv identical to today's.

<!-- panel: repos=amont,decisions reviewers=backend,lang:rust,tui,unix,codex body-sha=c20aacb584a2 -->
