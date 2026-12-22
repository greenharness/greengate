+++
type = "research"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# `greenbelay board --repo greengate --json` exceeds 30 s in the sweep's claim check

## Question

The worktree sweep's claim check runs `greenbelay board --repo greengate --json` under a 30-second timeout. On 2026-12-22 that run timed out, so the sweep went on without the claim check. Why does the command take longer than 30 s here, and what should the sweep do when it cannot read the board?

## Look at

- f88's Resolution, the leftover on the sweep's claim check.
- `live_claim()` in the user-global `worktree-sweep` skill (`sweep.py`, under `~/.claude/skills/worktree-sweep/`), which reads `greenbelay board --repo <name> --json`. The skill is user-global: no repository versions it, so a fix may land in greenbelay or in the skill, and this ticket decides which.
- The `greenbelay board` command: time it on this host with `--repo greengate --json`, and name which part is slow.

## Answer looks like

A timed run of `greenbelay board --repo greengate --json` on this host, with the slow part named. A verdict: either the board command is fixed so it answers within the sweep's budget, or the claim check is bounded so that a timeout holds the removal instead of proceeding without the check (f62's rule: a probe that cannot answer keeps the worktree). Name the file or repository where the change lands; the user-global skill edit is the person's to apply and is reported, not made.

## Resolution

gist: the board spends most of its time scanning every sibling repository for plans, which the sweep never reads; the sweep must keep a worktree when the board cannot answer, and ask for a board without that scan.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f93-board-timeout-in-worktree-sweep-claim.md.

**Measured** on this host, 2026-12-22 23:26 to 23:31, greenbelay 6.37.0, 12 cores, 1-minute load average 843 to 866:

| command | wall | CPU (user + sys) |
|---|---|---|
| `greenbelay board --repo greengate --json` | 50.5 s, then 64.4 s (git tracing on) | 20.3 s, 22.5 s |
| the same, plan root holding only greengate (no siblings to scan) | 8.5 s, 10.1 s, 11.5 s | 3.8 s each |
| the same with `--ticket <this ticket>` (skips the sibling scan and the landed list) | 2.9 s | 1.1 s |

**The slow part** is `sibling_plans` in greenbelay's `crates/greenbelay-process/src/board.rs`. It looks in every other repository under the plan root for plans that name greengate, one git process after another. In the traced run, 352 of the 419 git processes and 34.6 s of the 42.3 s spent inside git were for 76 sibling repositories (homelab alone: 92 processes, 18.4 s); greengate itself took 67 processes and 7.7 s. No single call is slow: the longest was 4.2 s, a `git log -p` in greengate.

The load stretches it: about 22 s of CPU became 50 to 64 s of wall time. The 30 s budget was set on 2026-12-11, when a call took about 5 s. No quiet-host run was possible here.

The sweep never uses the siblings' rows: `read_board()` keeps only rows that have a worktree path, and sibling entries have none. With and without the scan, the 12 worktree rows and their owner states were identical.

It is not only greengate: on 2026-12-22 `sweep.log` shows the same 30 s timeout for homelab, decisions, greenrack, homelab-preview-operator, relais and skills. Whether a worktree with a live claim was removed after such a timeout was not checked.

**Verdict:** the claim check holds on a timeout, and the board gets a cheaper form. The first is the safety fix and does not wait for the second; the second keeps a loaded host from holding every worktree.

1. **The sweep keeps the worktree.** In `parts/workflow/skills/worktree-sweep/sweep.py`, `live_claim()` turns an unreadable board into "no claims", at classify and again right before the removal. Both must give UNKNOWN (`claim check unavailable: <cause>`) and keep the worktree, for every cause, a missing `greenbelay` included. `SKILL.md` ("leaves the verdict to the other gates") and `test_stale_no_owner_and_unreadable_board_pass_the_gate` in `tests/test_sweep_live_claim.py` state the old behaviour and change with it. This reverses a choice of that repository's plan `2026-12-11-sweep-keeps-live-ticket-claim.md` ("absence of claim data never blocks"), and follows f62's rule instead.
2. **The board can skip the sibling scan.** greenbelay's `board` gets a flag for it (proposed: `--no-siblings`), and the sweep passes it once that release is installed. Raising the 30 s limit alone was rejected: the cost grows with the number of repositories and live branches.

**Where it lands:** the ticket says no repository versions the skill, and f62 says the same. That is not so: `greenharness/skills` holds it at the path above, and the installed `sweep.py` is identical to that repository's `main`. Change 1 is a pull request there, change 2 one in `greenharness/greenbelay`. Nothing was changed in either, nor in the installed skill.
