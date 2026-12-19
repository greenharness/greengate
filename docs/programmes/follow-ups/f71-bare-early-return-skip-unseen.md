+++
type = "task"
mode = "afk"
status = "open"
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
