+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# A bare early `return` in a Rust or Go test is not refused

## Question

f69 (ADR-0117, greengate#764) refuses the Rust print-and-return skip
(`eprintln!`/`println!` of a message starting `skip`, then `return`) and the
Go `t.Skip(`, `t.Skipf(`, `t.SkipNow(` forms. A test that returns early with
no message at all is still invisible to the check, and `docs/test-skips.md`
says so. Should `ban_terms` catch a bare early `return` in a `#[test]` fn or
a Go test, or is review the right place for it?

## Look at

- `crates/greengate-runtime/src/hooks/ban_terms.rs`: `rust_skip_return` and
  `blank_go`, which decide what counts as a skip today.
- `docs/test-skips.md` (the "not seen" note) and ADR-0117 (`code.test-skip-in-ci`).

## Answer looks like

Either a check that refuses a bare `return` in a test body with a table row
in `crates/greengate/tests/it/ban_terms.rs` for both the refused and the
accepted forms, or a Resolution that keeps it to review and says why. A bare
`return` is common in non-skip code, so a check that is too broad would refuse
real tests.

## Resolution

gist: a bare early `return` in a test stays with review; `ban_terms` does not refuse it.

A bare `return` is not a skip signal. Guard clauses, `Result`-returning tests,
an early exit once the assertions are done, and a `return` inside a loop or a
closure are all real tests. `ban_terms` reads blanked text, not a parse tree:
it cannot tell which `fn` a `return` belongs to, nor whether the test had
asserted anything before it. A check broad enough to see the skip would refuse
real tests; one narrow enough not to would be the print-and-return check again.
The convention (ADR-0117) is that a skip says `skip` and goes through the
helpers, so a skip is greppable and refused; a silent `return` breaks that
convention and is a review finding. No code change; `docs/test-skips.md` gives
this reason beside its "not seen" note.

decided-by: agent (ADR-0080); reopen: set status = "open" in docs/programmes/follow-ups/f71-bare-early-return-skip-unseen.md
