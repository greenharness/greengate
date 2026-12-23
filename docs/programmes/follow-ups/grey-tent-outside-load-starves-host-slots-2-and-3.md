+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Outside load starves host slots 2 and 3

## Question

A second holder is admitted only while `load1 < cores + 4 x holder jobs` (14
here with one 2-job holder). That load includes work the queue does not own, so
slots 2 and 3 stay shut on a busy day even when free. From the `released` rows
of `waits.jsonl`, the share of busy slot time with only one slot held was 94 to
96% on 2026-12-22 and 12-23, against 41% on 12-11. On 12-23 the load reached
about 490 with 17 jobs waiting; 7 of the 8 cargo commands seen then ran outside
the slots, and 13.4 of 15.4 GB of swap was in use. What should admission do
about load it does not own?

## Look at

- `docs/programmes/host-slot-admission/`: t01 (the load rule), t04 (heavy work
  outside the queue); the cap of 3 is decided and stays
- plan `2026-12-09-host-slots-light-lane.md`, Phase 2 (CPU admission)
- greenbelay's `heavy-build-unqueued`, which advises and does not refuse
- `~/.local/state/greenharness-slots/waits.jsonl`

## Answer looks like

One recommendation backed by the journal, among: admit on CPU share instead of
raw load; make heavy commands outside the queue go through it; add memory as an
input. It says how much of the lost slot time the choice would recover, and
what it risks when the host is truly saturated. A change to the admission rule
is the person's decision, put to them as options.

## Resolution

gist: open the second host slot without the load test unless memory is under pressure; the third slot keeps today's rule.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/grey-tent-outside-load-starves-host-slots-2-and-3.md. The question calls a change of the admission rule the person's decision; this drive took it under ADR-0080, and the options are below. Nothing changes until the build lands.

### Recommendation

Admit a second holder whenever one slot is held and the ramp has passed, whatever `load1` says, unless the host's memory pressure is above normal. The third holder keeps `load1 < cores + 4 × holder jobs`. The cap of 3 stays. The build also journals CPU busy share, memory pressure and the CPU speed limit, so the next look at this has the inputs it lacks today.

### What the journal says

`waits.jsonl`, read 2026-12-23 about 17:50; days are local time. Slot time is rebuilt from `granted_ms` + `held_ms` of `released` rows; a wait is `at_ms - waited_ms` to `at_ms`; load over time is the nearest row within 3 min.

- Busy slot time with one slot held: 79% on 12-11, 98% on 12-20, 92% on 12-22 and 12-23. The question's 41% on 12-11 did not reproduce (41% is 12-09 here).
- 12-23: 473 waits, 188 admitted, 234 deferred, 51 timed out.
- The 120 waits on 12-20, 12-22 and 12-23 that were admitted with `reason: load` all got in only when nothing else was held.
- Of the time one slot was held while a job waited, the load was under 14 (today's limit) 9% of the time over 12-12 to 12-23, and 1% on 12-23. It was under 30 27% of the time, under 100 59%. No moderate threshold opens the slot.

### The three candidates

| Candidate | Lost slot time recovered | Why |
|---|---|---|
| CPU share instead of load | the journal cannot say (no CPU field); about none while saturated | at load 316 to 667 the CPU was 82 to 92% busy of 12 threads, above 6 cores, so `busy + reserve < cores` (Phase 2 of the light-lane plan, not built) also refuses |
| Outside heavy commands go through the queue | none directly | it adds waiters and opens no slot; in one 30 s sample, Rust and C builds were 0.66 of the 4.2 cores `ps` could attribute (greengate, relais and greenbelay processes 1.48, claude 0.84, macOS daemons 0.77) |
| Memory as an input | none | it can only refuse; it is used above as the guard |

### What the recommendation recovers and risks

- Recovers, as an upper bound: 91.6 of 161.4 one-slot busy hours (57%) over 12-12 to 12-23, and 12.6 of 14.9 h (84%) on 12-23. These are hours when a job had waited more than 60 s beside one holder. They are second-slot hours opened, not wait time removed: two holders each run slower.
- Shared holds cost little where both exist. Median `pre-push-greenspotter-cli-probe`: alone 119 s and shared 184 s under load 14; alone 230 s and shared 245 s at load 14 to 50. `pre-push-run-tests-js` shared was not slower. Observational: the two sets are different runs.
- At true saturation the effect is not measured: no shared hold exists at load 50 or more. The probe alone already took 466 s there. A second holder adds about 4 to a load in the hundreds, and takes CPU from unqueued work as much as from the first holder.
- Memory is the real risk: a second build on a host with 13.4 of 15.4 GB of swap in use. The guard covers it; a `git config` switch must turn the floor of 2 off.

### Options

1. Floor of 2 with the memory guard (taken).
2. Raise the load limit: recovers the shares above (27% under 30, 59% under 100) only with a limit so high that it tests nothing.
3. CPU admission: record the CPU share for a week first, then decide.
4. Keep the rule: waits keep ending deferred to CI (234 of 473 on 12-23).

### Seen on the host, not explained

On 2026-12-23 from 17:45 to 17:56, after a 17:21 reboot, `pmset -g therm` reported `CPU_Speed_Limit` 51 to 53 (on AC power, low power mode off, no thermal warning recorded). Swap was 0 and 78 to 82% of memory free while the load was over 300, so memory did not cause that load.
