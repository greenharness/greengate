//! The raw POSIX calls a signal handler is built from, shared by the
//! handlers this crate installs: `staged_only`'s restore-then-die handler and
//! `cluster sign --watch`'s stop flag (a second signal re-raised to die).
//!
//! Externs rather than a dependency: `scripts/check-no-deps.sh` keeps this
//! binary crate-free, and these are libc calls with stable signatures —
//! `pipe`/`read`/`write` need nothing beyond plain integers and byte pointers,
//! so unlike `sigset_t`-based APIs there is no opaque, platform-varying struct
//! layout to get wrong by hand.

// Numeric literals rather than a `libc` import: unlike `sigset_t`-based APIs
// these four numbers are fixed by POSIX on every platform this runs on.
pub(crate) const SIGHUP: i32 = 1;
pub(crate) const SIGINT: i32 = 2;
pub(crate) const SIGQUIT: i32 = 3;
pub(crate) const SIGTERM: i32 = 15;
/// `signal(2)`'s default action.
pub(crate) const SIG_DFL: usize = 0;
/// `signal(2)`: ignore the signal.
pub(crate) const SIG_IGN: usize = 1;
/// `signal(2)`'s failure return, `(void (*)(int))-1`.
pub(crate) const SIG_ERR: usize = usize::MAX;

extern "C" {
    #[link_name = "signal"]
    fn libc_signal_raw(sig: i32, handler: usize) -> usize;
    #[link_name = "getppid"]
    fn libc_getppid_raw() -> i32;
    #[link_name = "kill"]
    fn libc_kill_raw(pid: i32, sig: i32) -> i32;
    #[link_name = "raise"]
    fn libc_raise_raw(sig: i32) -> i32;
    #[link_name = "pipe"]
    fn libc_pipe_raw(fds: *mut i32) -> i32;
    #[link_name = "read"]
    fn libc_read_raw(fd: i32, buf: *mut std::ffi::c_void, count: usize) -> isize;
    #[link_name = "write"]
    fn libc_write_raw(fd: i32, buf: *const std::ffi::c_void, count: usize) -> isize;
}

/// `signal(2)`: `handler` is [`SIG_DFL`] or an `extern "C" fn(i32)` cast to
/// `usize`.
pub(crate) unsafe fn libc_signal(sig: i32, handler: usize) {
    unsafe {
        libc_signal_raw(sig, handler);
    }
}

/// `signal(2)` returning the handler it replaced: [`SIG_DFL`], [`SIG_IGN`], a
/// handler's address, or [`SIG_ERR`].
///
/// # Safety
/// `handler` is [`SIG_DFL`], [`SIG_IGN`], a value this call returned, or an
/// async-signal-safe `extern "C" fn(i32)`.
pub(crate) unsafe fn libc_signal_previous(sig: i32, handler: usize) -> usize {
    unsafe { libc_signal_raw(sig, handler) }
}

/// `getppid(2)`: this process's parent, or whoever adopted it.
pub(crate) fn libc_getppid() -> i32 {
    // SAFETY: takes no arguments and cannot fail.
    unsafe { libc_getppid_raw() }
}

/// `kill(2)`: 0 sent, -1 failed (the pid is gone, or not ours).
///
/// # Safety
/// `pid` must name a process the caller owns and has not reaped.
pub(crate) unsafe fn libc_kill(pid: i32, sig: i32) -> i32 {
    unsafe { libc_kill_raw(pid, sig) }
}

pub(crate) unsafe fn libc_raise(sig: i32) {
    unsafe {
        libc_raise_raw(sig);
    }
}

pub(crate) unsafe fn libc_pipe(fds: *mut i32) -> i32 {
    unsafe { libc_pipe_raw(fds) }
}

pub(crate) unsafe fn libc_read(fd: i32, buf: *mut u8, count: usize) -> isize {
    unsafe { libc_read_raw(fd, buf.cast(), count) }
}

pub(crate) unsafe fn libc_write(fd: i32, buf: *const u8, count: usize) -> isize {
    unsafe { libc_write_raw(fd, buf.cast(), count) }
}
