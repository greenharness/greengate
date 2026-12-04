+++
type = "task"
mode = "afk"
status = "closed"
blocked_by = []
repos = ["greengate"]
+++
# Homebrew rust 1.100 shadows the rustup 1.94.1 pin, so clippy fails on posix_signal.rs

## Question

Homebrew rust 1.100 sits first on PATH and shadows the rustup 1.94.1 pin, so
clippy fails on `posix_signal.rs` with `suspicious_runtime_symbol_definitions`
on `read` and `write`. Should the signatures be fixed to `c_void`, or should
the gate's cargo honour `rust-toolchain.toml`?

## Look at

- `crates/greengate/src/posix_signal.rs`: the `read` and `write` definitions
  the lint names.
- `rust-toolchain.toml`, and how the pre-commit gate finds cargo and clippy.
- `which -a cargo` on this machine (Homebrew before `~/.cargo/bin`). The
  workaround until this is decided is `PATH=$HOME/.cargo/bin:$PATH` in front
  of the commit.

## Answer looks like

A recorded choice between the two fixes in the Resolution, and the chosen fix
merged, so the gate passes with the stock PATH and clippy runs on the pinned
1.94.1.

## Resolution

gist: both fixes are already on main: #549 declared `read`/`write` with `c_void`, and the clippy gate has run `rustup run <pin> cargo` since September; the 11-28 failures were hand-run `cargo clippy`, not the gate.

- **The signatures (the first fix).** `crates/greengate-runtime/src/posix_signal.rs:27-30` declares `read` and `write` with `*mut`/`*const std::ffi::c_void`, the libc types the newer lint checks. They landed in #549 (9fe94b03, 2026-11-28, "posix_signal declares read/write with c_void, as the current toolchain's clippy requires"), the day this ticket was filed.
- **The gate already honours `rust-toolchain.toml` (the second fix).** `resolve_cargo` (`crates/greengate-runtime/src/hooks/rust_tools.rs:214`) runs `rustup run <pin> cargo` whenever a pin and a rustup exist, and `cargo_for` fails with a named cause when the cargo that would run is not the pinned version. This has been there since 2026-09-21 (4c178f0b), written for exactly this shadow. The failures quoted in the promote-off-switch, queued-heartbeat and fleet-drops-aval-names plans were each an agent's own `cargo clippy --workspace …` in its verification loop. A bare `cargo` takes PATH's first cargo, which the gate cannot reach.
- **Proof, 2026-12-04, on 0c7cf3d5.** A stub `cargo` that answers `cargo 1.100.0` and exits 101 was put first on PATH. A one-line change to `posix_signal.rs` was staged and `greengate run pre-commit-clippy` was run. Result: `ok clippy 87.0s`, exit 0, and the stub was never called (0 `SHADOW` lines in the log). The probe was then reverted.
- **This machine now.** The Homebrew `rust` formula is gone: `/usr/local/Cellar` holds `rustup` 1.29.3 only, and `brew uses --installed rust` lists nothing that would pull it back. `which -a cargo` gives `~/.cargo/bin/cargo` alone, and `cargo clippy --version` reports `clippy 0.1.94`. So the `PATH=$HOME/.cargo/bin:$PATH` workaround is no longer needed for anything.
- **Left as is.** A hand-run `cargo` follows PATH. That is the person's shell setup, not greengate's: the gate stays correct either way, and CI uses the pin. The host-slot-admission map's Lessons still recommend the PATH prefix; that line is stale but harmless, and it belongs to that map's driver.
