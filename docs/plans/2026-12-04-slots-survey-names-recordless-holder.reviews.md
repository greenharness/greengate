# Full reviews: Slots survey names a recordless holder

All seats ran on sonnet. Round 1 bound body `e019d80cf841`; round 2 and the
final re-runs bound `38a5403243fd`.

## backend — round 1 approve-with-changes (18k, 20 s); round 2 approve-with-changes (27k, 14 s); final re-run resolved (29k, 7 s)

1. blocking, accepted: a published crate's API changes, so `adds=contract`, with an additive-API note.
2. high, accepted: one `lsof` per slot at 3 s each is unbounded; one call, one 3 s budget.
3. medium, accepted: `safe_dir` named everywhere; `record_error` named in Phase 1.
4. medium, rejected: `<result>` placeholders are the template until observed.
5. low, accepted: the fragment is named.
6. low, rejected: the Code review line is plan-panel's proposal verbatim.
- round 2 low, carried into implementation: list the JSON cause tokens and `record_pid`'s type.
- final low, rejected: the Goal's "a current greengate" is lsof's evidence (the 6.2.0 binary), not an inference.

## lang:rust — round 1 approve-with-changes (21k, 30 s); round 2 approve (27k, 13 s)

1. high, accepted: `Status` gets a pub field on a published crate; `unknown == unrecorded.len()` tested.
2. high, accepted: one `lsof` for all files, kill and reap on timeout.
3. medium, accepted: a runner the tests replace.
4. medium, accepted: remove `holders/` after `Waiter::new`; a regular-file failure case.
5. medium, accepted: `etime` parser cases; a `ps` miss gives no age.
6. low, accepted: `make_private` limitation covered by `record_error`.
7. low, accepted: `record_error` printed through greengate's hook warning.
- round 2 lows, carried: `check_private` in a shared `/tmp`; a flock on an unlinked inode (existing behaviour).

## tui — round 1 approve-with-changes (14k, 15 s); round 2 approve-with-changes (19k, 7 s)

1. high, accepted: opener shape `pid P (cmd, running age)`, `, ` join, control characters stripped.
2. medium, rejected: no next-step hint; the pid is the fact to act on.
3. medium, accepted: one 3 s budget.
4. medium, accepted: `unknown (lsof missing|failed|timed out)` and `open_by_error`.
5. medium, accepted: one plain stderr line naming `greengate slots`.
6. low, rejected: lines wrap; nothing rides on column position.
7. low, accepted: `unknown` kept for compatibility.
- round 2 medium, rejected: the env var name is already `GREENHARNESS_SLOT_DIR` (the code's `DIR_ENV`).
- round 2 low, carried: say what `open by: none` means.

## unix — round 1 approve-with-changes (15k, 21 s); round 2 not resolved → blocker (22k, 17 s); final resolved (22k, 49 s)

1. high, accepted: `lsof +c 0 -F0pc`, NUL fields, control characters stripped.
2. high, accepted: exit 0/1 with parsable output is an answer; else unknown; kill and reap; null stdin/stderr; `LC_ALL=C`.
3. medium, accepted: `age_s`, whole seconds.
4. medium, accepted: exit 0 always; `--json` alone on stdout.
- round 2 blocking, accepted: batched `lsof` needs `f` and `n` to attribute each pid to its slot: `-F0pcfn`.
- round 2 medium, carried: key the `ps` parse by pid.

## architect — joined at round 2, approve-with-changes (18k, 15 s)

1. medium, carried: `Status` is not `#[non_exhaustive]`; grep consumers, consider `cargo semver-checks`.
2. medium, carried: name the `Lease` field's shape.
3. low, carried: name the `--json` consumers.
4. low, rejected: placeholders, as backend 4.

## po — joined at round 2, approve-with-changes (15k, 12 s)

1. high, rejected: a release check; this plan cuts no release, and the survey output is its own observation.
2. high, accepted: the lost-record cause is a hypothesis the Phase 1 test reproduces.
3. medium, carried: keep the age; the ticket asks "for how long".
4. medium, carried: rollout order (one PR, both phases).
5. low, carried: `unknown` consumers.

## codex — final, approve-with-changes

1. high, rejected for this plan and filed as a follow-up: with the admission lock busy, the survey reads records only and reports no unrecorded slot; that fallback is existing behaviour this plan does not change.
2. medium, carried: tell an unreadable record (I/O error) from an unparsable one.
