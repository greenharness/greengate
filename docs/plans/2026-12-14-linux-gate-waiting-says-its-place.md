---
status: open
branch: prog/homelab-offload/t42-greengate-places-by-the-signal
repos: [greengate]
ticket: relais:homelab-offload/t42-greengate-places-by-the-signal
adrs: [ADR-0024, ADR-0013]
plan-id: p-01M9T735C6NZJQRNPVMP6M7YNV
---
# A waiting `x86_64-linux` gate says its place

## Review panel

👉 **Decide:** none — approve if greengate may print t40's place text itself, since it cannot call relais's function.
📍 greengate · 1 phase · 1 release · next: Phase 1. Panel: backend, lang:rust, tui, unix (sonnet).
**Changed by review:** `describe` returns one entry per line; `Pending` named as the quota proxy; fragment says the lines are for people.
**Verdicts:** round 1 four approve-with-changes; round 2 four approve-with-changes (medium or low, carried); 5 carried; words 452 → 759 (×1.68, review-driven); remove 0, merge 0.

## Picture

none: one pure function and one call site in `rehearse --status`.

## Problem

relais t42 asks greengate for two things. The first, deciding a
`platform=any` gate's place by the laptop's `load5 / ncpu` and writing the
record that supersedes ADR-0016's executor order, is already on main: ADR-0024
(follow-ups f61/f63, #734; piloted by f64, #740). It is not repeated here.

The second is the place of a waiting `x86_64-linux` gate. relais t40 typed it
in `Placement::linux_gate_waiting` (relais `greenlift-ledger`): `place cluster
reason cluster-unavailable: lane quota full, waiting`, or `place deferred
reason deferred-to-ci: ...` when the gate's `onBusy` is `defer`. greengate
prints no place for such a gate today: `rehearse --status` says "queued" for
the Workflow and nothing of where the gate is.

greengate cannot call relais's function. greengate has no dependency on any
relais crate, and relais takes greengate's crates, not the reverse
(`harness.tool-boundaries`); no std-only crate holds `Place` today. So
greengate prints the same text itself and pins it byte for byte, and
`linux_gate_waiting` keeps no production caller in relais. This is the
t42 resolution's honest correction: the "caller" is a second implementation
of the same text, checked by a test against t40's strings.

## Decision

- In `rehearse --status`, a record in phase `queued` (`RecordPhase::Pending`:
  the Workflow exists, no pod has started) with a gate in `GateState::Waiting`
  that is `platform=x86_64-linux` (the frozen `Gate.size` is `Some`) gets one
  indented line under the record's line, per such gate, on stdout:
  `  <gate>: place cluster  reason cluster-unavailable: lane quota full, waiting`.
  The double space is t40's text.
- When the machine's `onBusy` is `defer` (`host_slots::busy_policy` is
  `Defer`) the line reads
  `  <gate>: place deferred  reason deferred-to-ci: x86_64-linux gate, lane quota full, CI runs it`.
- `Pending` is the proxy for "lane quota full": no quota signal is read, and
  a slow image pull reads the same. This is deliberate parity with t40's
  text. A running Workflow's gate has its pod and says nothing; a
  `platform=any` gate says nothing (ADR-0024 prints its placement when it
  runs).
- Plain text, no colour, no ANSI. Exit code and stderr are unchanged. The
  indented lines are the only new stdout shape; non-indented lines keep
  theirs, and the changes fragment announces it: a line with two leading
  spaces belongs to the record above it (`grep -v '^ '` returns the old
  output), the lines are for people and not an interface to parse, and the
  place is inferred from the queued phase, not read from quota. Gate ids
  print as today (manifest tokens, as `describe` already assumes).
- `status()` passes `defer` as a bool from the helper `defers_when_busy()` in
  `rehearsal.rs` (`load_resolved`, then `busy_policy` matched against
  `BusyPolicy::Defer { .. }`). `load_resolved` cannot fail, so there is no
  failure branch.

## Phases

### Phase 1: one PR

Touches `crates/greengate-runtime/src/cluster/detached/collect.rs`,
`crates/greengate-runtime/src/cluster.rs`,
`crates/greengate-runtime/src/cluster/detached.rs`,
`crates/greengate-runtime/src/rehearsal.rs` and `changes/linux-gate-waiting-place.md`.

- `collect.rs`: pure `linux_place_line(gate, defer)`; `describe` returns
  `Vec<String>` (record line, then place lines) and `status_lines(defer)`
  flat-maps it, one printed line per entry.
- `cluster.rs` and `detached.rs`: the re-export and signature change only.
- `rehearsal.rs` `status()`: derives `defer` and passes it.
- Tests in `collect.rs`: both strings as literals copied by hand from t40
  (relais `greenlift-ledger` `linux_gate_waiting`; the two copies change
  together, no repository can enforce it); a Pending record with a waiting
  Linux gate prints under both policies; a `size: None` gate, a Running
  record and a non-Waiting gate print nothing; a record with two waiting
  Linux gates prints two indented lines in gate order, through
  `describe` (`status_lines` only flat-maps it; it needs a store); non-indented lines unchanged.
- After merge: release the next minor (`CHANGELOG.md`), which carries
  ADR-0024 too; the t42 Resolution names it.

## Verification

Observed on the pushed tree (input → expected → actual), filled at F7:

- queued record, waiting `x86_64-linux` gate `pre-push-lint`, `onBusy` wait →
  `  pre-push-lint: place cluster  reason cluster-unavailable: lane quota full, waiting`
  under the record line → the unit tests above.
- same record, `defer` → the `place deferred  reason deferred-to-ci` line.
- running record, `platform=any` gate, passed gate → no place line.
- no end-to-end run of `rehearse --status` on a hand-written record: the claim
  rests on the unit tests; the defer line wraps at 80 columns (pinned text),
  accepted.

## Non-goals

- relais does not gain a caller; no shared crate is created. A follow-up may
  have relais pin `linux_gate_waiting` against a public greengate function.
- No new reason codes; no change to `platform=any` placement.

## Code review

- greengate: backend, lang:rust, unix, tui (architect left out: no new module or contract; ops, ui left out: no such files)
## Full reviews (reference)

Round 1 and 2: all four seats approve-with-changes. Carried into implementation:
the Verification bullet for the real `rehearse --status` is a required step
with a hand-written Pending fixture (else dropped, and no end-to-end claim);
the relais drift-pin follow-up is ticketed before merge; the fragment says the
place is inferred from the queued phase; the tui finding to key on gate state
was rejected (a Waiting gate in a running Workflow has its pod).

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,tui,unix body-sha=f77e7b1b733a -->
