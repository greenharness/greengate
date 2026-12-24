---
status: done
branch: prog/follow-ups/exact-plow-admit-a-second-host-slot-at-a-floor-of-2-with-a
repos: [greengate]
adrs: [ADR-0022]
ticket: greengate:follow-ups/exact-plow-admit-a-second-host-slot-at-a-floor-of-2-with-a
plan-id: p-01MAK6JQ21RSTND8MF6NJHTYCA
---
# A second host slot with a memory guard

## Review panel

👉 **Decide:** none — approve if the memory guard is enough protection for a second job on a saturated host.
📍 greengate · both phases built · next: the release after 6.25.0. Panel: architect, backend, lang:rust, po, tui, unix (sonnet).
📄 Full reviews: `2026-12-24-second-host-slot-floor.reviews.md`.
**Changed by review:** the environment can only turn the floor off; the switch shows its own source; one phase carries rule and switch.
**Verdicts:** round 1: 6 approve-with-changes; round 2: 3 approve, 3 approve-with-changes; 3 carried; words 1173 → 1479 (×1.26); merge 1. ⚠ codex: usage limit.

## Picture

```
 today                          after this plan
 -----                          ---------------
 job 2 --> load < limit?        job 2 --> 60 s since the last grant?
             |                              |
             +-no--> waits                  +-no---> as today: waits
             +-yes-> slot 2                 +-yes--> memory normal?
                                                       |
 job 3 --> load < limit?                               +-yes-> slot 2
           (unchanged)                                 +-no--> load < limit?
```

A second job used to wait for the load to fall; after this plan it takes slot 2 once the ramp has passed; under memory pressure it still has to pass the load test.

## Goal

On a machine kept busy by work the queue does not own, two heavy jobs run at once instead of one. On 2026-12-23 one slot was held for 92% of busy slot time while others waited, because `load1` stood far above `cores + 4 × holder jobs`. The decision is the ticket's (ADR-0080, option 1 of the grey-tent ticket).

## Non-goals

- The cap, the 60 s ramp, the width and the third holder's load test do not change.
- `greengate.hostSlots N` (fixed) does not change: it has no load test.
- No new journal fields for CPU share, memory level or CPU speed limit: that is the obtuse-zephyr ticket, which reuses the memory reader added here.
- relais is not edited here. Its queue gets the rule and the switch when it updates the crate, with the edits the Decision log names.
- No release in this PR: it goes out with the next greengate release. The measurement a week after that install is a leftover of this ticket.

## Code review

- greengate: backend, lang:rust, unix (tui left out: one queue reason and one doctor word, no layout)

## Behaviour

Automatic sizing only (`greengate.hostSlots` unset). The head of the line, when its slots are free:

1. No slot held: admitted, as today.
2. `load1` below the limit and the ramp passed (or skipped by a sibling): admitted, as today.
3. New, the floor of 2: admitted whatever `load1` says when all hold:
   - at least one slot is held, and the grant makes at most 2 held slots (`held + weight <= 2`), so a job of weight 2 does not use it;
   - 60 s have passed since the last admission. A sibling's ramp exemption does not count here: at a high load one commit's checks are spaced too;
   - memory pressure reads `normal`.
4. Otherwise it waits.

**Memory pressure** is one reading, `memory_pressure() -> Option<MemoryPressure>`, with `Normal`, `Warning` and `Critical`:

- macOS: `kern.memorystatus_vm_pressure_level` through `sysctlbyname`: 1 normal, 2 warning, 4 critical, anything else unreadable. It needs no root and spawns nothing.
- Linux: `/proc/pressure/memory`, the `some` line's `avg10`: at or above 10 (some task stalled on memory for a tenth of the last 10 s) is `Warning`, else `Normal`. The 10 is chosen, not measured. Linux never says `Critical`.
- Elsewhere, or when it cannot be read: `None`. The floor is then closed and the load test stands, which is today's rule: a guard that cannot see does not open the slot.

