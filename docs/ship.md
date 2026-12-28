# Shipping a pull request

```
greengate ship [<pr>] [--wait SECONDS] [--json]
```

`ship` waits for the checks of a pull request to settle, merges it pinned to
the head it judged, reads the pull request back to verify the merge, and
fast-forwards the live checkout. `<pr>` is a number (a leading `#` is
accepted); without it, `ship` finds the open pull request whose head branch is
the current branch. `--wait` is the deadline in seconds for the checks to
settle (default 540; `--wait 0` reads the checks once; above 570 is a usage
error, since the Bash tool ends a call at 600 s). Give the call a timeout of
600 s whatever `--wait` is: a merge asked just after a short wait can still
take minutes on Forgejo, and the merge is verified by 595 s. The verb keeps the wait contract of decisions
ADR-0114 (greengate ADR-0026): it polls at 5 s, growing by 1.5 to 30 s with 20 %
jitter, and never detaches, in the foreground or under `run_in_background`.

The forge is read from the `origin` remote. GitHub goes through `gh`; Forgejo
goes through `curl`. `ship` shells out to those two programs and links no
forge library.

## How it differs from `land`

`greengate land` pushes an explicit sha to the push URL and reports whether
the remote holds it. `ship` starts after the push: it works on a pull request
that already exists, waits on the forge's checks, and asks the forge to merge.

`ship` merges directly, with the judged head sha as a pin, so a head that
moved after the checks were read is refused by the forge. It never runs
`gh pr merge` and never enables auto-merge: each merge is one API request
(`PUT repos/<repo>/pulls/<n>/merge` through `gh api`, or `POST` with
`{"Do":"merge","head_commit_id":...}` to Forgejo) made only after every check
is green, and the pull request is read back right after it.

Forgejo aborts a merge whose client hangs up, and the pull request can then
answer 405. So the Forgejo merge request may take up to 300 s, where every
other forge call gets 25 s, and `ship` says so before it asks:

```
greengate: ship: merging 0123456 pinned to the judged head; this can take up to 305s, and a signal waits for it and its read-back
```

It is asked only while all of it still fits the verb's 595 s: on Forgejo the
checks must be green within about 240 s of the start, or about 215 s when
the base check below takes its whole 25 s. Later than that, `ship` exits 75
with nothing merged, and the `rerun:` command merges at once.

## The merge line

Green pull requests of one base can merge one at a time, in the order kept in
`refs/merge-turn/<base>` on the remote, so that a rebase is spent only on a head
that can merge. The `merge_turn.py` script of the merge-when-green skill owns
that line. When the ref exists and the script is installed, `ship` takes a
place once the checks are green, right before its merge, and waits while another
pull request holds the turn:

```
greengate: ship: asking for the merge turn on main; a signal waits for it, up to 55s
greengate: ship: waiting: #2525 holds the turn on main, 3 ahead of #2650
```

It asks again every 30 s, which also renews the place. At the `--wait` cap it
exits 75 with nothing merged, and running the `rerun:` command within 30 minutes
keeps the place. With the turn, `ship` goes on to the base check below and the
merge, then leaves the line.

- **No line.** With no such ref, no script, or `greengate.ship.merge-turn` set
  to `off`, `ship` merges as if there were no line. It never creates one.
- **An unreadable line.** After 3 failed tries, 5 s apart, `ship` says so and
  merges without the line. If this run has already waited in it, the run ends
  at 75 instead.
- **A place held by another worktree.** Another worktree is merging this pull
  request: `ship` exits 11 and names when that place expires.
- **Leaving.** `ship` gives the place up on every end but two: exit 75, and
  `behind` when the judged head is what this worktree has checked out, where the
  turn is kept for the rebase, for 30 minutes. A signal gives it up too.
- **A changed base.** A pull request retargeted after `ship` took its turn ends
  exit 12, and the place in the first base's line is given up.

`ship` does not renew the place while it waits for checks: when a rebase and its
checks take more than 30 minutes, it joins again at the back. The rule is
greengate ADR-0033.

## A head behind its base

Green checks on a head built on an older base say nothing about the merged
result. So before each merge request `ship` asks git, as merge-when-green's
step 1d does, whether the judged head contains the tip of the pull request's
base:

```
git fetch -q origin +refs/heads/<base>:refs/remotes/origin/<base>
git merge-base --is-ancestor origin/<base> <head>
```

It runs in the working directory, with the repository's own SSH settings,
under one 25 s limit; the base fetch is tried once more when it fails (sibling
runs in one clone contend for that ref), and a head that is not in the clone
yet is fetched from `refs/pull/<n>/head`. It says so on stderr first:

