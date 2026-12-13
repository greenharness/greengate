+++
type = "task"
mode = "afk"
status = "open"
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
