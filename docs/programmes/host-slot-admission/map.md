+++
status = "done"
approved = "2026-12-13"
+++
# Host slots: a fair, measured queue

## Destination

On this machine, all three host slots fill whenever outside load allows (the
physical-core cap stays). A job never times out while the line ahead of it is
moving. Nothing heavy runs outside the queue. An agent can move urgent work
ahead, with a reason that is journalled. All of this is shown on one workday of
`waits.jsonl`, in greengate and relais alike.

## Notes

- Repositories: amont (greengate, and the `greenharness-slots` crate both tools
  link; holds this map) and relais (its coordinator and setup steps take slots
  through the same crate). Every session reads the `worktree-task`,
  `merge-when-green` and `diagnosing-bugs` skills.
- The physical-core cap is decided and stays: 6 holders × 2 jobs on 6 real cores
  drove load to 30–55 (plan "Host slots count physical cores", 2026-11-10; cap 3
  × 2 jobs on the i7-9750H). Tickets change admission, not the cap.
- Related decisions: ADR-0009 (wait, then run unqueued), ADR-0013 (a busy host
  defers), ADR-0014 (one host slot queue). Resolve them with aval before
  proposing to change them.
- Evidence, 2026-11-22 (session f06): `greengate slots` showed 1 of 3 held, load
  12.3, 5 waiting: the one holder, greengate's integration suite, kept load above
  6 by itself, so the load test (`greenharness-slots/src/lib.rs`, `poll_with`:
  `load1 < cores`) never opened slots 2 and 3. Since 2026-11-21 18:00 the journal
  (`/tmp/greenharness-slots-501/waits.jsonl`) holds 232 rows: 103 admitted, 50
  deferred, 38 timeout, 29 unqueued (8 `cargo-test` and 6 `clippy` among them,
  started at load 445–563). Load peaked at 635 between 21:00 and 23:59 that
  night, with 17 Claude sessions (10 GB) and 4.5 of 6 GB of swap in use.
- The person (2026-11-22): a queue can time out while it is only waiting in line
  as normal; agents have been seen running heavy work outside the queue;
  sometimes not waiting was what they wanted; the feature they would like is
  for the agent to reorder the queue.
- A ticket's branch is `fix/hsa-<id>` (or `docs/hsa-<id>`): amont's branch
  pattern refuses `prog/<slug>/<id>`. That branch is the in-flight signal.

## Decisions so far

