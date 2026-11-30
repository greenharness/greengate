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

## Handoff

2026-11-30 CET, t26 closed: held. No `slot run` row ends `stalled` after
the 6.1.0 install (0 of 174 in the 24 h window); the 11 timeouts all ended at
their caller's `--max-wait`, 9 of them the 90 s default, and 9 were re-queued
within 30 min (t21: 36 of 37). Nothing new reopened; the detached-wait item
under Not yet specified covers the rest.

2026-11-30 06:40 CET, t15 phase 3 shipped (session 3ec85fda). Bare `held`
is refused: greengate #580 in 6.2.0 (#581) and relais #670 in v0.98.0
(#672), both installed with brew (greengate 03:25, relais 06:31 CET). t15
stays open for its one-day count of `dead_pid`/`slot_free` refusals (probe
pids 43850, 43891 excepted), read after 2026-12-01 06:31 CET; then it
closes. Filed follow-ups f26 (vendored greengate `^4.11` in duro-app,
duro-design-system, greenrack, due 2026-12-03) and f27 (the hint names
`relais slots`, which does not exist). greengate 6.2.0 also ships t30, and
relais v0.98.0 (after v0.97.0) carries relais#657, #659 and #660, so t34's
hold is lifted.

2026-11-29 CET, wave boundary (driver 466bebc1): t37 and t38 are closed.

Merged this wave:

- t37 (greengate holders with no release row): #571, evidence only. 8 of 267
  admitted rows (3%) have no `released` row; all 8 pids are gone, none was
  running at the window's end, so they were killed. No crate path skips the
  row; the kernel frees the slot, only `held_ms` is lost. No change.
- t38 (stall message wording): relais#660, unreleased: "once the line
  moves" became "later"; position stays 0-based; the whole message is pinned
  by a test. The pane's wrapping of the longer row was not checked in a real
  pane.

Live state:

- greengate 6.2.0 and relais 0.98.0 are installed (2026-11-30). relais#657,
  #659 and #660 are released and installed; t30 ships in greengate 6.2.0.
- t15 phase 3 is installed; its one-day refusal count is due after
  2026-12-01 06:31 CET.
- `waits.jsonl` holds three t23 rows for id `"999999"` and two t27 rows for id
  `4609-0`; t22's Look at filters both.

Held:

- t15 (one-day count): until 2026-12-01 06:31 CET.

Next, in order:

1. t34 (relais v0.98.0 installed 2026-11-30 06:31 CET; count from then).
2. t15's day count after 2026-12-01 06:31 CET. t16 from 2026-12-02. t22 on
   2026-12-03.

Accepted gaps:

- t15's missing round-1 plan-review ledger rows, and t24's panel ledger rows.
- t15's phase-3 gate could not count "20 accepted markers" (acceptance
  writes no row); 475 admitted rows with zero bare or refused rows and one
  live nested probe stood in.
- #546 fixes the race by fault injection, but does not explain why only the
  real gate failed 4 of 4.
- t19 was counted over 5.2.0 and 5.4.0, which share the hook path.
- t25's live check was not staged; a test and the `--help` text stand in.
- t27 did not exercise an unattributed run or a `/clear` that starts a new
  session.
- t33's live pilot did not run (`relais run` refuses outside the plugin);
  focused tests, including the engine wiring, stand in. t34 is the live check.

Lessons:

- Run long tests as `greengate slot run --max-wait 3000 -- <cmd>` with
  `run_in_background`.
- Prefix cargo and commit commands with `PATH=$HOME/.cargo/bin:$PATH`
  (Homebrew rust shadows the pin); a land refuses that prefix, so run
  `PATH=… amont rehearse --wait` first, then land bare.
- A `prog/` branch is refused by the branch-pattern hook here; use `docs/` or
  `fix/` names (`docs/hsa-<id>`, `fix/hsa-<id>`). The claim holds the ticket.
- Load outside the queue starves every agent; find the process tree with `ps`,
  message its session, never kill it.
- Before cutting a release, check `greenbelay board` and hold the drive's
  merges while another session's release runs.
- A branch that edits a plan carries that plan's `## Code review` profiles to
  the push, even for docs only.
- A full disk (ENOSPC) stops every agent; sweep worktrees between waves.
  `CARGO_INCREMENTAL=0` on a relais build and commit gate saves a few GB.

Steps left to the person: none.

## Not yet specified

- Whether a `deferred`/`stalled` row in `waits.jsonl` should carry the lease
  `id`: today a stall can be tied to its lease only by pid and time (t32).
- `waits.jsonl` keeps about 36 h, so a seven-day count must come from the
  relais ledger; whether the Destination's "one workday of `waits.jsonl`"
  check needs longer retention (t32).

- Whether outside load the queue does not own (many agent sessions, swap
  pressure) needs its own defence beyond the load test, such as memory pressure
  as an admission input.
- A detached wait for `greengate slot run`. The Bash tool kills a command at
  120 s, so `--max-wait` stays a hard deadline (t11's Decision log), and a
  moving line longer than that still ends a wait. 6 of 50 `slot run` timeouts
  since 2026-11-21 18:00 were in a moving line.
- Whether greenbelay should flag an inline `GREENGATE_ON_BUSY=now` prefix, as
  it flags `slot run --now` (t11 Phase 6).

- Why the real pre-commit gate alone reproduced the `slot_run` race 4 of 4 (f15), where the test alone did not.
- Release coordination when several sessions release greengate at once. A version claim might avoid the 5.6.0/6.0.0 collisions seen this wave.

## Out of scope

- Raising the cap above the physical core count: decided on 2026-11-10 for a
  measured reason (see Notes), and not reopened here.
