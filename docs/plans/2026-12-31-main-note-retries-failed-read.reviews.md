# Reviews: Main note retries a failed read

## Full reviews (reference)

Round 1 (body 724e959e116c): architect, backend, lang:rust, platform, po, tui,
unix each approve-with-changes (36k, 45k, 38k, 35k, 39k, 29k, 28k tokens;
27–57 s). Accepted all but architect#3 (a ticket id before approval: the fold
files the leftover).

Round 2 (body c6acc39933c4): backend, lang:rust, platform, unix approve; tui
approve-with-changes (25k, 21k, 17k, 16k, 16k tokens; 11–19 s). Carried into
implementation: tui#1, the stub error is over 76 columns and ends in the HTTP
status, asserted in the retry lines and the refusal.

Codex: approve-with-changes. Carried into implementation: codex#1, assert the
poll cadence (a counting `sleep` stub) so a skipped sleep or an early refusal
fails the test.
