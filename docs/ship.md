# Shipping a pull request

```
greengate ship [<pr>] [--wait SECONDS] [--json]
```

`ship` waits for the checks of a pull request to settle, merges it pinned to
the head it judged, reads the pull request back to verify the merge, and
fast-forwards the live checkout. `<pr>` is a number (a leading `#` is
accepted); without it, `ship` finds the open pull request whose head branch is
the current branch. `--wait` is the deadline in seconds for the checks to
settle (default 3600; `--wait 0` reads the checks once).

The forge is read from the `origin` remote. GitHub goes through `gh`; Forgejo
goes through `curl`. `ship` shells out to those two programs and links no
forge library.

## How it differs from `land`

`greengate land` pushes an explicit sha to the push URL and reports whether
the remote holds it. `ship` starts after the push: it works on a pull request
that already exists, waits on the forge's checks, and asks the forge to merge.

`ship` merges once, directly, with the judged head sha as a pin, so a head
that moved after the checks were read is refused by the forge. It never runs
`gh pr merge` and never enables auto-merge: the merge is a single API request
(`PUT repos/<repo>/pulls/<n>/merge` through `gh api`, or `POST` with
`{"Do":"merge","head_commit_id":...}` to Forgejo) made only after every check
is green.

## Exit codes

| Code | Meaning |
| ---- | ------- |
| 0 | Merged and verified (or the pull request was already merged). |
| 1 | Environment or credential failure: no `origin`, unknown forge, Forgejo merging off, bad `~/.netrc`, pull request unreadable, no pull request found. |
| 2 | Usage error: unknown argument, bad `--wait`, more than one pull request. |
| 10 | A check is red. Nothing was merged. |
| 11 | Checks still pending at the deadline, blocked, or unreadable five rounds in a row, or the pull request could not be re-read before the merge. Nothing was merged. |
| 12 | Not mergeable: closed, conflicting, head moved, merged at another head, or the forge rejected the merge request. |
| 13 | Outcome unknown: the merge was requested and the result could not be read, or the pull request does not read as merged. |
| 130 | SIGINT before the merge request. Nothing was merged. |
| 143 | SIGTERM before the merge request. Nothing was merged. |

A signal that arrives after the merge request does not change the exit:
verification finishes first and the exit is 0, 12 or 13.

## Standard output and standard error

Standard output carries the result only. Without `--json`, a merge prints one
line of at most 79 characters, `merged #<pr> <sha7>; live: <state>` (or
`already merged ...`), and nothing else; every other exit prints nothing there.
With `--json`, exactly one JSON object is printed, on every exit that reaches
a result (`--help` is exempt: it prints the usage line and exits 0):

```
{"status":"merged","exit":0,"pr":12,"sha":"...","checks":[{"name":"build","outcome":"pass"}],"live":"fast-forwarded to abc1234"}
```

`status` is one of `merged`, `red`, `pending`, `blocked`, `closed`,
`conflicting`, `head-moved`, `foreign-merge`, `rejected`, `unknown`,
`interrupted`, `environment` or `usage`. `outcome` is `pass`, `pending`, `red`
or `blocked`.

Standard error carries everything else, each line prefixed `greengate: ship:`:
progress notes while waiting, `why:` with the reason for a non-zero exit, and
`next:` with the command to run. A failure under `--json` still goes to
standard error and sets the exit status.

## Configuration

`ship` reads `git config` keys under `greengate.ship.`:

| Key | Meaning |
| --- | ------- |
| `greengate.ship.forge` | `github` or `forgejo`; overrides the forge guessed from the origin URL. |
| `greengate.ship.forgejo-merge` | `on` (also `true`, `1`, `yes`) lets `ship` merge on Forgejo. Unset, `ship` exits 1 on a Forgejo remote. |
| `greengate.ship.client-cert` | Client certificate path passed to `curl --cert` on Forgejo, for a forge behind mutual TLS. |
| `greengate.ship.client-key` | Private key path passed to `curl --key`, used with `client-cert`. |

When `greengate.ship.client-cert` is unset, `ship` uses the file named by `SSL_CLIENT_CERT` (one file holding the certificate and key, as curl and npm read it); no other variable is read. A request to a curl-backed forge (anything but GitHub) that fails in TLS with neither set says so and names both ways to set one; whether a server needs a client certificate is its operator's choice, so the message says "if this forge needs one".
| `greengate.ship.mode` | Reserved for a later release. This release does not read it. |

On Forgejo, credentials come from `~/.netrc` (or the file named by `NETRC`),
which must not be readable by group or others.

## Time and signals

Every child process runs under a 45 second deadline and a 4 MiB output cap.
SIGINT and SIGTERM stop the poll loop between rounds.
