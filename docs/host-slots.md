# Host slots

The contract of the `greenharness-slots` crate (greengate ADR-0014, decisions
ADR-0049). A test suite, a build or a type checker already uses every core
on its own, so a heavy job takes a host slot before it runs. Every heavy job
on the machine takes its slot through this one queue: greengate's git-hook gates,
relais's verification commands, and any command run through
`greengate slot run`. relais links the crate; it does not carry a copy.

## The directory

`GREENHARNESS_SLOT_DIR`, else `$XDG_RUNTIME_DIR/greenharness-slots` on Linux, else
`/tmp/greenharness-slots-<uid>`. It is a fixed path, never `$TMPDIR`, which macOS
and agent sandboxes set per session. It must be a real directory owned by
this user with mode 0700. Otherwise slots are off for the job, and it says
why.

| Path | What it is |
|---|---|
| `slot-0` … `slot-{cap-1}` | the slots. A slot is held while a process holds `flock(LOCK_EX)` on its file. |
| `admission` | the one admission lock. Every admission decision is made under it, taken with `LOCK_NB` and retried inside the caller's own deadline, so a stopped holder of it never holds a hook past its own deadline. |
| `admitted-at` | the time of the last admission, in ms since the epoch, for the ramp. |
| `queue/<nanos>-<pid>-<n>` | a waiter's ticket, flocked for as long as it waits. It is created hidden (`.new-…`), locked, then renamed into place, so a visible ticket is never unlocked. A visible ticket whose lock is free belongs to a waiter that died, and is removed. From 5.2 it holds the waiter's holder record plus `joined_ms`, written before it is visible; an empty ticket is an older client's. A waiter finds its ticket by the (dev, inode) of the file it holds, not its name, because a [promotion](#moving-a-job-ahead) renames it. `<pid>-<n>` is the job's id. |
| `holders/slot-N.who` | who holds slot N, as a JSON object (`lease`, `pid`, `tool`, `repo`, `command`, `session`, `started_ms`, and `jobs` when the writer knows it). `lease` (`<pid>-<n>`, from 4.13) is the same in every record of one lease and survives a rename, so a reader counts a lease once. It is written after the slot is won, through a hidden temp file and a rename and removed before it is released. A reader trusts it only while `pid` is alive. A hidden `.slot-N.who.<pid>.tmp` beside it is a rename in flight; when a slot is granted, those whose `pid` is dead are removed, as dead queue tickets are. So is a `slot-N.who` whose slot's flock is free (its holder was killed, or exited through `process::exit` on a signal): the free flock, not the pid, proves the holder is gone, so a reused pid does not make it count again once a slot has been granted since. It lives in a subdirectory so an old client counting `slot-*` files never mistakes it for a slot. |
| `waits.jsonl` | one line per acquisition and, from 4.13, one per released lease; see [The journal](#the-journal). From 6.4 it lives outside this directory, in the state directory, when this is the default directory. |

## The journal

`waits.jsonl` is appended by every writer, one line per write.

**Where it lives (from 6.4).** With the default slot directory, the journal is
`$XDG_STATE_HOME/greenharness-slots/waits.jsonl` (an absolute path; empty or
relative is ignored), else `~/.local/state/greenharness-slots/waits.jsonl`,
so a reboot that clears `/tmp` keeps it. A `GREENHARNESS_SLOT_DIR` keeps it in
`$GREENHARNESS_SLOT_DIR/waits.jsonl`, as does a host with no usable home. Rows
written before 6.4, and by a greengate older than 6.4 that is still running,
are in `<slot dir>/waits.jsonl` (`/tmp/greenharness-slots-<uid>/`, or
`$XDG_RUNTIME_DIR/greenharness-slots/` on Linux): read both. A state
directory that cannot be made or written falls back to `<slot dir>/waits.jsonl`,
so the journal never costs a slot. Growth: the
journal held about 3,500 lines (840 KB) from 2026-11-27 to 2026-12-02, about
170 KB a day; `repo` adds the path length (about 60 bytes) to each line.

**Rotation.** A writer that opens the journal and finds it 8 MiB or longer
(about 7 weeks at that rate) moves it to `waits.<at_ms>-<pid>.jsonl` in the same
directory and starts a new `waits.jsonl`. It first takes a non-blocking lock on
`waits.lock`, beside the journal (busy: another writer is rotating, so it skips
the rotation and appends), and checks the path still names the file it opened.
The newest 4 rotated files are kept; an older one is removed only when it is
also more than 24 h old (plus a margin), so the last 24 h of `promoted` lines
are always there: the move budget is counted from them. A writer that still
holds the old file appends to the rotated one. Plain JSONL throughout, no
compression. The legacy `<slot dir>/waits.jsonl` is read only and never
rotated. A journal that stays large past 8 MiB means rotation is not running:
look at `waits.lock` and the directory's permissions. Readers read the rotated
files, oldest first, then the live one (recipes below).

**`repo` (from 6.4)** is on every line: the worktree's absolute path the line
is for (for a push rehearsal, the worktree its snapshot was taken from; for a
`promote_refused` or marker line, the directory the caller ran in). A line
from before 6.4 has none: treat it as unknown.

**`repo` is canonical from this release** (the journal's rows and the holder
`repo` in `greengate slots --json`): the path after `realpath`, so one checkout
is one repository whether it was reached as `/var/…` or `/private/var/…`, or
through a symlink. A path that cannot be resolved (a deleted worktree, no
permission) is kept as written, so a reader compares after `realpath` on both
sides. Older rows may hold either form: the raw path, or the canonical one.

**Wait lines**, one per acquisition: `at_ms`, `tool`, `pid`, `weight`,
`cores`, `waited_ms`, `load1`, `outcome` (`admitted`, `deferred`,
`unqueued`, `timeout`, `handed`, and from 5.0 `now`), `jobs` and `cap`
when the writer knows them. From 5.0 a line whose wait ended without a slot
also carries `end`: `stalled`, `ceiling` or `io_error` (see
[When a wait ends](#when-a-wait-ends)); `unqueued` then means only that the
slots were unusable (off, an unsafe directory, a queue that could not be
joined). Lines written by greengate's checks also carry `name` (the check),
`session` when one is known, and `"rehearsal":true` / `"prestage":true`
inside a rehearsal snapshot / land's pre-stage.

From 4.13 every wait line also carries `holders` (slots held when the line
was written) and `holder_jobs` (the `jobs` of the distinct leases holding
them). They are read from the live holder records without a lock: an
observation, not an atomic count. Callers write the line after the grant, so
an `admitted` or `handed` line counts its own lease (subtract its `weight`
and `jobs`), while `timeout`, `unqueued` and `deferred` lines count only the
others. Both are `null` when a record could not be read. A line without them
comes from an older writer: its occupancy is unknown, not 0. From 5.0 a
record that names no `jobs` adds one slot's width (`parallelism(1)`) to
`holder_jobs`, as the load test counts it; under 4.13 it added 0.

**Release lines**, one per lease when it is dropped, from 4.13: `at_ms`,
`tool`, `pid`, `session`, `command` and `jobs` (the grant's), `weight`,
`granted_ms` (wall clock), `held_ms` (monotonic, grant to drop) and
`"outcome":"released"`. A lease greengate hands from gate to gate leaves one
release line for its `admitted` line and all its `handed` lines. A holder
that exits without unwinding (a kill, or `land` interrupted by a signal)
leaves none, so an `admitted` line that carries `holders` and has no release
is an interrupted holder, not a lost write. A release line is appended after
the slot is freed, so a successor's line can come before it: order by
`at_ms`, not by line.

**Promotion lines**, from 5.2, one per [move](#moving-a-job-ahead): `at_ms`,
`tool`, `pid`, `session`, `"outcome":"promoted"`, `id`, `from`, `to`,
`passed`, `command`, `reason`. A refused move writes one
`"outcome":"promote_refused"` line with `id`, `session` and `limit` (and `source` for `off`). Neither
has `waited_ms`.

Wait lines only (a release line has no `waited_ms`; `-R` with `fromjson?`
skips a half-appended last line). `$d` is a journal directory; the pipeline has
no shell glob, so zsh's `nomatch` never fires when nothing is rotated yet
(`waits.<digits>` sorts before `waits.jsonl`, so the live file comes last), and
`-H` follows a `$d` that is a symlink; `echo` ends a file whose last line was
cut short, so it never joins the next file's first line:

```sh
for d in /tmp/greenharness-slots-$(id -u) "${XDG_RUNTIME_DIR:-/nonexistent}/greenharness-slots" "${XDG_STATE_HOME:-$HOME/.local/state}/greenharness-slots"; do
  find -H "$d" -maxdepth 1 -name 'waits*.jsonl' 2>/dev/null | LC_ALL=C sort | while IFS= read -r f; do cat -- "$f"; echo; done
done | jq -cR 'fromjson? | select(has("waited_ms"))'
```

Each release with the first `admitted` line of the same `pid` and `tool` at
or after its `granted_ms`:

```sh
for d in /tmp/greenharness-slots-$(id -u) "${XDG_RUNTIME_DIR:-/nonexistent}/greenharness-slots" "${XDG_STATE_HOME:-$HOME/.local/state}/greenharness-slots"; do
  find -H "$d" -maxdepth 1 -name 'waits*.jsonl' 2>/dev/null | LC_ALL=C sort | while IFS= read -r f; do cat -- "$f"; echo; done
done | jq -sR '[split("\n")[] | fromjson? ] | sort_by(.at_ms) as $rows
  | $rows[] | select(.outcome == "released") as $r
  | {release: $r, admitted: ([$rows[] | select(.outcome == "admitted"
      and .pid == $r.pid and .tool == $r.tool and .at_ms >= $r.granted_ms)][0])}'
```

To pick one repository, compare `.repo` with `realpath` of your path (rows
before this release may hold the raw path: match either).

## Admission

Only the oldest live ticket (the first by name, which a
[move](#moving-a-job-ahead) can change) may take slots. It takes `weight` slots, all or
none, under the admission lock, when:

- **no slot is held:** the floor. The first waiter on an empty host is
  always admitted, whatever its weight up to the cap;
- **`greengate.hostSlots` is unset (automatic):** a free slot exists, the
  one-minute load is below `cores + 4 × Σjobs` (ADR-0022: Σjobs is the `jobs`
  of the holders, once per lease; a held slot with no record, or a record with
  no `jobs`, counts `parallelism(1)`), and at least 60 s have passed
  since the last admission, unless the waiter's own process already holds a
  slot (one commit's checks are not spaced apart). The cap is
  `max(1, cores/2)`, with `cores` as [Cores](#cores) counts them;
- **automatic, one slot held:** the floor of 2. The waiter is admitted
  whatever the load when the grant makes at most 2 held slots, 60 s have
  passed since the last admission (with no exemption for the waiter's own
  process), and memory pressure reads `normal`.
  [`greengate.hostSecondSlot 0`](configuration.md#greengatehostsecondslot--the-off-switch-for-the-second-slot)
  turns it off;
- **`greengate.hostSlots N`:** N free slots are enough, with no load test and no
  ramp. `0` turns slots off.

The 60 s ramp is the load average's own lag: 10 s after a new holder starts,
the one-minute load shows only about 15% of it. The `4 × Σjobs` is the
holders' own load: one holder at `jobs 2` measured 12.3 against an idle
baseline of about 4, so a test against the cores alone kept every other slot
shut while that holder ran.

The floor of 2 is there because `load1` also counts work outside the queue:
on 2026-12-23 one slot was held for 92% of busy slot time while others waited.
**Memory pressure** is its guard. macOS reads
`kern.memorystatus_vm_pressure_level` (1 `normal`, 2 `warning`, 4 `critical`);
Linux reads the `some avg10` of `/proc/pressure/memory`, `warning` from 10.
Where it cannot be read the floor stays closed and the load test decides.
`greengate slots` prints `memory pressure: …` when it is not `normal`.

A waiter that is not admitted says why, after whom it waits behind:
`(2 ahead)`, `(slots full 3/3)`,
`(load 31.0 >= 14 (6 cores + 4×2 holder jobs))`,
`(memory pressure warning, load 31.0 >= 14)` or
`(one new holder per minute)`. The first such line is followed, once, by
`see: greengate slots`.

## Moving a job ahead

An agent session can move one of its own waiting jobs ahead, up to the head
(programme host-slot-admission t06, the person's decision; ADR-0022):

```sh
greengate slot promote <id> --reason <text> [--to N]
```

`<id>` is the job's `<pid>-<n>`, as `greengate slots` lists it and as
`slot run` prints it when it starts to wait. `--to` is the place to move to,
0 (the head) by default. Under the admission lock, the move is refused, by
name, when:

| Limit | When |
|---|---|
| `no-reason` | the reason is empty |
| `no-session` | the caller has no session id (`CLAUDE_CODE_SESSION_ID`, `GREENLIFT_SESSION_ID`, `RELAIS_SESSION_ID`, `CLAUDE_SESSION_ID`) |
| `not-queued`, `ambiguous` | no live ticket has the id, or two do (waiters in two pid namespaces) |
| `old-client` | the ticket is empty: an older client's, which finds itself by path |
| `own-session` | the job belongs to another session, the person's included |
| `already-ahead` | the job is at or before the place asked for |
| `budget` | the session made 3 moves in the last 24 h (rolling); the refusal says when the next frees |
| `age-floor` | the move would pass a job that has waited 20 min or more; the refusal names it and the furthest `--to` that passes none |
| `no-room` | no name sorts between the place's neighbours |
| `off` | promotion is turned off on this machine (`greengate.hostPromote 0`, or `GREENGATE_HOST_PROMOTE=0`); checked first, before the other limits, and it creates no slot directory |

Otherwise the `promoted` line is appended first, then the ticket is renamed
to sort just before the job at `--to` (1 s before the head, or the midpoint
between two neighbours), keeping its id. A failed append moves nothing; a
failed rename leaves a counted move that did not happen. Passed waiters read
a larger `Behind` and count it as a change of place for the stall rule.

Exit status: 0 moved (stderr: `moved <id> from 3 to 0, past 3 jobs; 2 of 3
moves left in 24 h`), 1 refused or slots off, 2 a usage error, 74 an I/O
failure (queue or journal), 75 the admission lock stayed held for 10 s.
Every message goes to stderr; the queue view (`slots`) is the stdout a script reads.

**Turning it off.** `git config --global greengate.hostPromote 0` refuses every
move with `refused (off)` (see
[`greengate.hostPromote`](configuration.md#greengatehostpromote--the-off-switch-for-slot-promote)).
To turn it back on, undo the source the refusal's `set by:` line names:

```sh
git config --global --unset greengate.hostPromote        # set by: git config --global …
sudo git config --system --unset greengate.hostPromote   # set by: git config --system …
unset GREENGATE_HOST_PROMOTE                             # set by: GREENGATE_HOST_PROMOTE=0 …
```

A `--global` value hides a `--system` one, so unsetting one scope can uncover
the other. `git config --show-origin --get-all greengate.hostPromote` lists
every value with its file: unset each git scope that holds one. Promotion is
on again once `git config --global --get greengate.hostPromote` and
`git config --system --get greengate.hostPromote` both print nothing and exit
1, and the environment holds no `0` (plain `--get` also reads the repository's
own config, which greengate ignores). `--unset` exits 5 when that scope holds
no value, which is not an error, or when it holds several, which
`--unset-all` removes. `sudo` is needed only where the system file is
root-owned. `unset` clears the variable in that shell only: also remove it from
whatever starts the session.

## Cores

One count sizes the cap, the width and the load test (ADR-0021): the
physical cores, never more than the logical count, which also honours a
cgroup or affinity limit. macOS reads `hw.physicalcpu`; Linux counts the
distinct `core_cpus_list` entries in sysfs, then the distinct
(`physical id`, `core id`) pairs in `/proc/cpuinfo`, and falls back to the
logical count where neither says (aarch64 VMs). Hyper-threads share a
core's execution units, so on a 6-core, 12-thread host the count is 6:
3 automatic slots, each 2 jobs wide.

`greengate.hostCores N` (1 to 1024) replaces the detected count, and
`GREENGATE_HOST_CORES` overrides it for one process. The slots crate
resolves both host keys for every client
(`greenharness_slots::host::resolve`), so greengate and relais always size
the queue from the same numbers. Detection reports how it found the count:
`detected`, `detected (logical fallback)` where the OS gave no physical
count, or `limited by affinity` where an affinity or cgroup limit allows
fewer cores.

`greengate slots` names the threads only where they differ from the cores,
and tags a count that plain detection did not set, inside 80 columns
(`6 cores, 12 threads`, `4 cores, 12 threads (env)`, `(git)`, `(logical)`,
`(affinity)`). `--json` carries `cores` and `cores_source`, whose value is
a stable token: `env`, `global`, `system`, `detected`, `logical_fallback` or
`limited_by_affinity`. `greengate doctor` prints the full sources on
stderr, one line per key:

```text
host cores: 4, 12 threads (GREENGATE_HOST_CORES)
host slots: auto (detected)
```

An invalid value is a warning that names the fix for its source
(`unset GREENGATE_HOST_CORES`, or the `git config` command).

## Who holds a slot

Only the process that took the slot holds it. Slot descriptors are
close-on-exec, so a command's children, and any daemon it leaves behind,
never hold it. `greengate slot run` frees the slot when its command exits.
A holder exports `GREENHARNESS_HOST_SLOT=held:<lease>` to the command it runs,
naming its lease id (`<pid>-<seq>`, the `lease` of its `holders/` records). A
greengate, relais or wrapper started under it does not queue again, once the
crate's one reader (`held_marker`) finds that lease live: a holder record
naming it, its writer alive, and one of its slots locked. Any other value
(`1`, a path, a dead lease, typed by hand) queues like no marker, with two
lines on stderr and one `marker_refused` row in `waits.jsonl` naming the
reason (`malformed`, `unknown_lease`, `dead_pid`, `slot_free`, `io`, `bare`):

```text
greengate: GREENHARNESS_HOST_SLOT=1 names no live lease (malformed); queueing
  unset it; only a slot holder sets it
```

The bare `held` older binaries export (before greengate 6.0 and relais
0.96) is refused (`bare`) from greengate 6.2: its command queues like any
other refused marker, its wait bounded as every wait is (the stall rule,
then `greengate.timeout`). From 5.4 to 6.1 it was accepted, and from 6.0 it left
one `marker_bare` row (no `reason`) per process, so the holders still
writing it could be counted before the switch (t15's phase-3 gate).
Tests escape the real queue with slots off (`GREENGATE_HOST_SLOTS=0`), never
with a marker.

## Handoff inside a rehearsal

Inside a rehearsal snapshot a pre-push keeps its slot from one heavy gate to
the next. The finished gate parks its lease and renames the holder record to
`pre-push, between checks`; the next heavy gate takes it with a `handed` line
in `waits.jsonl` (a wait of 0, the same `pid`). The pre-push releases a parked
slot when it ends, however it ends. While a slot is parked, a light check's
tools run under it, width-bound, and a child `greengate slot run` does not queue. A gate that runs on the cluster executor releases the parked slot first.
A plain push and a commit release their slot after each check.

## Snapshot prepare

A rehearsal's worker (land's pre-stage and `greengate rehearse`) installs the
snapshot's dependencies, or runs `greengate.snapshotPrepare`, before any gate
runs. That install is heavy, so it takes one host slot, journalled
`snapshot-prepare` with `"rehearsal":true` (and `"prestage":true` for land's
pre-stage), and gives it back before tree lint and the first gate, which
queue for their own. The slot is taken at the first tool the prepare spawns,
so a prepare with nothing to run (no JS unit, no `snapshotPrepare`) takes none
and files no row.

What queues and what does not: carry, the `git` calls that list the files and
the push range, and the copy-on-write clone run unqueued. The vouch that
accepts a clone (`npm ls`, `npm install --dry-run`, `pnpm install --offline`)
and the install itself queue, and the first of them takes the slot.

The prepare waits as the rehearsal's gates do: `onBusy`, `GREENGATE_ON_BUSY`
(`defer` and `now` included) do not reach it, because land always waits
(ADR-0018). Its wait has no stall end and ends at `greengate.timeout`, and the install
then runs under its own `greengate.timeout` bound, so the prepare can take up
to twice that; there
the rehearsal fails with `could not prepare the snapshot: the host stayed
busy: no host slot within <t> (greengate.timeout); raise greengate.timeout or
rehearse again when the host is quieter`. A queue that fails (the slot files
cannot be read) says so instead: `the host slot files failed: <error>`. `rehearse --status` shows the step `preparing (may queue for a
host slot)`, and a wait of a second or more prints
`waited <t> for a host slot before preparing the snapshot` on stderr.

## When a wait ends

A hook check's wait ends, from 5.1.1, at its ceiling and nowhere before: it has no
stall window (ADR-0022, amended). A foreground `greengate slot run` has none either, from the
release after 6.0.0 (amended 2026-11-28): it waits to `--max-wait`. A detached
`slot run` worker takes the crate's 300 s stall window under a 3600 s ceiling,
from the release after 6.19.0 (amended 2026-12-19). relais
keeps the stall rule too, and from relais's release after 0.96.1 its window is the
run's `admission_wait_seconds` (1800 s by default, at least 300 s; a wait with no run around it keeps 300 s), not 300 s
(relais ADR-0015, amended 2026-11-28). A line has **stalled** when no
admission anywhere (the `admitted-at` stamp) and no change of the waiter's
place for the window. The waiter's own marks run on a monotonic clock, so a
laptop's sleep cannot stall a moving line; a stamp ahead of now counts as just
now. `GREENHARNESS_SLOT_STALL_S` overrides the window as given (whole seconds
from 1, no floor). It is a test seam beside
`GREENHARNESS_SLOT_DIR`, read at its edge by relais and a detached `slot run` worker; a foreground
`slot run` ignores it. A wait also ends at
its caller's hard **ceiling**, or when three polls in a row fail after the
queue was joined. One loop in the crate, `wait_in_line`, applies the rule for
every caller; `wait_in_line_paced` is the same loop with the pause between
polls left to the caller, which relais uses to heartbeat its lease, charge its
budgets and honour a cancel while it waits. Whatever ends a wait, nothing runs outside the queue because of
it:

| Caller | Stall window | Ceiling | At the end |
|---|---|---|---|
| hook check, `onBusy wait` (and every rehearsal, its snapshot prepare included) | none | `greengate.timeout` (3600 s when 0) | defers to CI |
| heavy `warn` check of land's pre-stage | none | `greengate.warnSlotWait` (600 s, never above the timeout) | defers |
| hook check, `onBusy defer` | none | `slotWait` (60 s) | defers |
| `greengate slot run` | none | `--wait` (90 s) | exits 75 (74 when the queue failed) |
| `greengate slot run --detach` worker | 300 s | `--wait` (3600 s) | exits 75 in its log, both ends; the log line says which |
| relais verification command | `admission_wait_seconds`, at least 300 s (300 s up to relais 0.96.1) | the run's total budget | blocks `admission_wait_exhausted` |

A gate that defers inside a rehearsal or land's pre-stage (only there) writes a
`deferred` completion record for the tree (ADR-0018's `refs/notes/amont-gate-done`),
which answers for an hour: land's push does not refuse the gate it could not
run, and CI runs it. It is never a stamp or an attestation.

Skipping the queue is a choice made up front, journalled `now`:
`GREENGATE_ON_BUSY=now` for every heavy hook check of one run (never in git
config or `greengate.conf`, so no committed file skips the queue), and
`greengate slot run --now`.

`greengate.warnSlotWait`: git config, then `set warnSlotWait <s>` in a trusted
`greengate.conf`, then 600.

## Width

A slot bounds how many heavy jobs run, and the width bounds how hard each
one runs. Left alone, `cargo` builds and its test harness runs on every
core, so `cap` holders ran `cap × cores` jobs at once. A holder of `weight`
slots therefore runs `jobs = max(1, weight × cores / cap)` wide, with `cores`
as [Cores](#cores) counts them. greengate sets
`MAKEFLAGS=-j{jobs}`, `CARGO_BUILD_JOBS`, `RUST_TEST_THREADS`,
`NEXTEST_TEST_THREADS`, `VITEST_MAX_WORKERS` and `GOMAXPROCS` on every heavy
hook check and every `greengate slot run` command
(`amont_slots::bound_width`). relais uses the same formula for its
verification commands.

vitest reads `VITEST_MAX_WORKERS` after its config, so the slot's width
outranks a project's `maxWorkers` and also its `fileParallelism: false`. A
suite that must run its files one at a time sets `VITEST_MAX_WORKERS=1` in its
own `test` script, which greengate keeps (see Precedence). `go build` and
`go test` default `-p` to `GOMAXPROCS`, and each test binary inherits it, so it
caps `-parallel` as well.

- **Precedence:** the check's own environment first, then the parent's
  environment, then greengate's computed width. A key already set to a
  non-empty value is kept, so a check that sets its own width, or a relais
  run that bounded its command, wins. An empty value counts as unset.
  A `MAKEFLAGS` that carries flags but no job bound gains ` -j{jobs}`.
- **Unqueued runs are bounded too.** A check that runs after its slot wait
  timed out runs when the host is busiest.
- **Nothing is set** when slots are off (`greengate.hostSlots 0`), unsupported
  (Windows), or the command is nested under a holder (a live
  `GREENHARNESS_HOST_SLOT=held:<lease>`), whose bounds it inherits.
- `greengate slots` shows each holder's `jobs`, or `-` for a record written
  without it.

## Old clients

greengate up to 1.61 and relais before it linked this crate take `slot-0..N`
with no ticket and no load test. They jump the queue until they are
upgraded. They write no holder record, so their slots show as `no record`
in `greengate slots`, beside the processes that have the slot file open.

## Commands

- `greengate slot run [--weight N] [--wait S | --now | --detach] [--json] -- <cmd…>`
  waits for a slot, then runs the command with the held marker set and passes
  its exit status through (a command's own 75, 10 or 11 is its code and prints no
  `rerun:`). `--wait` (alias `--max-wait`) is the queue cap, default 90 s; above 570 is
  exit 2 (ADR-0114, the Bash tool's kill is 600 s). When it runs out, the run exits 75,
  runs nothing, and the last stderr line is `rerun: greengate slot run [--weight N]
  [--wait S] -- <cmd…>`, a foreground command to run as it stands; SIGINT and SIGTERM
  while queued exit 130 and 143 with the same line. `--json` prints one object on
  stdout (verb, target, state, exit, elapsed_s, cap_s, polls, detail, rerun) when the
  verb ends without running the command; when the command runs, stdout is its own.
  A long wait in a full line keeps its place: use `--detach` and follow the log. Its
  worker ends after 300 s with no admission anywhere and no move in the line, or at
  3600 s (`no host slot within --wait 3600s (detached default)`); both exit 75, and
  the rerun line is the foreground form (rerun with `--detach` to queue again). The queue is polled every 200 ms, jittered by 20 %, a
  stated exception to ADR-0114's 5 s to 30 s (ADR-0028). `--now` runs it at once, unqueued and width-bound. From
  5.0 `--on-timeout run` exits 2, and `--on-timeout exit` warns that it is
  deprecated.
- `greengate slot promote <id> --reason <text> [--to N]` moves one of the
  session's own waiting jobs ahead; see [Moving a job ahead](#moving-a-job-ahead).
- `greengate slots [--json]` lists the holders, the slots with no record, the
  number of waiters and, from 5.2, the queue: one line per job, `position`,
  `id`, wait, session and command, within 80 columns (`gone` for a waiter
  that died, unnumbered; `old client` for an empty ticket). `--json` gains
  `queue`: `id`, `position` and `waited_ms` (both `null` when gone), `session`,
  `tool`, `command`, `repo` (`null` for an old client's ticket) and `gone`.
  The listing takes no lock and changes nothing.
  A held slot with no live holder record gets one line, from 6.13: `slot N:
  <cause>; open by pid P (<command>, running <age>)`. The cause is `no
  record`, `stale record (pid P exited)`, `old client` (a record that does
  not parse) or `unreadable record` (an I/O error). The openers come from
  one `lsof +c 0 -F0pcfn` over those slot files and one `ps -o
  pid=,etime=`, within 3 s together. `lsof` names every process with the
  file open, so a waiter probing that slot at that instant is named too;
  `running` is the process's age, an upper bound on the hold. These lines
  are not cut at 80 columns. When `lsof` gives no answer the
  line ends `open by: unknown (lsof missing|failed|timed out)`, and the
  command still exits 0. `--json` keeps `unknown` (their count) and adds
  `unrecorded`: `slot`, `cause` (`no_record`, `stale`, `old_client`,
  `unreadable`),
  `record_pid` (the dead pid for `stale`, else `null`), `open_by` (`pid`,
  `command`, `age_s`; `null` when `lsof` gave no answer) and
  `open_by_error` (`missing`, `failed`, `timeout`, else `null`). A grant
  whose `holders/` directory is gone makes it again before writing its
  record; a record that still cannot be written is printed once on stderr,
  and the slot stays held.