```
greengate: ship: checking 0123456 contains origin/main; a signal waits for it, up to 25s
```

A head that contains its base goes on to the merge. For a head behind it,
`ship` reads the pull request once more: merged meanwhile at the judged head
(by a sibling run or a person) ends 0 as already merged, and a moved head or
a closed pull request ends 12 as such. Otherwise it ends exit 12 `behind`,
nothing merged, with the commands to run on the pull request's branch:

```
greengate: ship: why: head 0123456 does not contain origin/main; nothing was merged; run these on the pull request's branch
greengate: ship: next: git rebase origin/main
greengate: ship: next: greengate land --force
greengate: ship: next: greengate ship 12
```

An answer git did not give (no base in the pull request, a failed fetch, a
missing head, any other exit) ends exit 11 `unreadable` with nothing merged,
or exit 12 `rejected` after a refused merge request. A signal during the git
calls is acted on once they end, up to 25 s later: 130 or 143 before any
merge request, 12 after a refused one. With Forgejo merging off,
nothing is merged and git is not asked. The merge request is pinned to the
head, not to the base: a sibling merge that lands between this check and the
merge is not caught. Only the forge's own rule that a branch be up to date
closes that window. The rule is greengate ADR-0033.

## Losing a race with a sibling merge

Two `ship` runs that merge into one base at once race: the forge merges one
and refuses the other, because the base moved under it. Forgejo answers 409
(`PushRejected`, `merge push out of date`). While it re-tests the pull
requests on the moved base, it answers 405 "Please try again later" and reads
`mergeable: false`. GitHub answers 405 "Base branch was modified". `ship`
does not stop there. It runs up to 3 merge rounds, about 5 s then 7.5 s
apart: re-read the pull request, merge if it is open at the judged head and
mergeable and still containing its base, read it back. Each round is announced on
stderr before its pause:

```
greengate: ship: merge lost a race with another merge (1/3); retrying in 5s
greengate: ship: not mergeable (1/3), forge may be re-testing; retrying in 5s
```

A request is asked again only after such a refusal whose read-back shows the
pull request still open at the judged head. A request whose outcome is
unknown is never repeated. A refusal whose read-back shows a moved head, a
closed pull request or nothing readable ends exit 12 at once: the forge said
no, so nothing merged. A 409 for a real conflict or a moved head also
costs the rounds, about 12.5 s, before it ends exit 12. After the last round,
exit 12 `rejected` means three refusals in a row, and exit 12 `conflicting`
means three reads that showed the pull request not mergeable (a real
conflict, or a forge still re-testing it). Run `greengate ship` again, or
rebase first when it is a real conflict. A pause that would end past the
verb's deadline ends exit 75 instead, with nothing merged. Since a sibling
merge moved the base, the next round usually finds the head behind it and
ends exit 12 `behind`: only a refusal whose base did not move merges with no
new push. The rule is greengate ADR-0033.

The first read of the pull request waits the same way. A pull request that
reads open and not mergeable before any check is judged may only be under
Forgejo's re-test, so `ship` reads it up to 3 times, about 5 s then 7.5 s
apart, before it says so:

```
greengate: ship: not mergeable (1/3), forge may be re-testing; retrying in 5s
```

So a green pull request whose re-test ends inside that window of about 12.5 s
merges with no new push. A longer re-test still ends exit 12 `conflicting`,
and so does a real conflict, about 12.5 s later than it would without the
re-reads: run `greengate ship` again, or rebase and push first when it is a
real conflict. A GitHub pull request that reads both `CONFLICTING` and `DIRTY`
ends at once. When the last of the re-reads fails, the run ends exit 11. These
pauses and the merge rounds are counted apart, so together they can pause for
25 s, 30 s at most, inside the verb's deadline; `--wait 0` pauses too. With no
check reported at all, a pull request that reads not mergeable during the wait
still ends at the first such read.

## Exit codes

| Code | Meaning |
| ---- | ------- |
| 0 | Merged and verified (or the pull request was already merged). |
| 1 | Environment or credential failure: no `origin`, unknown forge, Forgejo merging off, bad `~/.netrc`, pull request unreadable, or the lookup of the branch's pull request failed. |
| 2 | Usage error: unknown argument, bad or too large `--wait`, more than one pull request. |
| 3 | The pull request does not exist: named by number, or the current branch has none. |
| 10 | A check is red. Nothing was merged. |
| 11 | Blocked or unreadable before the merge request: a check that cannot be judged, five failed reads in a row after a good one (with none ever good it is 1), the pull request could not be re-read before the merge, git could not say whether the head contains its base, or another worktree holds the pull request's place in the merge line. Nothing was merged. |
| 12 | Not mergeable: behind its base, closed, conflicting, head moved, base changed, merged at another head, or the forge rejected the merge request (after a lost race, three times in a row). Also a signal after a refused merge request. |
| 13 | Outcome unknown: the merge was requested and the result could not be read, or the pull request does not read as merged. |
| 75 | Checks still pending at the cap, another pull request holds the merge turn, or green with too little time left in this call to merge (on Forgejo, from about 240 s, or 215 s after a slow base check). The last stderr line is `rerun: greengate ship <pr>`, with `--wait N` when it is not 540. Run it again. Nothing was merged. |
| 130 | SIGINT before any merge request. Nothing was merged. |
| 143 | SIGTERM before any merge request. Nothing was merged. |