- [Admission stops counting the holders' own load](t01-admission-load-rule.md): admit while `load1 < cores + 4·Σjobs(holders)`; the floor and the cap stay.
- [A wait times out only when the line stops moving](t02-no-timeout-in-a-moving-line.md): a wait ends after 300 s with no admission and no position change; the old budgets become a ceiling. 14 of the 38 recent timeouts would have been saved.
- [How heavy work gets past the queue](t04-heavy-work-outside-the-queue.md): 148 bare heavy commands advised in 7 days (greenbelay); 38 unqueued fallbacks; a hand-set held marker is unchecked.
- [How the queue could be reordered safely](t05-reorder-mechanism.md): rename the ticket to an earlier name under the admission lock; a waiter finds its ticket by `pid-seq` first.
- [A relais run keeps its place between setup steps](t07-relais-setup-keeps-its-place.md): one lease for the whole setup.
- [What a check does when its wait ends](t03-unqueued-fallback.md): a stalled hook check defers to CI and `slot run` exits 75; not waiting is an explicit, journalled up-front choice (amends ADR-0009). The person's decision.
- [Who may move a job ahead, and how far](t06-who-may-reorder.md): own session's jobs only, to the head, with a journalled reason; 3 moves per session per day, never past a job waiting 20 min or more. The person's decision.
- [The journal records holders and hold time](t09-journal-holders-and-hold-time.md): every wait line carries `holders` and `holder_jobs`, and every dropped lease leaves one `released` line with `held_ms`, written by the crate (greenharness-slots 4.13.0).
- [A hand-set held marker skips the queue](t10-held-marker-is-trusted.md): never set by hand in 7 days; the real hole is an inline marker on `amont slot run` or `git commit`. The marker becomes `held:<lease>`, checked live by one shared reader; a forged one queues with a journalled line. Build: t15.
- [The journal holds up a day after the 4.13 install](t14-journal-measure-after-install.md): met the plan's `## Measure`; p95 of `waited_ms` 1.23× baseline, no rollback.
- [The journal 24 hours after the 5.0 install](t17-count-after-5-0-install.md): hook deferrals were 4.5× baseline (141.8 per 12 h against 31.8), past the 2× trigger. The person chose a narrow fix over a revert: 5.0, relais 0.83 and greenbelay 6.15 stay. Plan: t18.
- [Build: admission counts holders, waits end on a stalled line](t11-build-admission-and-waits.md): shipped in greengate 5.0.0, relais v0.83.0 and greenbelay 6.15.0; the hook path narrowed in 5.1.1 (t18); its measure is t19.
- [Hook waits end at the ceiling, not on a stall](t18-plan-hook-stall-narrow-fix.md): greengate 5.1.1 (5.1.0 was already out) gives a hook check no stall window, so it waits to its ceiling and defers there; `slot run`, `--now`, `holders` and relais stay on crate 5. Ceiling deferrals stay deferred (229 of 261 are `onBusy defer`'s 60 s `slotWait`; only 14 were unqueued before 5.0). ADR-0022 amended. The 24 h count is [t19](t19-count-after-5-1-1-install.md), and the plain 2× rule may still fire on `slotWait` rows.
- [Build: an agent can move a job ahead](t13-build-reorder.md): `greengate slot promote <id> --reason …` (5.2.0) moves a session's own waiting job up to the head under t06's limits, journalled `promoted`; a waiter finds its ticket by inode, and `slots` lists the queue. relais's jobs become movable only once it links crate 5.2, and under its `run_id` session.
- [Build: one host slot lease for a relais setup](t12-build-relais-setup-lease.md): relais v0.90.0 keeps one host slot across a setup's steps (relabelled per step, held marker exported); the test shows one `slots::take` for 3 steps and one admission-budget spend. The slot is given back before any coordinator wait, so a contended coordinator still re-queues per step.
- [The queued heartbeat names the ceiling and the way out](t20-queued-heartbeat-names-ceiling.md): `queued 1m00s … defers to CI in at most 59m00s (greengate.timeout); skip the queue: rerun with GREENGATE_ON_BUSY=now`, and the roll-up label carries the resolved length (`up to 1h00m`). Hook waits in the first 22 h of 5.1.1: p95 896 s, max 1104 s, so the line was needed. Not done: each check's own bound (60 s `slotWait`, 600 s `warnSlotWait`).
- [The journal 24 hours after the 5.1.1 install](t19-count-after-5-1-1-install.md): held. Over 26.3 h under 5.2.0–5.4.0 (5.1.1 alone ran 5 h and rotated out), 0 stalled hook rows, 0 rows without `holders`; hook deferrals 37.5 per 12 h beside 31.8. Hook wait rows halved (113.8 per 12 h beside 227); whether that is Ctrl-C aborts is t08's question. `slot run` ended 37 of 132 waits on a stall (t21).
- [`slot run` waits to its `--max-wait`](t21-slot-run-waits-past-a-stall.md): no stall window and no `--stall` flag (ADR-0022 amended 2026-11-28). The stall fired only on an explicit `--max-wait` above 300 s; 36 of 37 stalls re-queued at the back, all behind holders of 15 min or more. Ships after 6.0.0.

- [An off switch for `slot promote`](t23-promote-off-switch.md): `greengate.hostPromote 0` (or `GREENGATE_HOST_PROMOTE=0`, off-only) refuses every move with `refused (off)`, a `set by:` line and one `promote_refused` row carrying its `source`; shipped in greengate 6.0.0 and live-checked 2026-11-28; the t13 plan names it as the rollback.

- [Can an agent move its own relais job ahead?](t24-relais-jobs-can-be-moved.md): yes; a relais host-slot job belongs to the Claude session that dispatched its run (not the run id), so that session alone can `slot promote` it; relais already links crate 5.5. Unattributed runs keep the run id and stay unmovable.
- [Build: the held marker names a live lease](t15-build-held-marker-lease.md) (in progress): readers accept `held:<lease>` (greengate 5.4.0, relais v0.94.0); writers emit it (relais v0.96.0, greengate 6.0.0); phase 3 refuses bare `held` (greengate 6.2.0 and relais v0.98.0, installed 2026-11-30). It closes after its one-day refusal count, from 2026-12-01 06:31 CET.
- [A land rehearsal's dependency install takes a host slot](t28-rehearsal-bootstrap-queued.md): yes, as one heavy `snapshot-prepare` job in greengate's rehearsal worker, which today runs the install with no slot (`rehearsal.rs:1041`); the first gate re-queues after it. Build: t30.
- [The promote switch is an argument of the crate's promote](t29-promote-switch-in-crate-api.md): not before the next major; relais pins crate 5.5 and no other caller promotes, so the caller's duty stays with a doc line (t31). The witness argument comes with the workspace's next major.
- [Release: `slot run` waits to its `--max-wait`](t25-release-after-6-0-0.md): greengate 6.1.0 (#557, tag on f384b3c8), installed here 2026-11-28 20:05 +0100; the live check was not staged (a full line would starve the host), the `--help` text and the `a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall` test stand in. t26 counts from the install.
- [Build: a rehearsal's snapshot prepare takes a host slot](t30-build-snapshot-prepare-slot.md): one heavy `snapshot-prepare` job around the worker's prepare, released before the gates; it waits as the gates do, so `defer` and `now` do not reach it, and only `greengate.timeout` ends it with a busy-host error. A prepare with nothing to install files no row. Ships after 6.1.0.
- [The caller's duty is written where the caller reads it](t31-promote-caller-duty-doc.md): docs only (greenharness-slots 6.0.0 `promote_in*` and `promote_off`, and the `slot_cmd.rs:71` comment); no release.
- [Live-check that a relais job belongs to its session after v0.96.1](t27-relais-session-live-check.md): yes on relais 0.96.1 and greengate 6.1.0: the waiting relais row carried this session's id, a foreign session was refused `own-session`, this one moved it to the head (`promoted`). The probe run then ended `admission_wait_exhausted` after a 300 s host-slot stall: t32.
- [Does relais's host-slot wait still end on a 300 s stall?](t32-relais-host-slot-wait-stall.md): yes; 30 of 78 `admission_wait_exhausted` blocks in 7 days were host-slot stalls, 20 at the head, the line moving again in a median of about 8.5 min. Decided: stall at `admission_wait_seconds`, not 300 s (t33). "Position 1" is 0-based; the probe's promote and stall were two leases 45 min apart.
- [relais's host-slot wait stalls at `admission_wait_seconds`, not 300 s](t33-relais-stall-at-admission-budget.md): built; the stall window is the run's admission budget (1800 s, at least 300 s), `GREENHARNESS_SLOT_STALL_S` still overrides; ships with relais's next release.
- [A killed relais waiter leaves no end row](t35-relais-killed-waiter-end-row.md): evidence only. `waits.jsonl` has no start row, so a kill leaves no row at all (the crate deletes the dead ticket silently). A cancel is `deferred` with no `end`. 0 relais waiters killed in line in 7 days of run events (84 host-slot waits; kills under 30 s are unseen). No signal handler, since SIGKILL cannot be caught and a clean path is a run unwind. t34 reruns the check after the 1800 s release.
- [relais's stall window: a next step in its message, and two edges of its setting](t36-relais-stall-window-edges.md): all three fixed in relais#659 (unreleased): the stall reason names `[resources] admission_wait_seconds` (above the window) and the variable's precedence, not `greengate slots`; the engine test takes the setting as an argument, never the environment; a non-UTF-8 `GREENHARNESS_SLOT_STALL_S` is said as bad, with its bytes.
- [greengate holders with no release row in `waits.jsonl`](t37-greengate-unreleased-holders.md): evidence only (#571): 8 of 267 admitted rows (3%) lack a `released` row, all from killed pids; the kernel frees the slot and only `held_ms` is lost. No change.
- [relais's stall message: its wording, its position, and its length](t38-relais-stall-message-wording.md): relais#660, released in v0.97.0: "once the line moves" became "later"; position stays 0-based; the whole message is pinned by a test.
- [Count `slot run` stalls 24 hours after the t21 release install](t26-count-slot-run-after-install.md): held. 0 `stalled` of 174 `slot run` rows in the 24 h after 6.1.0 (45 before it); 11 `ceiling` timeouts, each at its caller's `--max-wait` (9 on the 90 s default); same-session re-queues within 30 min fell from 36 to 9 (of 11).
- [A grant at once after an overrun spends no admission budget](t40-relais-cumulative-admission-budget.md): relais v0.108.0 (#847). The worker launch's wait starts at its first `Queued` (`LazyWait`), so a grant at once charges nothing; the coordinator queue's own exhaustion and the stall window are unchanged. The 7-day count is [t43](t43-count-relais-exhausted-after-0-108.md); the pre-`Queued` time is [t44](t44-relais-launch-pre-queued-bound.md).
- [relais's worker launch before a coordinator's first answer](t44-relais-launch-pre-queued-bound.md): evidence only (#732), no new bound. The time before the first `Queued` is one `gate.admit` call, capped by the coordinator client's 5 s `REQUEST_TIMEOUT`; a silent coordinator blocks the run `admission_unavailable` with nothing launched. Two low residuals common to every coordinator call (no connect timeout on a Linux Unix socket; the timeout is per `read`, not per line) are recorded in the ticket.

- [Count `slot run` ceilings and detached runs after the detach release](t41-count-slot-run-after-detach.md): not met. On 2026-12-17, 9 foreground `slot run` ceilings had a grant in their wait (15 on 12-10) and 1 detached worker hit its 1800 s ceiling at `1 ahead` in a moving line. Callers answer a 90 s ceiling with `now` (87 `slot run now` rows in a day, 15 detached runs in 7 days), so they must be pointed at `--detach` (greenbelay follow-ups t74); a detached worker should end on t02's stalled-line rule with a 3600 s ceiling (follow-ups f70). The line is load-bound: 137 of 149 wait ends were the load test.
- [Count relais's exhausted admission waits a week after v0.108.0](t43-count-relais-exhausted-after-0-108.md): holds (#774). 1 `admission_wait_exhausted` run in the 7 days after the install (baseline 2), class `host_slot`, with 8 overruns charged to the total only; it ended on a 1800 s stall at position 0 after the line moved for about 1.7 h, which is t33's stall rule, not a moving line spending the budget. Four runs on 2026-12-19 ended because the host slot line could not be read (ENOENT): [t45](t45-relais-slot-line-vanishes.md).
- [relais ends a run when the host slot line vanishes](t45-relais-slot-line-vanishes.md): the remover of `/tmp/greenharness-slots-501` is unidentified; relais rejoins the line up to 5 times per wait, and the `greenharness-slots` crate's `Waiter` remakes a vanished `queue/` and rejoins at the back (greengate #776), so hooks and `slot run` keep waiting too.

## Handoff

2026-12-14 CET, drained: nothing runs and nothing is ready.

Done: every build ticket for the Destination is closed. t39 (#684), t42
(greengate 6.16.0), t40 (relais v0.108.0, #847) and t44 (evidence only, #732)
closed; admission, the stall rules, reordering, the held marker, the relais
setup lease and the rehearsal's snapshot-prepare slot all ship and are
installed.

2026-12-18: t41 closed (not met; follow-ups f70 here and greenbelay t74).

2026-12-19, drained: nothing runs and nothing is ready. Every ticket is closed
except t43, which is open, not ready, and past its due date (2026-12-18).

Held, with reasons: one week-after count. It needs seven days of relais run
events after its install (relais v0.108.0, installed 2026-12-11), and the
drain did not dispatch it. Its answer is still owed: the count, the one line
per remaining exhausted run with its `waiting_for_slot` class, and a verdict
on relais against the Destination.

- t43-count-relais-exhausted-after-0-108: counts relais
  `admission_wait_exhausted` blocks a week after relais v0.108.0 (installed
  2026-12-11).

The map stays `approved`; it closes when t43 is filed. No follow-ups were filed
on this drain.

2026-12-19: t43 closed (#774): the fix holds for relais. Filed t45, the host
slot line vanishing under four waiting runs at 00:13Z; the map stays
`approved` until t45 closes.

- t45-relais-slot-line-vanishes: open, afk, repo relais.

2026-12-19, drained again: nothing runs and nothing is ready. Every ticket is
closed except t45, which is open and not ready, and the drain did not dispatch
it. Done since the last drain: t43 closed (#774; the fix holds for relais) and
t45 filed.

Held, with reasons: t45 owes the cause of the host slot line directory
vanishing at 2026-12-19 00:13Z under four waiting relais runs (what removed
`/tmp/greenharness-slots-501`), and a relais fix (retry or recreate the line)
or a fix of the remover. No machine step is left unfiled and no hitl ticket
is needed. The map stays `approved` until t45 closes.

Two follow-ups
outside the Destination went to the decisions follow-ups programme (npm's
publish step reads a Sigstore 500 as a lost version; a worktree sweep removed
a live ticket's worktree). `waits.jsonl` lives under
`~/.local/state/greenharness-slots/` now; the tickets that still name
`/tmp/greenharness-slots-501/waits.jsonl` mean that file.

2026-12-20: t45 closed (#776): the remover stays unidentified; the line is
rejoined by relais and by the crate. Every ticket is closed and the map is
`done`. relais picks up the crate fix on its next routine dependency bump; it
already has its own rejoin, so no ticket is filed.

Steps left to the person: none.

## Not yet specified

- Whether a `deferred`/`stalled` row in `waits.jsonl` should carry the lease
  `id`: today a stall can be tied to its lease only by pid and time (t32).
- `waits.jsonl` moved to `~/.local/state/greenharness-slots/` and on
  2026-12-11 held 8 days (from 12-03): enough for a workday; whether a
  seven-day count can rely on it is still open (t32, t08).

- Whether the hook rows in `waits.jsonl` (`host_slots.rs`) should carry `why`
  as `slot run` timeout rows do since t39; they do not yet.

- Whether `now` runs should count toward the admission load term, or be
  capped: they rose 4.4x by 12-17 and load refuses 92% of wait ends (t41).
- Whether outside load the queue does not own (many agent sessions, swap
  pressure) needs its own defence beyond the load test, such as memory pressure
  as an admission input.
- Whether greenbelay should flag an inline `GREENGATE_ON_BUSY=now` prefix, as
  it flags `slot run --now` (t11 Phase 6).

- Why the real pre-commit gate alone reproduced the `slot_run` race 4 of 4 (f15), where the test alone did not.
- Release coordination when several sessions release greengate at once. A version claim might avoid the 5.6.0/6.0.0 collisions seen this wave. t42 avoided one with 6.15.2 by a cross-session message and tagging only after the other Release run concluded.

## Out of scope

- Raising the cap above the physical core count: decided on 2026-11-10 for a
  measured reason (see Notes), and not reopened here.
