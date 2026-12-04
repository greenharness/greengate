---
status: active
plan-id: p-01M8Z12W67JQW8CA9MQT1YHYN1
branch: feat/land-unpassed-owed-gates
repos: [greengate]
adrs: []
---
# f34: land shows owed gates that did not pass

## Review panel

👉 **Decide:** when the outcomes file is missing, print one summary line (recommended) or one `unknown` line per owed gate?
📍 greengate · 1 PR · next: approve, then implement. Panel: architect, backend, language rust, po, tui, unix (all sonnet); Codex (gpt-6-astra) last.
**Changed by review:** outcomes come from the snapshot's `record_evidence` records through one typed reader; an internal env var, no public flag; gate environments scrubbed.
**Verdicts:** round 1 six approve-with-changes; round 2 two approve, four approve-with-changes; final two approve, four approve-with-changes; Codex approve-with-changes (two high, applied). Medium and low findings carried into implementation. Words 687 → 1263 (×1.84): the growth is the outcome channel's design, not added scope.

📄 Full reviews: [docs/plans/2026-12-04-land-unpassed-owed-gates.reviews.md](2026-12-04-land-unpassed-owed-gates.reviews.md)

## Picture

```
 land (prestage)                      rehearse --wait (child)
 ---------------                      -----------------------
 owed gate names --spawn-----------> run or answer each owed gate
   env GREENGATE_OUTCOMES=<path>            |
                                            v
 private file <-- writes <path>.tmp, renames; {gate: outcome}
                  for EVERY owed gate
      |
      v
 Staged.unpassed = gates whose outcome is not passed (or unknown)
      |
      +--> text: "gate <name> did not pass (<outcome>); ..." (stderr)
      +--> JSON: gates.unpassed = [{gate, outcome}] (owed unchanged)
```

The picture shows the child writing an outcome for every owed gate, and land reporting only the ones that did not pass, in the text and in JSON.

## Context

`amont land` reports `landed` while a warn-severity push gate that owed a run did not pass (deferred on a busy host, failed under warn, or could not run). Land only gets the owed gate names and one `prestage` state; the child `greengate rehearse --wait` exits 0 for passed, warned, deferred and could-not-run alike. So the person sees nothing unpassed. The ticket is `docs/programmes/follow-ups/f34-land-shows-unpassed-owed-gates.md`.

Intended outcome: every owed gate that did not pass is visible in the text and in JSON. Nothing blocks, and exit codes and `status` do not change.

## Approach

Child reports per gate (the chosen option):

1. **Child writes per-gate outcomes.** `prestage` (`land.rs:935`) passes the outcomes path to the `rehearse --wait` child in an internal env var, `GREENGATE_OUTCOMES`, set next to `rehearsal::PRESTAGE_ENV` (`rehearsal.rs:261`). There is no public flag. The child writes a JSON object `{gate: outcome}` for every owed gate, to `<path>.tmp`, then renames it to `<path>`, so a killed child leaves no partial file. Outcome names map from `check::Outcome` (`check.rs:322-353`): `passed`, `warned`, `failed`, `deferred`, `unavailable` (could not run). Gates answered from an earlier done-note (`gate_stamp.rs:962-986`, one-hour deferred or warned records) are included too.
2. **Outcomes for gates that did not run in this invocation** (the followed-rehearsal path, `land.rs:1075-1083`, or the all-stamped path) come from cached evidence through a typed reader, not the boolean `done_on_every`. The reader applies the same gate-token identity, effective-severity and expiry rules as enforcement (`gate_stamp.rs:962-986`, `:1087`). `PassedUnderWarn` maps to `passed` and `FailedUnderWarn` to `failed`; the other `Completion` variants map to their outcomes. If cached records of one token conflict and their order cannot be established, the outcome is `unknown`, never an arbitrary pass or warning. This invocation's observed result wins. The writer runs on every `--wait` exit path. If the file cannot be written, the child prints one stderr line and keeps its exit code. The internal variables are removed from the environment before any gate command runs.
3. **Land creates and reads the file.** Land makes a private temp directory (`tempfile`, mode 0700, no predictable name) and a drop guard removes it on every return path (signal, spawn error, refusal, normal). Land reads the file only when the child exits 0 or 1. On the interrupted and refused states `unpassed` stays empty, because the verdict already says the land stopped. A missing or unparseable file, on a read state, gives each owed gate the outcome `unknown`. It never gives `passed`. Land then prints one summary line, not one line per gate.
4. **Report only what did not pass.** A new `UnpassedOutcome` enum (`Deferred`, `Warned`, `Failed`, `CouldNotRun`, `Unknown`) serializes from the `check::Outcome` names. `Staged` (`land.rs:874`) and `Report` (`:137`) gain `unpassed: Vec<(String, UnpassedOutcome)>`, sorted by gate name. `into_report` (`:891`) copies it. A detached land, which does not wait for the child, reads no file and prints no line.
5. **JSON.** `Report::json` (`land.rs:200-206`) and `receipt_body` (`:1319-1325`) add `"unpassed":[{"gate":"…","outcome":"deferred"}]` inside `gates`, always emitted (`[]` when empty). Gate names are JSON-escaped, since `receipt_body` builds its JSON by hand. The change is additive: `owed` keeps its exact shape, and readers ignore unknown keys. Receipts written before this change lack the key. This updates the exact-string test `push_gates.rs:446` and `docs/configuration.md:493-498`.
6. **Text.** `finish` (`land.rs:504-521`) prints the unpassed lines after the `next` lines and directly before the `landed …` verdict. They are not indented, and they are plain text with no ANSI codes: `gate <name> did not pass (<outcome>)` (gate name with control characters escaped). Remediation stays in the status-specific `next` lines. They print in `--json` mode too, as `next` lines already do. The verdict line stays the same.

