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

## Decision log

- 2026-12-04: the person chose the time-filter route over a dispatcher-to-waiter handoff (Codex finding 1). Run records are keyed by tree, so a record counts for this land only if its `at` is at or after the pre-stage's start second, or the start of a rehearsal it followed.
- 2026-12-04: the person chose for land to read the gate records itself after the child exits, instead of a child writer. The rehearsal snapshot is a `git worktree` of the same repository (`rehearsal.rs:591-606`), so notes refs are shared. This drops the `GREENGATE_OUTCOMES` env var, the 0700 temp dir (and with it the `tempfile` versus `DirBuilder` question), the writer, and their four tests: missing file, write failure, `kill -9` leak, and env var absent from gates.
- 2026-12-04: resolution per owed gate: this invocation's run records, then this invocation's covered record or a stamp or cluster proof (passed), then a done-note completion that still answers under the gate's effective severity, then `unknown`. Disagreeing records, or two completion kinds that both answer, give `unknown`. (Superseded in review round 1 for run records: the last in-window run decides.)
- 2026-12-04: dispatch writes a new `covered <epoch> <gate>` note line for the skips that count as passed (`Stamped`, `TwinOnCluster`, `GatedAtCommit`), decided where `decide` decides them, so land does not copy `decide`. It is a separate line kind, not a `RunOutcome`, because the fleet `gates` report counts `runs` and their median ms. Older binaries drop the line. It is trimmed to `MAX_RUNS`. `HandedToCluster` is not covered: its result is not known yet, and it reads as `unknown`.
- 2026-12-04: `dispatch.rs` changes beyond the plan's "read only": the covered records, and `push_gate_severities`, so the done-note reader uses the same effective severity as the hook. Scope and enforcement are unchanged.
- 2026-12-04: `AnswerNeeded` (t22) exits 1 with `PrestageState::Failed`. `unpassed` stays empty on that path, because the answer line is its remediation. A blocking `Some(1)` failure does read the records: the failed gate is named, and gates it stopped before they ran read `unknown`.
- 2026-12-04: the summary line (the panel's open decision) applies when two or more gates are unpassed and all are `unknown`: `gates a, b, … and N more did not pass (unknown: no record)`, capped at five names. Otherwise there is one line per gate. (Superseded in review round 1: the summary reads `gates a, b, c, d, e (+N more) did not pass (unknown)`.)
- 2026-12-04: a detached land's background run goes through `prestage` too, so its receipt carries `gates.unpassed` and its lines go to the land log. The person's terminal shows nothing, which is what the plan meant by "prints no line".

- 2026-12-04, implementation review round 1 (implementation-review, backend, lang:rust, unix, tui; all approve-with-changes). Applied:
  - same-line reason on the discarded note write (blocking);
  - runs and covered lines written in one note read and write;
  - the last in-window run decides, so a retried gate is not `unknown`;
  - `record_evidence` gets its doc back;
  - `land_outcomes` and the new readers are `pub(crate)`;
  - one `Completion::prefix` shared by the writer and readers;
  - the `Unpassed` alias, plus the `Unavailable` and `Standing` renames;
  - `(unknown)` everywhere and `(+N more)` in the summary;
  - bidi and zero-width characters escaped;
  - the `since` granularity comment;
  - docs: a refused-by-failure pre-stage names its gate, and records count from the start;
  - changelog: an older binary drops `covered` lines;
  - an all-stamped land test.
- 2026-12-04, rejected findings:
  - unpassed lines before `next` (tui): a refusal's indented commands stay under its reason line, the placement the panel chose;
  - per-name truncation (tui): gate ids are short;
  - `write!` instead of `format!` (rust): it matches `Run::render`;
  - not overwriting a note whose read failed (backend): pre-existing in `record_runs`, out of scope.
- 2026-12-04, verification items covered without a test of their own:
  - a dispatch regression test that a done-note gate stays in `owed`: `land_names_a_warn_gate_answered_from_an_earlier_rehearsal` shows the gate owed and named;
  - a land-level busy-host deferral test: the hook-level test asserts the `deferred` run record, and `each_run_outcome_maps` maps it; a land on a held host would add a 30 s slot fixture for no new path;
  - a detached-land check: the background run goes through the same `prestage` and `receipt_body`, and `unpassed_gates_are_in_the_json_and_the_receipt` covers the receipt key.

- 2026-12-04, review of the pushed tree (implementation-review approve; rust approve; backend, unix and tui approve-with-changes, low and medium only). Carried as follow-ups, not edited, since any code change re-stales every review:
  - backend: an end-to-end test that a lost or unreadable note reads `unknown`, which needs a seam to inject the note;
  - backend: pin or narrow the same-second `since` collision, now documented at `since`;
  - backend: the rollback metric must exclude refused lands, whose unreached gates read `unknown`;
  - unix: escape U+2028/2029, U+061C, U+00AD, U+2060-2064, U+206A-206F and the tag block, and quote names in the summary;
  - rust: an `Unpassed` struct in place of the tuple alias, `printable` without a per-char `String`, and `write!` in `Note::render`.
- 2026-12-04, rejected (tui): `unknown: records unreadable`. `unknown` also covers conflicting records and tree-gate outcomes, and round 1 asked for one wording.

## Verification record (input → expected → actual)

- `cargo test -p greengate-runtime` → all pass → 978 passed, 0 failed (includes `land_outcomes` 8 tests, `gate_stamp` covered round trip and `done_answer` kinds, land JSON, receipt and `unpassed_lines`).
- warn gate fails in a fresh land (`push_gates::land_names_a_warn_gate_that_failed_in_the_pre_stage`) → exit 0, `landed`, `unpassed` `[{pre-push-suite, failed}]`, line second to last before the verdict → as expected.
- warn gate answered from an earlier rehearsal's done-note (`…answered_from_an_earlier_rehearsal`) → not run again, named `failed` → as expected.
- block gate passes in land (`land_runs_the_gate_before_the_push…`) → `"unpassed":[]`, no `did not pass` line → as expected.
- block gate fails in the pre-stage (`a_failing_gate_in_the_pre_stage_pushes_nothing`) → exit 1, `prestage failed`, gate named `failed` → as expected.
- busy-host deferral in the pre-stage (`busy_defers::a_prestage_warn_gate_stops_waiting_at_warn_slot_wait`) → a `run … pre-push-probe deferred …` record on the pushed tree, which land maps to `deferred` → as expected.
- `cargo test -p greengate --test it -- push_gates:: land:: land_detach:: busy_defers::` → all pass → 96 passed, 0 failed (97 after review round 1, with `an_all_stamped_land_names_no_gate`); the key-order check in `land_detach.rs` is unchanged (`unpassed` sits inside `gates`).
- `cargo clippy -p greengate-runtime -p greengate --all-targets -- -D warnings` → clean → clean.

<!-- panel: repos=greengate adds= reviewers=architect,backend,lang:rust,po,tui,unix body-sha=72f17bdf9565 -->
