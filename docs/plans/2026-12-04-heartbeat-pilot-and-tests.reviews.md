# f21: heartbeat pilot and tests — full reviews

## Round 1 (body 6b4076c32069)

- backend (sonnet, 21k, 27 s): approve-with-changes. 1 medium: the seam moves the beat in every test-hooks build; run the whole suite and grep stderr assertions (accepted). 2 medium: no wall-time numbers; sleep through the scale (accepted, as the stream-triggered release). 3 low: name `scaled(Duration::from_secs(s.next_beat))` (accepted). 4 low: provenance with the session id, byte-for-byte check (accepted).
- tui (sonnet, 15k, 23 s): approve-with-changes. 1 medium: the pasted line may carry paths; paste the `still running:` line only, redacted (accepted). 2 low: drop the holder once the beat is read from stderr, with a deadline (accepted). 3 low: assertions print captured stderr (accepted).
- lang:rust (sonnet, 24k, 29 s): approve-with-changes. 1 medium: name the release helper, `common::scaled`, `release_after` unchanged (accepted). 2 medium: only the comparison is scaled; assert no elapsed text (accepted). 3 low: own `slot_dir` each, parallel (accepted). 4 low: widen the slack (rejected: the release waits on the line itself). 5 low: seam revert as the failing control (no edit, already there).
- unix (sonnet, 16k, 26 s): approve-with-changes. 1 medium: redact home path and user, no transcript path (accepted). 2 medium: exact seam expression, elapsed real (accepted). 3 low: deadline, fail fast with the scale unset (accepted). 4 low: Holder RAII (accepted). 5 low: the offered run sets no `GREENGATE_ON_BUSY` (accepted).

## Round 2 (body f276df688b06)

- backend (28k, 16 s): approve-with-changes; all four resolved. New low, carried into implementation: drop the "80 s" clause; the holder must not outlive a failed assertion.
- lang:rust (28k, 9 s): approve-with-changes; resolved. New lows, carried: the reader drains stderr to EOF; state the scale check as at most 0.5.
- tui (19k, 8 s): approve; all three resolved.
- unix (20k, 10 s): approve; all five resolved. New low, carried: the main thread waits with `recv_timeout` on a channel.

## Codex (final)

- approve-with-changes. medium, carried: the beat deadline bounds the beat, not the run; bound the hook's completion too. low, carried: `sh -c true` and exit 0 do not show the gate ran after the release; write a marker and assert it, and no deferral.
