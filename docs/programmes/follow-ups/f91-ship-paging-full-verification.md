+++
type = "task"
mode = "afk"
status = "open"
blocked_by = []
repos = ["greengate"]
+++
# Verify f85's status paging with the full test suite and a real head of more than 50 contexts

## Question

f85 (greengate#822) changed `ship` to read every page of a Forgejo head's statuses. Its session ran `cargo test -p greengate --test it ship` and the `greengate-runtime` forge tests, and the earlier all-package `ship` run passed before the review fixes. It did not run the plan's full `cargo test -p greengate-runtime -p greengate`, and it did not run `ship` against a real Forgejo head with more than 50 contexts; only a fake `curl` has exercised the paging. Do the full test packages pass on the merged tree, and does `ship` page through a real head with more than 50 contexts?

## Look at

- f85's Resolution: the verification it ran and the gap it names.
- The plan's Verification item for the full packages.
- A Forgejo head with more than 50 statuses on the homelab Forgejo (the homelab PR 2402 head had 46; look for a head that exceeds 50, or record that none exists).

## Answer looks like

The full `cargo test -p greengate-runtime -p greengate` output on origin/main, with its pass or failure counts. For the real head: the `ship` run's page requests and its judgment, or a note that no head above 50 contexts exists and so the real-head check cannot run.

## Done when

The full package run's result is recorded with its counts, and the real-head check is either passed with its page evidence or recorded as not possible, with the reason.

## Handoff

2026-12-22, held: the test half is done, the real-head half needs a renewed client certificate.

**Full packages: pass on origin/main 211076035**, with one caveat about how they were launched. macOS, toolchain 1.94.1, `-p greengate-runtime -p greengate --no-fail-fast`, run as four target selections because the host was at load 200 to 1000:

| Selection | Passed | Failed | Ignored |
|---|---|---|---|
| `--lib --bins`: greengate-runtime | 1238 | 0 | 1 |
| `--lib --bins`: greengate | 10 | 0 | 0 |
| `--test it` | 1054 | 3 | 0 |
| `--test timing` | 7 | 0 | 9 (real-clock load scenarios, run by `make test-load`) |
| `--doc` | 0 | 0 | 0 |

All 34 `ship::` integration tests passed. The 3 failures are not about `ship`, and come from the launcher:

- `slot_run::a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall`
- `slot_run::a_timed_out_wait_exits_75_without_running_anything`
- `slot_run::the_cap_has_one_flag_an_alias_and_a_limit`

That run was started with `greengate slot run --detach`, whose worker carries `GREENGATE_SLOT_DETACHED=1` (`slot_cmd.rs`). With the variable set by hand all 3 fail again; without it all 3 pass (two plain runs, one under `slot run --now`). The tests' `configure` does not clear it, and the detached worker appears to pass it on to the command it runs.

**Real head: not checked.** Heads above 50 contexts do exist, so "not possible" is not the answer. Read from the Forgejo database: up to 73 distinct contexts (homelab PR 2416, merged). The merged-tree binary was run against a real one and stopped before any status page:

    $ greengate ship 1620 --wait 0 --json      # in the homelab checkout
    cannot read the pull request: curl: (56) ... sslv3 alert certificate expired    (exit 1)

`~/.config/mtls/daddyshome-client.crt` expired on 2026-12-22 16:22:40 GMT. Renewing it needs the person's Authelia login; the exact steps are in homelab's follow-ups ticket t182-renew-daddyshome-client-certificate. The gateway was not bypassed.

**Next action**, once `openssl x509 -in ~/.config/mtls/daddyshome-client.crt -noout -enddate` shows a new date:

1. Pick a head. homelab PR 1620 (69 contexts, 3 red) is the only open PR above 50, but it conflicts with its base, so `ship` ends 12 `conflicting` before it reads a check. Every mergeable open PR had 49 or fewer. Look again, and take only a PR with a red or pending context, since `ship` merges a green one. If none fits, use a scratch repository under the `fredericrous` organisation: a mergeable PR whose head has 55 posted statuses, one of them `pending` and on page 2.
2. Build this tree and run `ship <pr> --wait 0 --json` with a `curl` wrapper first on `PATH` that logs only the request URL. Expect `page=1`, `page=2` and a last page that adds nothing, a check count above 50, exit 75 (pending) or 10 (red), and no `/merge` request.
3. Write the Resolution with a `gist:` line, set `status = "closed"`, remove this section, and open the PR.