Resolved before coding (step 0): scope selection is unchanged. `owed` comes from scope (`dispatch::scoped_push_gates`, `dispatch.rs:1658-1663`), and deferral is decided later by `decide` (`dispatch.rs:1641-1643`), so a warn gate deferred earlier in the hour stays in `owed`. A test asserts this. The per-gate outcomes come from elsewhere: `rehearse --wait` runs the pre-push hook in a snapshot process (`rehearsal.rs:1140-1167`) and receives only its exit status. The dispatcher already records each gate's Run outcome (passed, failed, deferred, cached) with `record_evidence` on the success and the blocking exits (`dispatch.rs:1831-1845`, `:2037-2040`). So the waiter reads those records for the pushed tip after the snapshot exits. No new channel is added.

## Critical files

- `crates/greengate-runtime/src/rehearsal.rs`: the `GREENGATE_OUTCOMES` writer on the `--wait` path, beside `PRESTAGE_ENV` (`:261`).
- `crates/greengate-runtime/src/land.rs`: `prestage` (`:935`, spawn `:1045-1056`, state mapping `:1070-1107`), `Staged` (`:874`), `Report` (`:137`), `Report::json` (`:200`), `finish` (`:504`), `receipt_body` (`:1319`).
- `crates/greengate-runtime/src/dispatch.rs`: read only, to confirm step 0 and find the `record_evidence` calls (`:1831-1845`, `:2037-2040`); no change to scope or enforcement.
- New `UnpassedOutcome` type and writer/reader pair in `greengate-runtime`, beside the `land` code.

Reuse: `check::Outcome` names; `gate_stamp::Completion` for the done-note cases; the child-exit mapping already in `prestage`; `rehearsal::PRESTAGE_ENV` as the pattern for the new env var.

## Non-goals

- No change to exit codes, to `status` (`landed` stays), or to the `prestage` state values.
- No change to warn severity semantics or to stamping.
- No public CLI flag. The env var is internal.
- No change to the relais side; relais is only the evidence source for the ticket.

## Code review
- greengate: backend, lang:rust, unix, tui (a new stderr line per unpassed gate)

## Verification

- Test: a warn gate deferred in the pre-stage (fixture `busy_defers.rs:1318`) → `land` exits 0, stderr has `gate <name> did not pass (deferred)`, JSON `gates.unpassed` lists it, and `status` is `landed`.
- Test: a warn gate answered from an earlier done-note (the `push_gates.rs:266` scenario) appears too, and a `dispatch.rs` regression test asserts it stays in `owed`.
- Test: a passing gate does not appear, including a cached `PassedUnderWarn`. Cover expired completions, a severity change from warn to block, and coexisting completion kinds; ambiguous cached evidence gives `unknown`. A blocking pre-stage failure prints the outcome line without claiming the push is unblocked.
- Test: a clean land and an all-stamped land print neither `did not pass` nor `unknown`, and `unpassed` is `[]`.
- Test: a missing outcomes file yields `unknown` for each owed gate, never `passed`, and one summary line.
- Test: a detached land prints no line.
- Test: a child that cannot write the file keeps its exit code and prints one stderr line.
- Unit tests in `greengate-runtime` for the writer and reader, including the `.tmp` rename and the unparseable-JSON case.
- Update `push_gates.rs:446` and the key-order check in `land_detach.rs:490-511` for the new key.
- Run `cargo test -p greengate` once per target (push_gates, land_detach, busy_defers) and `cargo test -p greengate-runtime`, bare, reading each exit code.
- Check after a `kill -9` of the child: no outcomes file or `.tmp` file is left in the temp dir.
- Docs: `docs/configuration.md` gets the `unpassed` key and the outcome values, with `unknown` meaning "no report".
- After release: count lands that print a `did not pass` line and the share of those that say `unknown`. Roll back if `unknown` exceeds 5% of lands that had owed gates; that points to a broken writer or reader, not to failed gates.

<!-- panel: repos=greengate adds= reviewers=architect,backend,lang:rust,po,tui,unix body-sha=72f17bdf9565 -->
