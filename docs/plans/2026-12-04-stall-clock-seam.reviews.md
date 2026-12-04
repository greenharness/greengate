# Full reviews: A clock seam for the slot line's stall

All seats ran on sonnet. Round 1 on body 1b28aa39c22f, round 2 on dd4185b3f5ca.

## Round 1

- architect, approve-with-changes (21k, 18 s): crate `LineClock` trait so the crate composes the stall inputs and `admitted_at` stays private (accepted, the design); clock read up to twice per poll (accepted); monotonic contract and a stepped-wall test (accepted); gate Phase 3 on the publish (accepted); constructor helper (rejected: no new field).
- backend, approve-with-changes (21k, 25 s): fold the clock into `Sleeper` (accepted, merge); gate Phase 3, exact minor (accepted); 100 ms threshold and a bounded failure run (accepted); redraw the picture (accepted); say the row text is unchanged (accepted).
- platform, approve-with-changes (16k, 17 s): exit check on the publish (high, accepted); exact minor (accepted); read the release's scope first, yank for rollback (accepted); internal dependency pins (accepted).
- po, approve-with-changes (17k, 15 s): weigh the stay-put exit (high, accepted); threshold and rollback trigger (accepted); paced vs clocked identical (rejected: identical by construction); cite `take()` (accepted); gate on publish (accepted).
- tui, approve-with-changes (15k, 12 s): assertion message naming the clock origin (accepted); `admitted_at` rustdoc (moot, private); row text unchanged (accepted).
- lang:rust, approve-with-changes (30k, 31 s): third `admitted_at` caller and tuple tests (moot, private seam unchanged); `ManualClock::at_wall_now()` (accepted); `LineTime` non_exhaustive (moot); six literal sites (moot, no field); exact minor (accepted).
- unix, approve-with-changes (17k, 18 s): reads up to twice, no advance on read (accepted); stamp not cached (accepted); stamp ahead of now tested (accepted); `saturating_sub` (accepted).

## Round 2

- architect, approve (30k, 10 s). Carried: `Sleeper` now pauses and tells time, split if a third use appears; comment the process-wide `OnceLock` origin.
- backend, approve (35k, 14 s). Carried: reword "must not advance on read" as "a read has no side effect".
- platform, approve (24k, 8 s). Carried: word the pin as the minor Phase 2 published.
- po, approve-with-changes (25k, 9 s). Carried: pin read from the registry, not assumed (medium); a crate test counting clock reads per poll.
- lang:rust, approve (40k, 17 s). Carried: note other stall tests now see a manual `wall_ms` and still do not stall; keep "never goes back" in the rustdoc; the adapter is a concrete struct over `dyn Sleeper`.
- tui, approve (23k, 7 s).
- unix, approve (26k, 11 s). Carried: the wall-jump test keeps `admitted` far in the past so only the monotonic term holds it; state the throwaway run's poll count.



## Codex (final)

- codex, approve-with-changes: Phase 2 omitted `greenharness.toml`, which `release.yaml:66` checks against the tag (high, applied with plan-apply; backend re-ran and approved, 36k, 6 s); a public-entry ceiling test with a nonzero monotonic origin (medium, carried into implementation).
