---
id: ADR-0022
status: accepted
decisions:
  - key: hooks.host-concurrency
    scope: hook-binary
    choice: "Every heavy job on the host (greengate's gates, relais's verification commands, and any command run through `greengate slot run`) takes host slots through one std-only crate, `greenharness-slots`. The crate counts physical cores (macOS `hw.physicalcpu`, Linux sysfs `core_cpus_list`, then `/proc/cpuinfo`), never more than the logical count, and that one count sizes the cap, the width and the load test. It also resolves the two host keys for every client, `greengate.hostCores` (1..=1024) and `greengate.hostSlots` (0..=64), from `GREENGATE_HOST_CORES` / `GREENGATE_HOST_SLOTS`, then the last `--global` or `--system` row, then the detected default, returning warnings for the caller to print. Automatic sizing (`greengate.hostSlots` unset): at most max(1, cores/2) slots; a further slot is taken only while the 1-minute load is below `cores + 4 × Σjobs(holders)`, Σjobs counting each lease's `jobs` once and `parallelism(1, cores, cap)` for a held slot with no record or a record naming none; a second slot is taken whatever the load once 60 s have passed since the last admission, while the host's memory pressure reads normal, unless `greengate.hostSecondSlot 0` or `GREENGATE_HOST_SECOND_SLOT=0` turns that off (amended 2026-12-24); when no slot is held, the first waiter is always admitted, whatever its weight; at most one new holder every 60 s. Waiters are served in ticket order, under one admission lock taken without blocking inside each caller's own deadline. An agent session may move one of its own waiting jobs ahead, up to the head, with `greengate slot promote <id> --reason <text>` (amended 2026-11-26, greengate 5.2.0): the ticket is renamed to sort earlier under the admission lock after a `promoted` line with the reason is journalled; at most 3 moves per session in a rolling 24 h, never past a job that has waited 20 minutes or more, never another session's job, and only a ticket that records its waiter (crate 5.2 or later); a refusal names its limit. A wait ends at its caller's hard ceiling, when its line has stalled, or when a poll fails after the queue was joined; nothing runs outside the queue because a wait ended, and the journal line says which in `end`. The stall rule (no admission anywhere and no change of the waiter's place for 300 s, the waiter's own marks on a monotonic clock; `GREENHARNESS_SLOT_STALL_S` is a test seam) applies to relais, whose callers are waiting at a command. A detached `greengate slot run --detach` worker keeps it too, under a 3600 s ceiling (amended 2026-12-19). A hook check has no stall window (amended 2026-11-26, greengate 5.1.1), and neither has a foreground `greengate slot run` (amended 2026-11-28): it waits in line to its ceiling, `greengate.timeout` (3600 s when 0), `greengate.warnSlotWait` for a heavy `warn` check of land's pre-stage, `slotWait` under `onBusy defer`, and defers there Skipping the queue is a choice made up front and journalled `now`: `greengate slot run --now`, and `GREENGATE_ON_BUSY=now` for one run's hook checks. `greengate slot run` exits 75 when `--max-wait` runs out, its only bound; `--on-timeout run` is refused. A holder records who it is in `holders/`. Only the process that took a slot holds it: slot descriptors are close-on-exec. A holder exports `GREENHARNESS_HOST_SLOT=held:<lease>` to what it runs, and a child skips the queue only when the crate's one reader finds that lease live: a holder record naming it, its writer alive, and its slot locked (amended 2026-11-26, greengate 5.4.0; the bare `held` older holders export is refused from greengate 6.2.0, amended 2026-11-30). Any other value queues, with one stderr line and a `marker_refused` journal row naming the reason. `greengate.hostSlots N` fixes the count with no load test, and `0` turns slots off"
    replaces: [ADR-0021]
    reason: "One holder at `jobs 2` drove the load to 12.3 by itself on a 6-core host, so a load test against the cores alone kept slots 2 and 3 shut while it ran (2026-11-22: 1 of 3 held, 5 waiting); and a budget that counted all of a wait's time in line timed out jobs whose line was moving, after which 38 checks ran unqueued in a week, some at load 400 to 563"
  - key: hooks.busy-policy
    scope: hook-binary
    choice: "`set onBusy wait|defer` in greengate.conf (or `greengate.onBusy` in git config), default `wait`: a Heavy check waits in line, with no stall end (5.1.1), up to `greengate.timeout` (3600 s when 0), and defers to CI when the timeout runs out; under `defer`, a Heavy check whose slot does not free within `set slotWait` (default 60 s) while this greengate holds no slot defers, and one whose sibling in this process holds a slot waits as `wait` does. A heavy `warn` check of land's pre-stage waits in line, with no stall end, up to `greengate.warnSlotWait` (600 s, never above the timeout), then defers. A deferred check is not run, never blocking, no stamp, never attested, so CI runs it; the push twin of a gate deferred at commit defers too. `GREENGATE_ON_BUSY` (`wait`, `defer`, or `now`, which runs every heavy check of that run unqueued at once, journalled `now`) overrides the file for one run; `now` is refused in the file and in git config, so no committed setting skips the queue"
    replaces: [ADR-0013]
    reason: "The person decided on 2026-11-22 (host-slot-admission t03) that a stalled check defers to CI and that not waiting is an explicit up-front choice: the unqueued fallback of ADR-0009 and ADR-0013 added load to a host that was already jammed"
  - key: hooks.gates-before-connection
    scope: hook-binary
    choice: "A heavy push gate — a scoped pre-push gate the pushed range touches (`dispatch::scoped_push_gates`) — never runs while git holds the remote's connection open, unless the machine asks for it. `amont.pushGates` is `refuse` by default: the pre-push hook asks one shared decision (`decide`: a push stamp or cluster token on every tip, a recorded non-pass completion, a commit-time pair gated or deferred, a twin proved on the cluster) for each owed gate, and if any would have to run it prints the gates and the commands that run them first (`amont land`, `amont rehearse --wait`; `git config amont.pushStamps true` instead when stamp reuse is off) to stderr and exits 1 before any gate starts, without waiting for a background rehearsal. `inline` runs them in the push, as amont did before 2.0. `amont land` runs a pre-stage before every `git push` attempt: it fetches a remote tip the clone lacks or refuses, refuses when stamp reuse is off and gates are owed, and otherwise runs a child `amont rehearse --wait` told the push's real ref line (`AMONT_LAND_PRESTAGE`), whose stdout goes to land's stderr; a failing gate or a pre-stage that cannot run refuses with nothing pushed, a signal ends land `interrupted`. Its push carries `AMONT_LAND=<sha> <remote tip>`, read once and removed; that hook refuses anything still owed, printing `amont-land: remote-moved` when the range's remote side is not the pre-stage's and `amont-land: evidence-missing` otherwise, and land matches those sentinels. Gates that completed without passing (a warning, an unavailable tool, a deferral on a busy host) are recorded per tree in `refs/notes/amont-gate-done`, never as a stamp or an attestation, written under the same clean-content condition as push stamps and only with stamp reuse on. A completion record names how the gate ended and answers only while it should: a warning for good, a failure under `warn` severity while the gate is still `warn`, an unavailable tool for an hour, a gate deferred because its wait for a host slot ended (ADR-0022: in a rehearsal or land's pre-stage too) for an hour, so land's push does not refuse it and CI runs it. A rehearsal never cancels land's pre-stage (recorded as `kind=prestage` in its state) and the pre-stage never cancels a rehearsal: either waits for the other, for at most three hours. The dependency audits leave the connection too: wherever one runs on the pushed content its report is recorded in `refs/notes/amont-audit` (local, never pushed), keyed by the lockfiles' blobs for a branch push and by the tree for a `v*` tag, and a push with a fresh record (`amont.auditMaxAge`, 24 h; one hour for a report that could not check) replays it against today's waivers and the push's stakes; otherwise the audit is owed like a heavy gate. `amont land --tag <name>` pre-stages and pushes one tag, refusing one already on the remote, and a refused bare tag push names it. An unwalkable push range counts every tracked file as changed. Deletions owe nothing; rehearsal snapshots never refuse"
    replaces: [ADR-0018]
    reason: "A gate that defers in land's pre-stage records nothing, so land's own push would refuse it as missing evidence: deferring to CI must leave the push able to reach CI"