A signal that arrives after a merge request does not change the exit:
verification finishes first and the exit is 0, 12 or 13. No further round
starts after it.

## Standard output and standard error

Standard output carries the result only. Without `--json`, a merge prints one
line of at most 79 characters, `merged #<pr> <sha7>; live: <state>` (or
`already merged ...`), and nothing else; every other exit prints nothing there.
With `--json`, exactly one JSON object is printed, on every exit that reaches
a result (`--help` is exempt: it prints the usage line and exits 0):

```
{"verb":"greengate ship","target":"12","state":"ok","exit":0,"elapsed_s":31,"cap_s":540,"polls":3,"detail":{"status":"merged","pr":12,"sha":"...","checks":[...],"live":"...","why":""},"status":"merged","pr":12,"sha":"...","checks":[{"name":"build","outcome":"pass"}],"live":"fast-forwarded to abc1234"}
```

`state` is `ok` (0), `bad` (10), `blocked` (11, 12, 13), `pending` (75),
`stopped` (130, 143) or `error` (1, 2); `rerun` is present at 75, 130 and 143.
The former keys (`status`, `pr`, `sha`, `checks`, `live`) stay at the top level
and inside `detail` for one release; read them from `detail`.

`status` is one of `merged`, `red`, `pending`, `blocked`, `closed`,
`conflicting`, `behind`, `head-moved`, `foreign-merge`, `rejected`, `unknown`,
`interrupted`, `environment` or `usage`. `outcome` is `pass`, `pending`, `red`
or `blocked`.

Standard error carries everything else, each line prefixed `greengate: ship:`:
progress notes while waiting, `why:` with the reason for a non-zero exit, and
`next:` with a hint. At 75, 130 and 143 the last line is
`rerun: <command>`, a command a shell runs as it stands. A failure under `--json` still goes to
standard error and sets the exit status.

## Configuration

`ship` reads `git config` keys under `greengate.ship.`:

| Key | Meaning |
| --- | ------- |
| `greengate.ship.forge` | `github` or `forgejo`; overrides the forge guessed from the origin URL. |
| `greengate.ship.forgejo-merge` | `on` (also `true`, `1`, `yes`) lets `ship` merge on Forgejo. Unset, `ship` exits 1 on a Forgejo remote. |
| `greengate.ship.client-cert` | Client certificate path passed to `curl --cert` on Forgejo, for a forge behind mutual TLS. |
| `greengate.ship.client-key` | Private key path passed to `curl --key`, used with `client-cert`. |
| `greengate.ship.merge-turn` | Path of `merge_turn.py` (`~/` expands), or `off` to merge without the line. Unset: `~/.claude/skills/merge-when-green/merge_turn.py`, when it is there. |

When `greengate.ship.client-cert` is unset, `ship` uses the file named by `SSL_CLIENT_CERT` (one file holding the certificate and key, as curl and npm read it); no other variable is read. A request to a curl-backed forge (anything but GitHub) that fails in TLS with neither set says so and names both ways to set one; whether a server needs a client certificate is its operator's choice, so the message says "if this forge needs one".
| `greengate.ship.mode` | Reserved for a later release. This release does not read it. |

On Forgejo, credentials come from `~/.netrc` (or the file named by `NETRC`),
which must not be readable by group or others.

## Time and signals

Every forge call runs under a 25 second deadline and a 4 MiB output cap; the
Forgejo merge request gets 305 seconds, and one call of the merge line's
script 50. The fast-forward's git calls have their
own limits. A signal that arrives during a merge request takes effect once the
request and its verification are over, up to 330 seconds later on Forgejo.
SIGINT and SIGTERM stop the poll loop between rounds. One that arrives while
`ship` asks for the merge turn waits for that call, up to 55 seconds. `ship`
then leaves the merge line, up to 55 seconds more, and says so. A second signal
ends `ship` at once: the leave already started may still finish by itself, and
otherwise the place expires within 30 minutes.
