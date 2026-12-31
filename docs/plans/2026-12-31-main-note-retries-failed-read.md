---
status: done
branch: prog/follow-ups/f480-greengate-main-note-retries-failed-read
repos: [greengate]
adrs: [ADR-0041, ADR-0087, ADR-0094]
ticket: decisions:follow-ups/f480-greengate-main-note-retries-failed-read
plan-id: p-01MB6A5KZ19QMMQZYVYNJZ77W2
---
# Main note retries a failed read

## Review panel

📍 greengate · 1 phase · 1 release · 713 words · next: implement Phase 1. Panel: backend, lang:rust, platform, tui, unix (sonnet-5-6), codex.
**Verdicts:** 4 approve, 1 approve-with-changes; 1 carried; words 529 → 713 (×1.35).
👉 **Decide:** none; past ×1.25 growth accepted by the agent (ADR-0080): the additions are test and message fixes.
📄 Full reviews: [sidecar](2026-12-31-main-note-retries-failed-read.reviews.md)
**Changed by review:** last failed poll prints only the refusal; error wrapped, never cut; all four reads tested.

## Picture

```
 poll --> read origin --failed--> today: exit 3, tag refused
            |                     after: retry line, sleep, poll again
            |--note names gate--> exit 0
            `--no note----------> sleep, poll again
 wait over: last read failed -> exit 3 ; last read clean -> exit 1
```

A poll that cannot read origin used to end the release, and after this plan
it waits for the next poll until the wait runs out.

## Goal

The wait step (`gg_main_note`) of a `v*` tag's `evidence` job in the Rust, Go
and Python CI templates no longer
refuses a signed tree because one read of origin failed. A failed read is
polled again, like a missing note, until the wait ends.

## Non-goals

- The JS templates' `gg_signed_note`, inside the `release evidence` snippet: it
  has the same early exit and is a separate follow-up (a ticket leftover).
- The verify step after the wait (`greensummit`), which fetches the notes again:
  a failed read there still refuses the tag (a ticket leftover).
- The wait and poll values, the job timeouts, `gg_main_verified`.
- A time limit on a single hanging git command.

## Code review

- greengate: backend, lang:rust, unix

## Behaviour

`gg_main_note <gate> <tree> <wait-s> <poll-s>`:

- A read of origin that fails (`ls-remote`, `fetch`, `git notes list` or
  `show`) with wait left prints this on stderr, in place of that poll's
  `waiting for` line, and the poll goes on (the deadline is checked first: the
  last failed poll prints only the refusal):
  `evidence: could not read origin's notes (<elapsed>/<wait> s), retrying:`
  then git's last line, wrapped with `fold -s -w 76` and indented two spaces,
  never cut (the HTTP status is at its end).
- A later poll that reads a note naming the gate returns 0.
- When the wait ends and the last poll could not read origin: exit 3, with the
  existing `could not read refs/notes/greensummit from origin` message, git's
  last line (wrapped the same way) and `next: check the network and the job token`.
- When the wait ends and the last poll read origin and found no note: exit 1,
  as today.
- Exit 0 and 2 are unchanged. A lasting failure (a token with no read access)
  is now refused at the end of the wait instead of at once, holding its runner
  slot until then; the retry lines show it from the first poll.
- The release note says: a workflow already copied from a template gets the
  retry only after `greengate ci-snippets` rewrites its `main note` block (the
  same step after a revert release), and a run whose retry lines show a bad
  token is best cancelled.

## Phases

- [x] Phase 1 — retry in the snippet and its six template copies, with tests
  and a release note; the snippet's header comment now says return 3 is "the
  last poll of the wait could not read origin": `crates/greengate-runtime/templates/ci-snippets/main-note.txt`,
  `templates/ci/github/rust.yaml`, `templates/ci/github/go.yaml`,
  `templates/ci/github/python.yaml`, `templates/ci/forgejo/rust.yaml`,
  `templates/ci/forgejo/go.yaml`, `templates/ci/forgejo/python.yaml`,
  `crates/greengate/tests/it/ci_templates.rs`, `docs/ci.md`,
  `changes/main-note-retries-failed-read.md`

## Decision log

- 2026-12-31 — exit 3 means "the last poll could not read origin", not "a read
  failed at some point": an earlier blip followed by clean reads that find no
  note is a missing note (exit 1). decided-by: agent (ADR-0080).
- 2026-12-31 — every failed poll is printed (a header and git's wrapped
  line per poll, about 90 polls over 45 min), so a bad token is visible before the refusal.
  decided-by: agent (ADR-0080).

- 2026-12-31 — `reliability.retries-are-bounded`: this is a poll of an awaited
  state, not a retry of a failed call. It keeps its fixed 30 s interval, is
  bounded by the wait, and does not tell a 4xx from a transient failure, as the
  ticket asks a failed read to count like a missing note. decided-by: agent
  (ADR-0080).

## Verification

- Phase 1: the rust template's snippet under a stub `git` that fails the first
  `ls-remote`, `fetch`, `notes list` or `notes show` (one run each), over a
  signed tree → exit 0 with the retry line.
- Phase 1: every read fails, wait 5 s, poll 1 s → more than one retry line,
  no `waiting for` line, every line at most 80 columns, exit 3 naming git's
  error.
- Phase 1: the first read fails, later reads find no note, wait 5 s → exit 1.
- Phase 1: the first read finds no note, every later read fails, wait 5 s →
  exit 3 naming git's error.
- Phase 1: the embedded snippet under real `git`, origin
  `http://127.0.0.1:1/nope.git`, wait 5 s, poll 2 s → retries, then exit 3.

Observed on 2026-12-31, tree b1277f510e6a:

- `ls-remote`, `fetch`, `notes list`, `notes show` each failed once over a
  signed tree → exit 0, one `sleep 1`, the whole error line in the retry.
- Every read failing → five sleeps, five retry headers, exit 3, the 503 line
  in the refusal, no `waiting for` line, all lines at most 80 columns.
- First read fails, then no note → exit 1. No note, then every read fails →
  exit 3.
- Real `git`, unreachable origin → retry blocks at 0, 2 and 4 s, then the
  refusal with git's `Couldn't connect to server`, exit 3.
- `cargo test -p greengate --test it ci_templates` → 43 passed, the
  template-identity tests among them.

## Implementation review

- implementation-review (opus): approve-with-changes; 4 fixed; Delta approve-with-changes, 1 fixed (this commit); 139k tokens, 95 s.
- backend, unix: approve, nothing to change; 67k + 50k tokens, 61 s.
- lang:rust: approve; closure shadowing fixed (`wait_for_note`); 46k tokens, 25 s.

## Outcome

Shipped Phase 1: the wait step retries a failed read. Not done here: the JS
`gg_signed_note` and the `greensummit` verify fetch keep their early refusal.
A real forge run was not exercised.

<!-- panel: repos=greengate adds= reviewers=backend,lang:rust,platform,tui,unix body-sha=c6acc39933c4 -->
