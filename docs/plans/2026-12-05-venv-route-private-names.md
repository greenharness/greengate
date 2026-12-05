---
status: done
branch: prog/follow-ups/f02-venv-route-sends-private-names
repos: [greengate]
adrs: [ADR-0055]
ticket: greengate:follow-ups/f02-venv-route-sends-private-names
plan-id: p-01M930HCVS6PJMMHRBZHV0T02G
---
# f02: the venv audit route never sends a private name

## Review panel

👉 **Decide:** none — approve if reading `*.dist-info` and sending only provably public pins is the right venv route.
📍 greengate · 1 phase · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** `+local` versions cut, duplicates and mixed direct references handled, the all-private warning split by cause with a `Next:` line.
**Verdicts:** round 2: 1 approve, 3 approve-with-changes; carried: temp-file mode wording, empty-venv timing note, signal-kill leftovers; words 280 → 400.

## Context

ADR-0055: private-registry packages are never sent to PyPI. The lock route and the requirements route filter them. The venv route runs `pip-audit --path <site-packages> --skip-editable`, which looks up every installed non-editable name on PyPI, private ones included.

## Change

- Phase 1: in `crates/greengate-runtime/src/hooks/audit.rs`, the venv branch of `python_run` reads the installed `*.dist-info` directories (`installed_dists`: name and version from the directory name; an editable `direct_url.json` is left out as before; any other `direct_url.json` marks the name private), drops every name (compared PEP 503-normalised) a `uv.lock` of the repository gives another source (`LockSources` gains `other`), writes the rest as exact pins (a `+local` version cut to its public part; the higher version when two directories hold one name, by a heuristic order, not PEP 440; a name any of whose directories is a direct reference is never pinned) to a file in the run's private temp directory, removed on every normal exit path, and runs `pip-audit -r <file> --no-deps --disable-pip` (the lock route's own invocation). The skip is said with the usual `N private/non-PyPI package(s) skipped (...)` line. Nothing left to send: said by cause (every installed package private, or the virtualenv empty with `uv sync` as next), `Ran::Unavailable`, never blocking.
- Fail closed: an unreadable site-packages entry or `uv.lock` refuses the run (`Ran::Unavailable`, said); an unreadable `direct_url.json` withholds its name.
- Accepted gap: with no `uv.lock`, a private-index package installed by plain registry install carries no mark in the venv, so it is still sent; a name the lock does not list is sent (pip, setuptools keep their coverage). The skip line lists what was withheld; it does not claim the rest is public.
- Tests: the two existing venv tests move from `--path` to `-r`; a new `the_venv_route_never_sends_a_private_name` records pip-audit's argv and input through a shim (underscore and mixed-case names, a `+cpu` version, a duplicate dist-info); `a_venv_of_only_private_names_runs_no_audit` covers the all-private case with a pretty-printed `direct_url.json`. A `changes/` fragment.

## Phases

- Phase 1: `audit.rs`, `crates/greengate/tests/it/audit.rs`, `changes/`.

## Verification

- `cargo test -p greengate --test it audit::` passes, including the shim that records what pip-audit receives: `requests==2.0.0`, `torch==2.1.0` (local part cut) and the higher `old-dup` pin; no `--path`; the lock-private, VCS-installed, mixed-duplicate and editable names absent; the skip line `3 private/non-PyPI packages skipped (mixed +2 more)`.

## Non-goals

Detecting a private-index package in a venv with no lock; changing the lock or requirements routes.

## Code review
- greengate: lang:rust

## Implementation review

- implementation-review round 1: approve-with-changes; fail-open reads, holds-until, verification wording, fixture names fixed. Delta: approve-with-changes, only the plan sentence on fail-closed paths (added) and a permission test, `deliberate: chmod 000 is no-op under root CI`.
- lang:rust round 1: approve-with-changes; same fail-open fixes; delta approve (JSON sniff kept: std-only crate; tuple return deliberate).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=89a9f191e547 -->
