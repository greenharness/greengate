# A test that skips must not pass in CI

A skip and a pass share an exit code. Rust's libtest has no runtime skip (a
test that prints and returns is reported as a pass, and `cargo test` hides the
output); Go's `t.Skip` reports `SKIP`, which CI treats as green. A test whose
dependency is missing then passes in CI without ever running.

There are two kinds of skip:

- **A missing precondition** (a tool, Docker, envtest, a cluster): skip on a
  laptop, **fail** when `CI=true` or `REQUIRE_TEST_DEPS=true`, with a message
  naming the variable.
- **A platform that cannot run the test** (a macOS-only test on Linux): may
  skip in CI too.

`pre-commit-ban-terms` refuses the raw forms in test code, so each repository
keeps the two helpers in one file. Each helper is ten lines to copy: a
repository does not depend on greengate for it.

## Go — `skipdeps_test.go` (the one file allowed to call `t.Skip`)

```go
package mypkg

import (
	"os"
	"runtime"
	"testing"
)

// requireOrSkip skips on a laptop and fails in CI when dep is missing.
func requireOrSkip(t *testing.T, ok bool, dep string) {
	t.Helper()
	if ok {
		return
	}
	if os.Getenv("CI") == "true" || os.Getenv("REQUIRE_TEST_DEPS") == "true" {
		t.Fatalf("%s is missing; CI=true or REQUIRE_TEST_DEPS=true makes that a failure", dep)
	}
	t.Skipf("%s is missing; set REQUIRE_TEST_DEPS=true to fail instead", dep)
}

// skipUnlessOS skips on any other platform, in CI too.
func skipUnlessOS(t *testing.T, goos string) {
	t.Helper()
	if runtime.GOOS != goos {
		t.Skipf("only runs on %s", goos)
	}
}
```

Call sites: `requireOrSkip(t, haveEnvtest(), "envtest assets")`.

## Rust — `test_deps.rs` (the one file allowed to print-and-return)

```rust
/// True when the precondition holds. Missing: panics when CI (or
/// REQUIRE_TEST_DEPS) is "true", else prints and returns false to skip. Use as `if !dep_or_skip(ok, "amont") { return; }`.
pub fn dep_or_skip(ok: bool, dep: &str) -> bool {
    if ok {
        return true;
    }
    let strict = |v: &str| std::env::var(v).is_ok_and(|x| x == "true");
    if strict("CI") || strict("REQUIRE_TEST_DEPS") {
        panic!("{dep} is missing; CI=true or REQUIRE_TEST_DEPS=true makes that a failure");
    }
    eprintln!("skipped: {dep} is missing; set REQUIRE_TEST_DEPS=true to fail instead");
    false
}
```

A platform skip in Rust is `#[cfg(target_os = "macos")]` on the test, not a
runtime check.

## What the check refuses

- Go, in `*_test.go` other than `skipdeps_test.go`: `t.Skip(`, `t.Skipf(`,
  `t.SkipNow(` (receiver `t`, `b`, `f`, `tb`, or `s.T()`).
- Rust, in a file that holds tests, other than `test_deps.rs`: `eprintln!` or
  `println!` of a literal starting `skip` (any case) followed by `return`.
  A bare early `return` with no message is not seen: review catches it.
  It is kept out on purpose (f71): a bare `return` is common in real tests
  (guards, early exit after the assertions), and the check reads blanked text,
  not the function, so it cannot tell a skip from those.