**What a waiter says.** `WaitReason::Memory`, when only the memory guard keeps the second slot shut: `memory pressure warning, load 31.0 >= 14`. When only the ramp does, `one new holder per minute` (today it would say the load). When the ramp and memory both do, `Memory`. An unreadable pressure, the switch off and a third holder keep the load line. Waited time under it is `memory_ms` in an admitted journal row, and `memory` a value of `reason`.

**The switch.** `git config --global greengate.hostSecondSlot 0` turns the floor of 2 off; `1` or unset leaves it on. `GREENGATE_HOST_SECOND_SLOT=0` turns it off for one process. As for `hostPromote`, the environment can only turn it off: a `1` never undoes a host `0`, so a session cannot undo a rollback. The git key is read as the other host keys are: `--global` or `--system` only, a repository value warned about and ignored, an invalid value warned about and the default used. `resolve` turns it into the sizing, a new `Sizing::AutoLoad` ("automatic, every further slot takes the load test"), so a client that passes on `HostSizing.slots`, as relais does, honours it. `HostSizing` also says what turned it off (`second_slot_off: Option<OffBy>`); `slots.source` stays that of `hostSlots`.

With the switch at 0, `greengate doctor` adds `host second slot: off (<source>)` under `host slots: auto (detected)`, and `greengate slots` adds the same line under its header. `greengate slots` adds `memory pressure: warning` (or `critical`, `unreadable`) when the floor is on and the level is not `normal`. Each line fits 80 columns; `--json` does not change.

**Mixed clients.** Each waiter applies its own binary's rule, and only the head is asked. Until relais updates the crate, a relais job at the head still waits for the load, and holds back those behind it.

## Phases

- [x] Phase 1: the memory reader and the admission rule: `crates/greenharness-slots/src/memory.rs`, `crates/greenharness-slots/src/lib.rs`. `sysctlbyname` for an `i32` becomes one helper shared with `hw.physicalcpu`. `Probe` gains `memory`; tests drive it, never the host's, and the existing tests built on `..w.probe()` set it. With it, the switch: `crates/greenharness-slots/src/host.rs`, `crates/greengate-runtime/src/config.rs` (the key-name drift test), `crates/greengate-runtime/src/slot_cmd.rs` (doctor and `slots`), `crates/greengate/tests/it/migrate.rs` (doctor output).
- [x] Phase 2: docs and record: `docs/configuration.md` (the key, and the stale "below the core count" sentences), `docs/host-slots.md`, `adr/0022-waits-end-on-a-stalled-line.md` (an amendment, as its five earlier ones), `adr/HEADS.md`, `changes/exact-plow-second-host-slot.md`, `docs/programmes/follow-ups/exact-plow-admit-a-second-host-slot-at-a-floor-of-2-with-a.md` (Resolution, closed).

## Decision log

- 2026-12-24: the switch is its own key, not a value of `greengate.hostSlots`, because `hostSlots N` means "no load test"; decided-by: agent (ADR-0080).
- 2026-12-24: unreadable pressure closes the floor; decided-by: agent (ADR-0080). Memory is the risk the guard exists for.
- 2026-12-24: ADR-0022 is amended rather than replaced: the decision key keeps every other clause, and its five earlier changes were amendments; decided-by: agent (ADR-0080).
- 2026-12-24: `WaitReason`, `WaitedBy`, `Probe` and `Sizing` gain public members in a minor version, as `own_held` and the journal fields did. This breaks relais's build when it resolves the newer crate: a lock update, or a build without `--locked` once greengate is released (its requirement is `"6.13"`): `doctor/machine.rs` matches `Sizing` twice and one `cli/slots` test builds a `Probe`. Kept on purpose: `relais slots` computes `shut` from the load by itself and must learn the floor in that same update; the compiler then says where. `Probe` becomes `#[non_exhaustive]` in the same break (callers start from `Probe::now()` and set fields), so a later field breaks no client. The relais ticket is a leftover of this one, to land before the next greengate release; decided-by: agent (ADR-0080).

## Rollback