---
# 0022 — a stalled wait defers; admission counts the holders

Plan: [`docs/plans/2026-11-23-admission-counts-holders-stalled-waits.md`](../docs/plans/2026-11-23-admission-counts-holders-stalled-waits.md).
Programme: `docs/programmes/host-slot-admission` (tickets t01, t02, t03).

Replaces ADR-0021's `hooks.host-concurrency`, ADR-0013's `hooks.busy-policy`
and ADR-0018's `hooks.gates-before-connection`. Each keeps everything its
record decided except the clauses named below. It amends the lineage that
began with ADR-0009 ("a slot that never frees runs the check unqueued with a
note"), which ADR-0013 had carried on as `onBusy wait`. It takes effect with
the greengate 5.0.0 install.

## Context

On 2026-11-22 `greengate slots` showed 1 of 3 slots held, load 12.3, 5
waiting. The one holder, greengate's integration suite, kept the load above
the core count by itself, so the load test (`load1 < cores`) never opened
slots 2 and 3. The journal since 2026-11-21 18:00 held 38 timeouts, 50
deferrals and 29 unqueued runs, some started at load 445 to 563.

## Decision

- **Admission counts the holders.** A further slot is taken while
  `load1 < cores + 4 × Σjobs(holders)`. The 4 is t01's measurement: one
  holder at `jobs 2` measured 12.3 against an idle baseline of about 4, so
  (12.3 − 4) / 2 ≈ 4 per job. One holder at `jobs 2` gives a limit of 14 on
  6 cores, which admits the second job. Outside load of 300 with two holders
  gives 22, which still holds it back. The floor, the cap and the ramp stay.
- **A wait ends on a stalled line.** A wait ends after 300 s with no
  admission anywhere and no change of the waiter's place. A budget no longer
  ends a wait while the line moves; the caller's hard ceiling still ends it.
  Hook path, amended 2026-11-26: see the Amendment below, a hook check has no
  stall end.
  `slot run`'s `--max-wait` stays hard, because the Bash tool kills a command
  at 120 s, and `onBusy defer`'s `slotWait` stays hard, because a deferral is
  the repository's own choice.
- **Nothing runs unqueued because a wait ended.** A hook check defers to CI,
  and `slot run` exits 75. In a rehearsal or land's pre-stage, a deferral is
  recorded as an hour-long completion, so land still pushes and CI runs the
  gate.
- **Skipping the queue is said up front.** `slot run --now`, or
  `GREENGATE_ON_BUSY=now` for one run, is journalled `now`. It is never set
  from a committed file.
- **relais** applies the same stall rule to its verification commands. Its
  own budget record, relais's `execution.resource-budgets`, is amended in the
  relais repository.

## Amendment 2026-11-26: a hook check has no stall end

Plan: [`docs/plans/2026-11-26-hook-waits-no-stall-end.md`](../docs/plans/2026-11-26-hook-waits-no-stall-end.md).
Programme `docs/programmes/host-slot-admission`, tickets t17 and t18. It takes
effect with greengate 5.1.1.

In the 13.4 h after the 5.0.0 install, hook deferrals ran at 141.8 per 12 h
against a baseline of 31.8 (4.5×, past the plan's 2× rollback rule). 75 of the
158 were `"end":"stalled"`. A commit or a push can wait as it did before 5.0;
the stall end suits a command someone watches (`slot run`, relais). So the hook
path (`onBusy wait`, land's pre-stage `warn` gates, `onBusy defer`'s sibling
extension) waits to its ceiling and defers there. Nothing else changes:
`slot run` keeps its stall end and exit 75, `--now` and `GREENGATE_ON_BUSY=now`
stay, relais stays on the crate's stall rule.

Ceilings stay deferrals, never unqueued runs: "nothing runs outside the queue
because a wait ended" holds, and so does greenbelay's `heavy-build-unqueued`.
Of the 261 ceiling deferrals counted since the 5.0 install, 229 ended at the
60 s `slotWait` (a deferral since ADR-0013), 18 at 0 s and 14 at the 600 s
`warnSlotWait`; none ended at `greengate.timeout`.

Consequences: a hook check beside a stuck holder can now wait up to
`greengate.timeout`, so the roll-up's first command is labelled `wait for a
slot, up to greengate.timeout:` and the ceiling cause names the setting. The
`now` skip stays offered. Rollback: reinstall 5.1.0 and note it here.

## Amendment 2026-11-26: a session may move its own job ahead

Plan: [`docs/plans/2026-11-26-agent-moves-own-job-ahead.md`](../docs/plans/2026-11-26-agent-moves-own-job-ahead.md).
Programme `docs/programmes/host-slot-admission`, tickets t05 (mechanism), t06
(rules, the person's decision) and t13 (build). It takes effect with
greengate 5.2.0.

The person asked for an agent to be able to reorder the queue. "Served in
ticket order" stays: a move changes the order by renaming a ticket within
`queue/` to an earlier name, under the admission lock, and every reader of
the queue already reads it under that lock. A waiter now finds its ticket by
the inode of the file it holds, so it reads its true place after a rename.
The rules are t06's: own session only, up to the head, a reason journalled as
a `promoted` line, 3 moves per session per rolling 24 h, and an age floor of
20 minutes no move passes, so a long waiter is never starved. relais's
coordinator queue is not reordered; its host-slot waits are, once it links
crate 5.2.

Consequences: `waits.jsonl` gains `promoted` and `promote_refused` lines
(no `waited_ms`), and a rotation must keep 24 h of `promoted` lines. A
passed waiter's stall clock counts its move back as a change of place.
Rollback: reinstall 5.1.1, and note it here.

## Amendment 2026-11-26: the held marker names a live lease

Plan: [`docs/plans/2026-11-26-held-marker-names-live-lease.md`](../docs/plans/2026-11-26-held-marker-names-live-lease.md).
Programme `docs/programmes/host-slot-admission`, tickets t10 (research) and
t15 (build). It takes effect in three releases of greengate and relais each:
5.4.0 reads both forms, 6.0.0 writes the new one (5.5.0 shipped the paced wait
between them, and 5.6.0 never shipped), and a later release refuses the bare one.

Before, greengate treated any non-empty `GREENHARNESS_HOST_SLOT` as "my
parent holds a slot", and relais exactly `held`, so an inline
`GREENHARNESS_HOST_SLOT=held greengate slot run -- cargo test` skipped the
queue unseen. Now a holder exports `held:<lease>`, its lease id
(`<pid>-<seq>`, already in every holder record), and the crate's one reader,
`held_marker`, admits a child without queueing only when a record names that
lease, its writer is alive, and one of its slots is locked (probed under the
admission lock when it is free). Ancestry is not checked: relais's
coordinator keeps a group's tokens without being its ancestor. The records
stay readable, so a copied live id still passes: this stops habit, not a
determined agent. A refused marker queues like none, with one stderr line and
one `marker_refused` row (no `waited_ms`, a `reason`, `ppid`) per process.

Consequences: test fixtures escape the real queue with slots off
(`GREENGATE_HOST_SLOTS=0`), never a bare marker. A refused legitimate child on
the hook path waits to `greengate.timeout`, so the first `dead_pid` or
`slot_free` refusal after an install triggers a rollback. Rollback: greengate
first, to the previous minor; relais never below its first t15 release while
greengate 5.5 or later is installed.

## Amendment 2026-11-28: `slot run` has no stall window

Plan: [`docs/plans/2026-11-28-slot-run-waits-to-max-wait.md`](../docs/plans/2026-11-28-slot-run-waits-to-max-wait.md).
Programme `docs/programmes/host-slot-admission`, ticket t21. It takes effect
in the greengate release after 6.0.0.

The stall window is applied only when it is shorter than the ceiling, and the
default `--max-wait` is 90 s, so on `slot run` it fired only against a caller
who passed `--max-wait` above 300 on purpose and ran it in the background.
"The stall end suits a command someone watches" did not hold: a watched
command cannot reach 300 s. In 26 h of the journal (2026-11-27 11:22 to
2026-11-28 13:37 CET, greengate 5.4.0) 37 `slot run` waits ended
`"end":"stalled"` after 300 to 998 s (median 391 s); 36 were followed by
another `slot run` of the same session within 30 minutes, which joined at the
back of the line. Every one sat behind a holder that held 15 minutes or more
(28 behind one past 30 minutes), and none of those holders was wedged: each
was released. So `slot run` takes `WaitBounds { window: None }` as the hook
path does, and waits to `--max-wait`. A `--stall <s>` flag was not added: no
caller has asked for an end earlier than its own `--max-wait`. relais keeps
the crate's stall rule; the crate does not change.

Consequences: a long `--max-wait` behind a holder that never exits waits to
its ceiling (up to 3000 s in the lesson's case) instead of 300 s.
`GREENHARNESS_SLOT_STALL_S` is ignored by `slot run`. Rollback: reinstall the
previous greengate and note it here; trigger: a `slot run` wait over 30
minutes whose holder's command never exited. Check 24 h after install:
`slot run` rows with `"end":"stalled"` are 0, and same-session retries within
30 minutes of an exit 75 fall from 36.

## Amendment 2026-11-28: relais stalls at its admission budget

Programme `docs/programmes/host-slot-admission`, tickets t32 (decision) and
t33 (build, relais). It takes effect in relais's release after 0.96.1.

relais keeps the stall rule, but its window is no longer the crate's 300 s:
it is the run's `admission_wait_seconds` (1800 s by default, at least 300 s; a wait with no run around it keeps 300 s),
recorded in relais's ADR-0015. In the week to 2026-11-28, 30 relais runs
blocked on the 300 s stall, 20 at the head of the line, and in 8 of the 12
cases the journal still held someone was admitted within 10 minutes. relais
does not take `window: None` as `slot run` did, because its other bound,
`total_seconds`, is hours long. `GREENHARNESS_SLOT_STALL_S` still overrides
relais's window. The crate does not change.

## Amendment 2026-12-19: a detached `slot run` worker stalls

Plan: [`docs/plans/2026-12-19-detached-slot-run-ends-on-stall.md`](../docs/plans/2026-12-19-detached-slot-run-ends-on-stall.md).
Programme `docs/programmes/follow-ups`, ticket f70. It takes effect in the
greengate release after 6.19.0.

host-slot-admission t41 (2026-12-18) found a detached worker (`slot run
--detach`, t39) that ended `exited 75` at its fixed 1800 s ceiling at `1
ahead`, while 6 hook waits were admitted during its wait: the line was
moving. Admitted waits reached 2043 s on 2026-12-17 (4 of 263 over 1800 s).
The 2026-11-28 amendment took the stall window off `slot run` because a
foreground caller is a session that retries, and its retries joined the back
of the line. A detached worker has no caller at a terminal: it is the case the
stall rule was written for. So a worker (`GREENGATE_SLOT_DETACHED` set) takes
the crate's 300 s window, and `GREENHARNESS_SLOT_STALL_S` as its test seam,
under a ceiling of 3600 s, a safety bound that a moving line reaches only
past an hour. A foreground `slot run` keeps `window: None`.

Consequences: a worker behind one long holder, with no admission anywhere for
300 s, ends `exited 75` with `no progress in the host slot line for 300s`
where it used to wait to 1800 s, and its caller reruns it. Rollback: reinstall
the previous greengate and note it here; trigger: detached rows with
`"end":"stalled"` followed by a same-session rerun in most cases. A count of
detached rows by `end` a week after the release is a follow-up ticket.

## Amendment 2026-12-24: a second slot whatever the load

Plan: [`docs/plans/2026-12-24-second-host-slot-floor.md`](../docs/plans/2026-12-24-second-host-slot-floor.md).
Programme `docs/programmes/follow-ups`, tickets grey-tent (the measure and
the options) and exact-plow (the build). It takes effect in the greengate
release after 6.25.0.

`load1` counts work the queue does not own. On 2026-12-22 and 12-23, 92% of
busy slot time had one slot held, and over 12-12 to 12-23 the load was under
the limit of 14 for 9% of the time a job waited beside one holder. No moderate
limit opens the slot: 27% of that time was under 30. So "outside load of 300
still holds it back" no longer holds for the second slot. The head of the line
takes it once 60 s have passed since the last admission, when the grant makes
at most 2 held slots and memory pressure is normal. A sibling's ramp exemption
does not apply to it. The third slot keeps the load test, and the cap and the
ramp stay.

Memory is the guard because it is the real risk of a second build: the host
had 13.4 of 15.4 GB of swap in use on 12-23. Pressure that cannot be read
closes the floor. The 10% of the Linux reading is chosen, not measured.
`greengate.hostSecondSlot 0` turns the floor off; the environment can only
turn it off.

Consequences: two holders each run slower at a high load, by an amount no
row measures yet (no shared hold exists at load 50 or more). `waits.jsonl`
gains `memory_ms` and the reason `memory`. The crate gains
`Sizing::AutoLoad`, which breaks a client that matches `Sizing` exhaustively.
relais keeps the load test until it updates the crate, and its job at the head
holds back those behind it until then. Rollback: `git config --global
greengate.hostSecondSlot 0`, no reinstall; trigger: the median `held_ms` of a
gate in shared holds above twice its median alone at a like load, or
`greengate slots` reading `memory pressure: critical` while two jobs hold.

## Consequences

- On a jammed host, a commit's heavy checks, and a land's pre-stage gates,
  defer to CI where they used to run unqueued after the timeout. The
  deferral roll-up offers the command that waits first, then
  `GREENGATE_ON_BUSY=now`; it offers `set onBusy wait` only after a `slotWait`
  deferral, because a stall defers under either policy.
- `waits.jsonl` gains `end` (`stalled`, `ceiling`, `io_error`) and the `now`
  outcome, and `holder_jobs` counts a record with no `jobs` as one slot's
  width, as the load test does.
- A `deferred` completion is read by greengate 5.0 and later. An older
  binary does not know the word, so its push refuses the gate as missing,
  which fails closed.
- Rollback: reinstall greengate 4.13, and note it here. relais can stay on
  the 5.0 crate.
