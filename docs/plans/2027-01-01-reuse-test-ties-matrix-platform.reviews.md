# Reviews: the reuse test ties a matrix leg to its platform

Round 1 (all sonnet), every finding accepted:

- backend: approve-with-changes. Test names must hold `reuse`; distinct assertion messages; edit a CRLF-normalised copy. 26k, 22 s.
- lang:rust: approve-with-changes. `assert_ne!` prints the workflow and could satisfy `should_panic`; one loader that normalises CRLF. 25k, 27 s.
- tui: approve-with-changes. Each assertion names the job, the side and the wanted value; test names hold `reuse`. 17k, 27 s.
- unix: approve-with-changes. Test names hold `reuse`; `--merge-base` in the diff check. 17k, 19 s.

Round 2, on the final body: no finding.

- backend: approve. 35k, 20 s.
- lang:rust: approve. 31k, 17 s.
- tui: approve. 17k, 15 s.
- unix: approve. 15k, 13 s.
- codex (high effort): approve, no finding.
