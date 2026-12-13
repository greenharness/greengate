+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# The "release the next patch version" message fires after a recoverable Sigstore 500

## Question

The v6.16.0 release (run 48789419842, t42) met Sigstore's `(500) unexpected result from transparency log` on five attempts, each on a different package, and a re-run of the failed job published more each time until the root went up. The one-package-at-a-time progress shows the 500 is recoverable, yet `scripts/publish-npm.sh` ends on "Release the next patch version" when a retry after a 500 meets a 409 for a tarball Sigstore logged but npm never stored. Can the script tell that 409 from a true lost version, or word its message so a person is not sent to burn a version while a re-run still works?

## Look at

- `scripts/publish-npm.sh` (the transient branch and the 409 message, about lines 100-125) and `scripts/test_publish_npm.sh`.
- t42's Resolution (docs/programmes/host-slot-admission/t42-release-slot-run-detach.md), and f59's Resolution (a lost version stays burned).

## Answer looks like

A Resolution that says whether the message was wrong in a real case (with the run's log line) or right, and a merged change to the wording or the branch, with a test case.

## Resolution

gist: The "next patch" message was wrong on a pure 500 (f59 fixed it) and is now preceded by "re-run the failed job once, a few minutes later" for a 409 on an unlisted package.

Real case: run 48789419842's job logs (attempts 1, 2 and 3) print "`@greenharness/greengate-linux-arm64-gnu@6.16.0` is NOT on npm, and Sigstore already logs this exact tarball (409)" and "Release the next patch version" right after `(500) unexpected result from transparency log`, with no 409 anywhere in the log; the next re-run published the package. f59's script now retries a 500. A 409 after a 500 did not occur in that run; but npm lists a version late (about two minutes in t42 and f60), longer than `listed()`'s 30 s, so a 409 can meet an accepted package. The message now says to re-run once first, and to burn a version only if the re-run ends on the same message. Plan: docs/plans/2026-12-13-npm-409-says-rerun-once-first.md.