`git config --global greengate.hostSecondSlot 0`, no reinstall. Checked a week after install from `waits.jsonl`, shared holds rebuilt from `granted_ms` + `held_ms`. Trigger: the median `held_ms` of a gate in shared holds passes twice its median alone at a like load (the nearest row within 3 min), or swap thrash is seen while two jobs hold. The journal has no pressure during a hold until obtuse-zephyr lands; until then `memory_ms` above 0 says that pressure rose while a job held.

## Verification

- Crate tests, each with a given `Probe`: one held + load 300 + normal + 60 s: granted. At 59 s: waits, `Ramp`. `Warning` and `Critical`, at 59 s and at 60 s: waits, `Memory`, and granted once the load is under the limit. `None`: waits, `Load`. Two held + load 300 + normal: waits, `Load`. Weight 2 beside one held: waits, `Load`. A sibling 1 s after the grant at load 300: waits. `Sizing::AutoLoad` + load 300 + normal: waits, `Load`.
- Journal: a waiter polled under `Warning` at load 300, then granted, writes `memory_ms` and `"reason":"memory"`.
- Resolver tests: unset, `1`, `0` (git global, system, env), env `1` over a global `0` (stays off), a repository value, `2`, and `0` beside `hostSlots 3` (stays fixed).
- Reader tests: the level mapping, the PSI text (below, at, above 10, garbage), and a live read through `Probe::now()`: `Some` on macOS, and on Linux whenever `/proc/pressure/memory` can be read.
- Driven: with the built binary, a scratch `GREENHARNESS_SLOT_DIR` and `GREENGATE_HOST_CORES=4` (2 slots, limit 12, while the host's load is above 12), start one `slot run -- sleep 150`, then a second `slot run --max-wait 90`: the second starts about 60 s after the first. The same with `GREENGATE_HOST_SECOND_SLOT=0`: it exits 75 naming the load, and its command never ran.
- `greengate doctor` and `greengate slots` with the switch at 0 print the new line, and name git config when the environment says `1` over a global `0`.
- A week after install (leftover): the share of busy slot time with one slot held while a job waited, against 92% on 12-22 and 12-23, and deferred plus timed-out waits, against 285 of 473 on 12-23.
- `cargo test -p greenharness-slots`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `scripts/check-no-deps.sh`.

## Verification results

- relais run-6635a2625d06b-c900: accepted; fmt, clippy, the full test suite, `scripts/check-no-deps.sh` and the four other checks of the default profile passed. Every crate, resolver and reader test listed above is in it.
- Driven, built binary, scratch slot directory, `GREENGATE_HOST_CORES=4` (limit 12), load held at 30 with niced `yes`: expected a start at about 60 s; the second job ran after 58 s (`ramp_ms` 57977, exit 0).
- The same with `GREENGATE_HOST_SECOND_SLOT=0`: exit 75 after 90 s, `load 30.4 >= 12`, empty stdout, its command did not run. A first pair ran at load 11.4, under the limit, and proved nothing.
- `greengate doctor` with the switch at 0: `host second slot: off (GREENGATE_HOST_SECOND_SLOT)`; `slots` prints the same line. The test `doctor_and_slots_name_what_turned_the_second_slot_off` covers `1` over a global `0`.
- Memory pressure above normal was not driven on the host: only the tests cover it.

- After the review fixes: the crate's 176 tests, `slot_cmd`, `slot_run::` and `migrate::` pass, clippy and fmt are clean.

## Implementation review

- implementation-review (opus): approve after two deltas; fixed: `slots` in the new test on Windows, a `_` arm, waiter names, an untested line, stale comments.
- code-review backend (sonnet): approve; fixed: `holds-until:` on the Linux threshold, the same test.
- code-review lang:rust (sonnet): approve; fixed: `HostSizing` and `WaitedBy` are non-exhaustive too.
- code-review unix (sonnet): approve; fixed: the warnings' `Fix (off):` label.
- deliberate: the relais update and the measurement a week after install are filed by the programme's fold, not by this session.

<!-- panel: repos=greengate adds=contract reviewers=architect,backend,lang:rust,po,tui,unix body-sha=83b66073a342 -->
