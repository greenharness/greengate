//! `amont slot run` and `amont slots` (ADR-0014): the host slots for any
//! command, and who holds them.
//!
//! `amont slot run [--weight N] [--wait S | --now | --detach] [--json] -- <cmd…>` waits for a
//! slot, runs the command with `GREENHARNESS_HOST_SLOT=held:<lease>` (a nested
//! one passes the inherited marker through), passes its exit
//! status through and frees the slot when the command exits. The wrapper
//! alone holds the slot: its descriptors are close-on-exec, so a daemon the
//! command leaves behind never keeps it. A wait ends, with exit 75 and nothing
//! run, when `--wait` (alias `--max-wait`) runs out (default 90 s, under the 570 s cap
//! Bash timeout); a foreground wait has no stall window (ADR-0022). `--now`
//! skips the queue up front: the command runs at once, unqueued, journalled
//! `now`. `--detach` queues the same run as a worker (its own process group,
//! SIGHUP ignored) and returns 0 with its log path (t39); the worker ends after
//! 300 s with no admission and no move in the line, or at `--wait` 3600 (f70).
//!
//! The run ends with its parent. It reads its parent's pid at the top of
//! [`slot_command`] and, while it waits and while the command runs, notices
//! the pid changing (a subreaper adopts an orphan under its own pid, so the
//! test is "changed", never "is 1"). A SIGTERM or SIGHUP to the run itself
//! takes the same path. Running, it stops its command (the signal forwarded,
//! or SIGTERM for a lost parent; SIGKILL after 2 s), drops the lease (the
//! journal's `released` row) and exits. Waiting, it leaves the line, journals
//! `orphaned` and runs nothing. The command's own children are not signalled.
//! The watch is off when the run starts with ppid 1 or with SIGHUP ignored:
//! `nohup greengate slot run -- …` keeps its meaning of "outlive the session",
//! and a harness that starts the run with SIGHUP ignored turns the watch off
//! the same way. A parent that dies before the first read goes unnoticed.
//!
//! Exit codes: the command's status; 75 when `--wait` runs out (the last stderr line is then `rerun: <command>`); 74 when
//! the queue fails; 129 when the parent exited while the run waited; 128 plus
//! the signal when the command was stopped, or when the run itself was
//! signalled while it waited.

/// The holder name a `slot run` queues under, as `greengate slots` shows it.
const SLOT_RUN_HOLDER: &str = concat!(crate::bin!(), " slot run");

use crate::names::BIN;
#[cfg(unix)]
use crate::posix_signal::{
    libc_getppid, libc_kill, libc_signal, libc_signal_previous, SIGHUP, SIGINT, SIGTERM, SIG_DFL,
    SIG_ERR, SIG_IGN,
};
// Elsewhere (Windows) there is no parent watch and no signal to catch; the
// numbers still name the exit codes.
#[cfg(not(unix))]
const SIGHUP: i32 = 1;
#[cfg(not(unix))]
const SIGTERM: i32 = 15;
#[cfg(not(unix))]
const SIGINT: i32 = 2;
use std::ffi::OsString;
use std::io::Write;
use std::ops::ControlFlow;
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// The signal that reached this run (SIGTERM or SIGHUP), or 0. A handler only
/// stores it; the wait pause and the poll loop read it.
static STOPPED_BY: AtomicI32 = AtomicI32::new(0);

#[cfg(unix)]
extern "C" fn on_stop_signal(sig: i32) {
    STOPPED_BY.store(sig, Ordering::SeqCst);
}

/// Makes [`Watch::restore_interrupt`] raise SIGINT in this run first.
#[cfg(all(unix, feature = "test-hooks"))]
const SIGINT_AT_ADMISSION_ENV: &str = "GREENGATE_TEST_SIGINT_AT_ADMISSION";

/// How long a stopped command has to exit before it is killed.
const STOP_GRACE: Duration = Duration::from_secs(2);

/// The parent the run watches (`None` when the watch is off). The signals
/// sent to the run itself are in [`STOPPED_BY`], which [`Watch::check`] also
/// reads.
#[derive(Clone, Copy)]
struct Watch {
    parent: Option<i32>,
    /// This run's own SIGINT handler is installed (it was not ignored at the
    /// start): only then does [`Watch::restore_interrupt`] put the default back.
    #[cfg_attr(not(unix), allow(dead_code))]
    caught_interrupt: bool,
}

/// Why the run ends early.
#[derive(Clone, Copy)]
enum Stop {
    ParentGone(i32),
    Signal(i32),
}

impl Stop {
    /// `parent 41 exited` or `got SIGTERM`.
    fn cause(self) -> String {
        match self {
            Stop::ParentGone(pid) => format!("parent {pid} exited"),
            Stop::Signal(sig) => format!("got {}", signal_name(sig)),
        }
    }

    /// The signal sent to the command: the one the run got, else SIGTERM.
    fn forwarded(self) -> i32 {
        match self {
            Stop::ParentGone(_) => SIGTERM,
            Stop::Signal(sig) => sig,
        }
    }

    /// The status of a run that left the line: 129 for a lost parent, 128 +
    /// the signal for one it was sent.
    fn exit_code(self) -> i32 {
        match self {
            Stop::ParentGone(_) => 128 + SIGHUP,
            Stop::Signal(sig) => 128 + sig,
        }
    }
}

fn signal_name(sig: i32) -> String {
    match sig {
        SIGHUP => "SIGHUP".to_string(),
        SIGINT => "SIGINT".to_string(),
        9 => "SIGKILL".to_string(),
        SIGTERM => "SIGTERM".to_string(),
        other => format!("signal {other}"),
    }
}

impl Watch {
    /// Probe SIGHUP, then install the handlers (after the probe, before any
    /// wait). `parent_at_start` was read at the top of [`slot_command`].
    #[cfg(not(unix))]
    fn start(_parent_at_start: i32) -> Watch {
        Watch {
            parent: None,
            caught_interrupt: false,
        }
    }

    #[cfg(unix)]
    fn start(parent_at_start: i32) -> Watch {
        // A signal left from an earlier run in this process is not this one's.
        STOPPED_BY.store(0, Ordering::SeqCst);
        let hangup_ignored = hangup_ignored();
        // SAFETY: the handler only stores into an atomic.
        unsafe {
            libc_signal(SIGTERM, on_stop_signal as *const () as usize);
            if !hangup_ignored {
                libc_signal(SIGHUP, on_stop_signal as *const () as usize);
            }
        }
        // SIGINT ends a wait the same way (130, with the rerun line). A
        // background job of a non-interactive shell has it ignored: that stays.
        let caught_interrupt = !signal_ignored(SIGINT);
        if caught_interrupt {
            // SAFETY: the handler only stores into an atomic.
            unsafe { libc_signal(SIGINT, on_stop_signal as *const () as usize) };
        }
        Watch {
            parent: (parent_at_start != 1 && !hangup_ignored).then_some(parent_at_start),
            caught_interrupt,
        }
    }

    /// The command is admitted: SIGINT goes back to its default, so a terminal
    /// Ctrl-C reaches the command and this run as it did before the wait
    /// caught it.
    #[cfg(unix)]
    fn restore_interrupt(self) {
        // The test seam for a SIGINT at admission: raised here, so it moves
        // with the restore.
        #[cfg(feature = "test-hooks")]
        if self.caught_interrupt && std::env::var_os(SIGINT_AT_ADMISSION_ENV).is_some() {
            // SAFETY: `raise` takes no pointer and is sound under any
            // disposition. `spawn`'s second restore on the queued path is
            // never reached with the seam set: the stop check returns first.
            unsafe { crate::posix_signal::libc_raise(SIGINT) };
        }
        if self.caught_interrupt {
            // SAFETY: restores the default disposition.
            unsafe { libc_signal(SIGINT, SIG_DFL) };
        }
    }

    #[cfg(not(unix))]
    fn restore_interrupt(self) {}

    fn check(self) -> Option<Stop> {
        match STOPPED_BY.load(Ordering::SeqCst) {
            0 => {}
            sig => return Some(Stop::Signal(sig)),
        }
        self.parent
            .filter(|parent| parent_pid() != *parent)
            .map(Stop::ParentGone)
    }
}

/// This process's parent pid; 0 where there is no `getppid` (the watch is off
/// there).
fn parent_pid() -> i32 {
    #[cfg(unix)]
    return libc_getppid();
    #[cfg(not(unix))]
    0
}

/// Whether SIGHUP was ignored when the run started (`nohup`): the disposition
/// is read by setting it to ignore and putting the previous one back, since
/// `posix_signal` avoids `sigaction`'s platform-varying struct. `SIG_ERR`
/// counts as "not ignored".
#[cfg(unix)]
fn hangup_ignored() -> bool {
    signal_ignored(SIGHUP)
}

/// Whether `sig` is ignored right now, read the way [`hangup_ignored`] reads
/// SIGHUP: set to ignore, put the previous disposition back.
#[cfg(unix)]
fn signal_ignored(sig: i32) -> bool {
    // SAFETY: no child or thread exists yet, so a signal lost between the two
    // calls is harmless; the previous handler is put back as it was.
    let previous = unsafe { libc_signal_previous(sig, SIG_IGN) };
    if previous == SIG_ERR {
        return false;
    }
    // SAFETY: restores what the call above returned.
    unsafe { libc_signal(sig, previous) };
    previous == SIG_IGN
}

/// One stderr line, written to `out` with its failure ignored: a run whose
/// parent died often has a stderr nobody reads, and `eprintln!` would panic
/// on EPIPE before the lease drops. A full pipe nobody reads still blocks the
/// write; the stop paths journal (and drop the lease) before they print.
fn say(out: &mut impl Write, line: &str) {
    let _ = writeln!(out, "{line}"); // EPIPE: the reader is gone; nothing can be told
}

/// [`say`] to this process's stderr.
fn say_err(line: &str) {
    say(&mut std::io::stderr().lock(), line);
}

/// The widest wait a foreground `slot run` takes: 570 s plus the 30 s the
/// caller adds is the Bash tool's 600 s kill (ADR-0114 section 1).
pub const MAX_FOREGROUND_WAIT: u64 = 570;

/// `arg` as one shell word on one line: bare when every byte is plain, `$'…'`
/// when it holds a newline or a carriage return (read by bash, zsh and
/// POSIX.1-2024 shells), else in single quotes with `'` written as `'\''`.
/// Bytes, not text, so a name that is not UTF-8 survives.
fn shell_word(arg: &std::ffi::OsStr, out: &mut Vec<u8>) {
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        arg.as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let bytes = arg.to_string_lossy().into_owned().into_bytes();
    let plain = !bytes.is_empty()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"_@%+=:,./-".contains(b));
    if plain {
        out.extend_from_slice(&bytes);
        return;
    }
    if bytes.iter().any(|b| matches!(b, b'\n' | b'\r')) {
        out.extend_from_slice(b"$'");
        for b in bytes {
            match b {
                b'\\' => out.extend_from_slice(b"\\\\"),
                b'\'' => out.extend_from_slice(b"\\'"),
                b'\n' => out.extend_from_slice(b"\\n"),
                b'\r' => out.extend_from_slice(b"\\r"),
                other => out.push(other),
            }
        }
        out.push(b'\'');
        return;
    }
    out.push(b'\'');
    for b in bytes {
        if b == b'\'' {
            out.extend_from_slice(b"'\\''");
        } else {
            out.push(b);
        }
    }
    out.push(b'\'');
}

/// The command that runs this wait again, as a foreground command: `--weight`
/// when not 1, `--wait` when not the default and inside the cap (a detached
/// worker's 3600 s is not), never `--detach`.
fn rerun_command(
    weight: u32,
    max_wait: Duration,
    program: &OsString,
    rest: &[OsString],
) -> Vec<u8> {
    let mut out = format!("{BIN} slot run").into_bytes();
    if weight != 1 {
        out.extend_from_slice(format!(" --weight {weight}").as_bytes());
    }
    let secs = max_wait.as_secs();
    if secs != DEFAULT_MAX_WAIT.as_secs() && secs <= MAX_FOREGROUND_WAIT {
        out.extend_from_slice(format!(" --wait {secs}").as_bytes());
    }
    out.extend_from_slice(b" --");
    for arg in std::iter::once(program).chain(rest) {
        out.push(b' ');
        shell_word(arg, &mut out);
    }
    out
}

/// A wait that ends without the command having run, for `--json` and for the
/// `rerun:` line (ADR-0114 sections 3 and 4).
struct WaitEnd<'a> {
    json: bool,
    /// The whole command, for `target`.
    target: String,
    state: &'static str,
    exit: i32,
    elapsed: Duration,
    cap: Duration,
    polls: u64,
    /// A JSON object text: what the verb read.
    detail: String,
    /// The command to run again; `Some` on 75, 130 and 143.
    rerun: Option<&'a [u8]>,
}

impl WaitEnd<'_> {
    /// The `rerun:` line last on stderr, then the object on stdout.
    fn finish(self) -> i32 {
        use crate::json::escape;
        if self.json {
            let rerun = self
                .rerun
                .map(|r| format!(",\"rerun\":\"{}\"", escape(&String::from_utf8_lossy(r))))
                .unwrap_or_default();
            let _ = writeln!(
                std::io::stdout(),
                "{{\"verb\":\"{BIN} slot run\",\"target\":\"{}\",\"state\":\"{}\",\"exit\":{},\"elapsed_s\":{},\"cap_s\":{},\"polls\":{},\"detail\":{}{rerun}}}",
                escape(&self.target),
                self.state,
                self.exit,
                self.elapsed.as_secs(),
                self.cap.as_secs(),
                self.polls,
                self.detail,
            ); // best-effort: a closed stdout must not panic
        }
        if let Some(rerun) = self.rerun {
            let mut line = b"rerun: ".to_vec();
            line.extend_from_slice(rerun);
            line.push(b'\n');
            let _ = std::io::stderr().lock().write_all(&line); // EPIPE: nobody reads it
        }
        self.exit
    }
}

/// A usage error: its line on stderr, and under `--json` the object too.
fn usage_error(json: bool, message: &str) -> i32 {
    usage_error_hint(json, message, None)
}

/// [`usage_error`] with one indented line of advice after the message.
fn usage_error_hint(json: bool, message: &str, hint: Option<&str>) -> i32 {
    say_err(&format!("{BIN}: {message}"));
    if let Some(hint) = hint {
        say_err(&format!("  {hint}"));
    }
    WaitEnd {
        json,
        target: String::new(),
        state: "error",
        exit: 2,
        elapsed: Duration::ZERO,
        cap: Duration::ZERO,
        polls: 0,
        detail: format!("{{\"message\":\"{}\"}}", crate::json::escape(message)),
        rerun: None,
    }
    .finish()
}

/// A wait stopped by a signal or a lost parent: the exit is 128 plus the
/// signal (129 for a parent that left). SIGINT and SIGTERM stopped the waiting
/// only, so they print the `rerun:` line; SIGHUP and a lost parent do not.
fn stopped_wait(stop: Stop, base: WaitEnd<'_>, rerun: &[u8]) -> i32 {
    stopped_end(stop, base, rerun).finish()
}

/// The ending [`stopped_wait`] prints.
fn stopped_end<'a>(stop: Stop, base: WaitEnd<'a>, rerun: &'a [u8]) -> WaitEnd<'a> {
    let rerun = match stop {
        Stop::Signal(sig) if sig == SIGINT || sig == SIGTERM => Some(rerun),
        Stop::Signal(_) | Stop::ParentGone(_) => None,
    };
    WaitEnd {
        state: "stopped",
        exit: stop.exit_code(),
        detail: format!("{{\"cause\":\"{}\"}}", crate::json::escape(&stop.cause())),
        rerun,
        ..base
    }
}

/// `interval` scaled by +-20 % from the clock's sub-second digits.
fn jittered(interval: Duration) -> Duration {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    // The clock may tick in whole microseconds: mix in the pid so that
    // waiters started together still differ.
    let spread = (nanos / 1000).wrapping_add(std::process::id().wrapping_mul(2_654_435_761)) % 1000;
    interval.mul_f64(0.8 + 0.4 * f64::from(spread) / 1000.0)
}

/// Exit status for "the host stayed busy; nothing ran" (EX_TEMPFAIL).
pub const BUSY_EXIT: i32 = 75;

/// Exit status for "the slot queue failed after it was joined; nothing ran"
/// (EX_IOERR): unlike a busy host, retrying the same command fails the same
/// way.
pub const QUEUE_FAILED_EXIT: i32 = 74;

/// The default `--wait`: under Claude Code's 120 s Bash timeout, so a
/// wrapped command is never killed while it is still queued.
pub const DEFAULT_MAX_WAIT: Duration = Duration::from_secs(90);

/// Set in a detached worker's environment: its log is read later, so it does
/// not advise the reader to detach, and it takes the stall window. It marks
/// the worker alone: [`spawn`] removes it from the command, so a nested
/// `slot run` that queues on its own keeps the foreground rules (f95).
const DETACHED_ENV: &str = "GREENGATE_SLOT_DETACHED";

/// The `--wait` of a detached worker: a safety bound, not the usual end. A
/// worker has no caller at a terminal, so it ends on a stalled line (the
/// crate's 300 s rule) and waits on while the line moves; admitted waits
/// reached 2043 s on 2026-12-17 (host-slot-admission t41, f70).
pub const DETACHED_MAX_WAIT: Duration = Duration::from_secs(3600);

/// The test seam for the stall window, read here at the binary's edge.
const STALL_ENV: &str = greenharness_slots::STALL_ENV;

/// Who is waiting: a run in the caller's foreground, or a detached worker
/// ([`DETACHED_ENV`] set), whose log is read later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caller {
    Foreground,
    DetachedWorker,
}

impl Caller {
    /// This process, from its environment.
    fn here() -> Caller {
        if std::env::var_os(DETACHED_ENV).is_some() {
            Caller::DetachedWorker
        } else {
            Caller::Foreground
        }
    }
}

/// How a `slot run` wait is bounded (ADR-0022, ADR-0028): a foreground run
/// has no stall window and waits to its `--wait`; a detached worker takes the
/// crate's stall rule (`stall` is [`STALL_ENV`]'s value, 300 s when unset)
/// under its ceiling. The warning, for a bad `stall`, is the caller's to print.
fn wait_bounds(
    caller: Caller,
    max_wait: Duration,
    stall: Option<&str>,
) -> (greenharness_slots::WaitBounds, Option<String>) {
    let (window, warning) = match caller {
        Caller::Foreground => (None, None),
        Caller::DetachedWorker => {
            let (window, warning) = greenharness_slots::Stall::window_from(stall);
            (Some(window), warning)
        }
    };
    let bounds = greenharness_slots::WaitBounds {
        window,
        ceiling: max_wait,
    };
    (bounds, warning)
}

/// The detached worker's shell: runs the whole `slot run` (its argv as
/// `"$@"`, never spliced into the script), forwards TERM to it, and writes the
/// exit marker on a line of its own for every end.
#[cfg(unix)]
const DETACH_SCRIPT: &str = r#"printf 'slot run queued, pid %s\n' "$$"
"$@" &
c=$!
trap 'kill -TERM "$c" 2>/dev/null' TERM
wait "$c"; rc=$?
while kill -0 "$c" 2>/dev/null; do wait "$c"; rc=$?; done
printf '\nslot run exited %s\n' "$rc"
exit "$rc""#;

/// `slot run --detach`: start the same run as a worker in its own process
/// group, stdin on /dev/null and stdout and stderr on a log, SIGHUP ignored so
/// its parent watch stays off, and return at once. The log path is the only
/// thing on stdout.
#[cfg(unix)]
fn detach(weight: u32, max_wait: Duration, program: &OsString, rest: &[OsString]) -> i32 {
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::process::CommandExt;
    let dir = greenharness_slots::dir().join("detached");
    let failed = |what: &str, e: &dyn std::fmt::Display| {
        eprintln!("{BIN}: --detach: {what}: {e}");
        QUEUE_FAILED_EXIT
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return failed("cannot create the log directory", &e);
    }
    prune_logs(&dir);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let log = dir.join(format!("{ts}-{}.log", std::process::id()));
    let file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&log)
    {
        Ok(f) => f,
        Err(e) => return failed("cannot create the log", &e),
    };
    let (out, err) = match (file.try_clone(), file.try_clone()) {
        (Ok(o), Ok(e)) => (o, e),
        (Err(e), _) | (_, Err(e)) => return failed("cannot open the log", &e),
    };
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => return failed("cannot find this program", &e),
    };
    // The worker (and its command) inherit the ignore, as under `nohup`: it
    // is what turns the worker's parent watch off.
    // SAFETY: setting a disposition; this process is about to return.
    unsafe { libc_signal(SIGHUP, SIG_IGN) };
    let child = Command::new("sh")
        .arg("-c")
        .arg(DETACH_SCRIPT)
        .arg("sh")
        .arg(exe)
        .args(["slot", "run", "--weight", &weight.to_string()])
        .args(["--wait", &max_wait.as_secs().to_string(), "--"])
        .env(DETACHED_ENV, "1")
        .arg(program)
        .args(rest)
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(err)
        .process_group(0)
        .spawn();
    match child {
        Ok(child) => {
            let _ = writeln!(std::io::stdout(), "{}", log.display()); // best-effort: a closed stdout must not panic after the worker started
            eprintln!(
                "{BIN}: detached, pid {}; follow: tail -f {}",
                child.id(),
                log.display()
            );
            eprintln!(
                "  done when the log ends `slot run exited <code>`; cancel: kill {}",
                child.id()
            );
            0
        }
        Err(e) => failed("cannot start the worker", &e),
    }
}

#[cfg(not(unix))]
fn detach(_: u32, _: Duration, _: &OsString, _: &[OsString]) -> i32 {
    eprintln!("{BIN}: --detach is for Unix hosts");
    2
}

/// Remove detached logs untouched for a week; every failure is ignored.
#[cfg(unix)]
fn prune_logs(dir: &std::path::Path) {
    let week = Duration::from_secs(7 * 24 * 3600);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > week);
        if old && entry.path().extension().is_some_and(|e| e == "log") {
            let _ = std::fs::remove_file(entry.path()); // best-effort: a stale log is pruned next time
        }
    }
}

/// `amont slot <args>`.
pub fn slot_command(args: &[OsString]) -> i32 {
    // Before any other work: the baseline the parent watch compares against.
    let parent_at_start = parent_pid();
    let (own, cmd) = split_at_dashes(args);
    match own.first().and_then(|a| a.to_str()) {
        Some("run") => run(&own[1..], cmd, parent_at_start),
        Some("promote") => promote(&own[1..], cmd),
        _ => {
            eprintln!(
                "{BIN}: usage: {BIN} slot run [--weight N] [--wait S | --now | --detach]\n         [--json] -- <command…>"
            );
            eprintln!("       {BIN} slot promote <id> --reason <text> [--to N]");
            2
        }
    }
}

/// `slot promote <id> --reason <text> [--to N]` (host-slot-admission t06;
/// ADR-0022): move one of this session's waiting jobs ahead. Every message
/// goes to stderr; the exit status carries the result: 0 moved, 1 refused or
/// slots off, 2 usage, 74 an I/O failure, 75 the admission lock stayed held
/// (nothing moved).
fn promote(own: &[OsString], operands: &[OsString]) -> i32 {
    let (id, reason, to) = match parse_promote(own, operands) {
        Ok(parsed) => parsed,
        Err(why) => {
            eprintln!("{BIN}: slot promote: {why}");
            eprintln!("  usage: {BIN} slot promote <id> --reason <text> [--to N]");
            return 2;
        }
    };
    let settings = crate::config::Settings::default();
    let (sizing, _) = crate::host_slots::sizing_and_machine(&settings);
    if sizing.is_none() || !greenharness_slots::SUPPORTED {
        eprintln!("{BIN}: host slots are off here, so no job waits to be moved");
        return 1;
    }
    // Read here, at the binary's edge: `Promote` takes the session as an
    // argument, so the promote functions read no environment. `session_id()`
    // reads the session variables; the switch is resolved just below.
    let session = greenharness_slots::session_id();
    let request = greenharness_slots::Promote {
        id: &id,
        session: &session,
        reason: &reason,
        to,
        tool: BIN,
    };
    let dir = greenharness_slots::dir();
    let answer = match crate::host_slots::promote_switch(&settings) {
        Some(by) => greenharness_slots::promote_off(&dir, &request, by),
        None => greenharness_slots::promote_in_waiting(&dir, &request, || {
            eprintln!("{BIN}: waiting for the admission lock…");
        }),
    };
    let (lines, code) = promote_report(answer, &id, to);
    for line in lines {
        eprintln!("{line}");
    }
    code
}

/// What `slot promote` says and exits with for one answer: the stderr lines
/// and the status (0 moved, 1 refused, 74 an I/O failure, 75 the lock stayed
/// held). Pure, so every branch is tested.
fn promote_report(
    answer: greenharness_slots::PromoteAnswer,
    id: &str,
    to: usize,
) -> (Vec<String>, i32) {
    match answer {
        Ok(Ok(moved)) => {
            let jobs = if moved.passed == 1 { "job" } else { "jobs" };
            (
                vec![format!(
                    "moved {} from {} to {}, past {} {jobs}; {} of {} moves left in 24 h",
                    moved.id,
                    moved.from,
                    moved.to,
                    moved.passed,
                    moved.budget.saturating_sub(moved.used),
                    moved.budget
                )],
                0,
            )
        }
        Ok(Err(refused)) => {
            let mut lines = vec![format!(
                "{BIN}: slot promote refused ({}): {}",
                refused.limit(),
                refused.describe()
            )];
            lines.extend(
                refusal_hints(&refused, id)
                    .into_iter()
                    .map(|h| format!("  {h}")),
            );
            (lines, 1)
        }
        Err(greenharness_slots::PromoteError::LockBusy { waited }) => {
            let to_flag = if to > 0 {
                format!(" --to {to}")
            } else {
                String::new()
            };
            (
                vec![
                    format!(
                        "{BIN}: slot promote: the admission lock stayed held for {}s; nothing moved",
                        waited.as_secs()
                    ),
                    format!("  retry: {BIN} slot promote {id}{to_flag} --reason <text>"),
                ],
                BUSY_EXIT,
            )
        }
        Err(error) => (
            vec![format!("{BIN}: slot promote: {}", error.one_line())],
            QUEUE_FAILED_EXIT,
        ),
    }
}

/// What to do next after a refusal, beside its one line.
fn refusal_hints(refused: &greenharness_slots::Refused, id: &str) -> Vec<String> {
    use greenharness_slots::host::OffBy;
    use greenharness_slots::Refused;
    match refused {
        Refused::NoSession => vec![format!(
            "the session comes from {}",
            match greenharness_slots::SESSION_ENVS {
                [first @ .., last] => format!("{} or {last}", first.join(", ")),
            }
        )],
        Refused::NoReason => vec![format!("{BIN} slot promote {id} --reason <text>")],
        Refused::NotQueued { .. } | Refused::Ambiguous { .. } => {
            vec![format!("see: {BIN} slots")]
        }
        Refused::AgeFloor {
            furthest: Some(n), ..
        } => vec![format!(
            "try: {BIN} slot promote {id} --to {n} --reason <text>"
        )],
        Refused::NoRoom { to, .. } => vec![
            format!("see: {BIN} slots"),
            format!(
                "try: {BIN} slot promote {id} --to {} --reason <text>",
                to + 1
            ),
        ],
        // The way back on is in docs/host-slots.md, not here: the switch is
        // a rollback set on a measurement.
        Refused::Off { by } => vec![
            match by {
                OffBy::Env => format!(
                    "set by: {}=0 in the environment",
                    greenharness_slots::host::PROMOTE_ENV
                ),
                OffBy::System => format!(
                    "set by: git config --system {} 0",
                    greenharness_slots::host::PROMOTE_KEY
                ),
                OffBy::Global => format!(
                    "set by: git config --global {} 0",
                    greenharness_slots::host::PROMOTE_KEY
                ),
            },
            format!("the job keeps its place; see: {BIN} slots"),
        ],
        _ => Vec::new(),
    }
}

/// `<id> --reason <text> [--to N]`: flags as `--flag value` or
/// `--flag=value`, in any order; `operands` are the words after `--`, taken
/// as the job's id only (a flag there is not a flag).
fn parse_promote(
    own: &[OsString],
    operands: &[OsString],
) -> Result<(String, String, usize), String> {
    let mut id = None;
    let mut reason = None;
    let mut to = 0;
    let mut words = own.iter();
    while let Some(word) = words.next() {
        let word = word.to_str().ok_or("an argument is not valid UTF-8")?;
        let (name, inline) = match word.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v.to_string())),
            _ => (word, None),
        };
        // The list first: an arm below is unreachable until its flag is on
        // `PROMOTE_VALUED`, which the dispatcher's allowlist reads too.
        if name.starts_with('-') && !PROMOTE_VALUED.contains(&name) {
            return Err(format!("unknown argument {name:?}"));
        }
        let mut value = |flag: &str| -> Result<String, String> {
            match inline.clone() {
                Some(v) => Ok(v),
                None => words
                    .next()
                    .and_then(|v| v.to_str())
                    .map(str::to_string)
                    .ok_or(format!("{flag} needs a value")),
            }
        };
        match name {
            "--reason" => reason = Some(value("--reason")?),
            "--to" => {
                to = value("--to")?
                    .parse()
                    .map_err(|_| "--to is a whole number from 0".to_string())?
            }
            flag if flag.starts_with('-') => return Err(format!("unknown argument {flag:?}")),
            job if id.is_none() => id = Some(job.to_string()),
            extra => return Err(format!("one job at a time, not also {extra:?}")),
        }
    }
    for word in operands {
        let job = word.to_str().ok_or("an argument is not valid UTF-8")?;
        if id.is_some() {
            return Err(format!("one job at a time, not also {job:?}"));
        }
        id = Some(job.to_string());
    }
    let id = id.ok_or("name the job to move: its id from `slots`")?;
    let reason = reason
        .filter(|r| !r.trim().is_empty())
        .ok_or("--reason <text> is required: it is journalled with the move")?;
    Ok((id, reason, to))
}

/// The arguments before `--`, and the command after it.
pub fn split_at_dashes(args: &[OsString]) -> (&[OsString], &[OsString]) {
    match args.iter().position(|a| a == "--") {
        Some(i) => (&args[..i], &args[i + 1..]),
        None => (args, &[]),
    }
}

/// The flags `slot run` takes with a value. `--on-timeout` is read only to
/// refuse `run` and warn on `exit` (ADR-0022).
const RUN_VALUED: &[&str] = &["--weight", "--wait", "--max-wait", "--on-timeout"];

/// The flags `slot run` takes alone; given, their value is `"true"`.
const RUN_SWITCHES: &[&str] = &["--now", "--detach", "--json"];

/// The flags `slot promote` takes, each with a value.
const PROMOTE_VALUED: &[&str] = &["--reason", "--to"];

/// Every switch of a `slot` verb: greengate's dispatcher allowlist reads
/// this, so a flag a verb's parser accepts is never refused before it.
pub const SLOT_SWITCHES: &[&str] = RUN_SWITCHES;

/// Every valued flag of a `slot` verb, for the dispatcher allowlist.
pub const SLOT_VALUED: &[&str] = &VALUED_ALL;
const VALUED_ALL: [&str; RUN_VALUED.len() + PROMOTE_VALUED.len()] =
    concat(RUN_VALUED, PROMOTE_VALUED);

/// The flags `slots` takes, for the dispatcher allowlist and its own check.
pub const SLOTS_SWITCHES: &[&str] = &["--json"];

/// `a` then `b`, at compile time; `N` must be their total length.
const fn concat<const N: usize>(a: &[&'static str], b: &[&'static str]) -> [&'static str; N] {
    assert!(a.len() + b.len() == N);
    let mut out = [""; N];
    let mut i = 0;
    while i < a.len() {
        out[i] = a[i];
        i += 1;
    }
    let mut j = 0;
    while j < b.len() {
        out[i + j] = b[j];
        j += 1;
    }
    out
}

/// Read `own` (the words before `--`) into flag values, as `--flag value`
/// or `--flag=value`, and switches alone. Anything else is a usage error.
fn parse(own: &[OsString]) -> Result<Vec<(&'static str, String)>, String> {
    let mut out = Vec::new();
    let mut words = own.iter();
    while let Some(word) = words.next() {
        let word = word.to_str().ok_or("an argument is not valid UTF-8")?;
        let (name, inline) = match word.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (word, None),
        };
        if let Some(switch) = RUN_SWITCHES.iter().find(|f| **f == name) {
            if inline.is_some() {
                return Err(format!("{switch} takes no value"));
            }
            out.push((*switch, "true".to_string()));
            continue;
        }
        let Some(flag) = RUN_VALUED.iter().find(|f| **f == name) else {
            return Err(format!("unknown argument {word:?}"));
        };
        let value = match inline {
            Some(v) => v,
            None => words
                .next()
                .and_then(|v| v.to_str())
                .ok_or(format!("{flag} needs a value"))?
                .to_string(),
        };
        out.push((*flag, value));
    }
    Ok(out)
}

fn value<'a>(flags: &'a [(&'static str, String)], flag: &str) -> Option<&'a str> {
    flags
        .iter()
        .find(|(f, _)| *f == flag)
        .map(|(_, v)| v.as_str())
}

/// How the command runs: inside a held slot, or with none.
enum Launch {
    /// This run holds a slot for it: `GREENHARNESS_HOST_SLOT` is the lease's
    /// marker, `held:<lease>` (t15 phase 2).
    Held(String),
    /// An ancestor holds the slot and its marker was accepted: the inherited
    /// value passes through untouched.
    Inherit,
    /// No slot: off, unsupported, unavailable, or `--now`.
    Unqueued,
}

fn run(own: &[OsString], cmd: &[OsString], parent_at_start: i32) -> i32 {
    // Read before the flags are parsed, so a usage error can carry the object.
    let json = own.iter().any(|a| a == "--json");
    let own = match parse(own) {
        Ok(flags) => flags,
        Err(why) => return usage_error(json, &format!("slot run: {why}")),
    };
    let own = own.as_slice();
    let Some((program, rest)) = cmd.split_first() else {
        return usage_error(
            json,
            &format!("`{BIN} slot run` needs a command after `--`"),
        );
    };
    let weight = match value(own, "--weight").map(str::parse::<u32>) {
        None => 1,
        Some(Ok(n)) if n >= 1 => n,
        Some(_) => return usage_error(json, "--weight is a whole number from 1"),
    };
    if value(own, "--wait").is_some() && value(own, "--max-wait").is_some() {
        return usage_error(
            json,
            "--wait and --max-wait are the same flag: pass one of them",
        );
    }
    let wait_flag = if value(own, "--wait").is_some() {
        "--wait"
    } else {
        "--max-wait"
    };
    let max_wait = match value(own, wait_flag).map(str::parse::<u64>) {
        None => None,
        Some(Ok(s)) => Some(Duration::from_secs(s)),
        Some(Err(_)) => {
            return usage_error(json, &format!("{wait_flag} is a whole number of seconds"))
        }
    };
    match value(own, "--on-timeout") {
        None => {}
        Some("exit") => {
            eprintln!("{BIN}: --on-timeout exit is deprecated and will be removed; drop it")
        }
        Some("run") => {
            return usage_error_hint(
                json,
                "--on-timeout was removed (ADR-0022): a wait that ends runs nothing",
                Some(&format!(
                    "skip the queue up front: {BIN} slot run --now -- <cmd>"
                )),
            );
        }
        Some(other) => {
            return usage_error(
                json,
                &format!("--on-timeout was removed (ADR-0022), and {other:?} was never a value"),
            );
        }
    }
    let now = value(own, "--now").is_some();
    if now && value(own, "--detach").is_some() {
        return usage_error_hint(
            json,
            "--detach cannot be used with --now",
            Some("--now never queues: drop --detach, or drop --now to keep your place"),
        );
    }
    if value(own, "--detach").is_some() {
        return detach(weight, max_wait.unwrap_or(DETACHED_MAX_WAIT), program, rest);
    }
    if now && max_wait.is_some() {
        return usage_error(
            json,
            &format!("--now skips the queue, so {wait_flag} has nothing to bound"),
        );
    }
    // A detached worker is not under the Bash tool's kill: its wait keeps the
    // ceiling it was started with, 3600 s by default (ADR-0028).
    let caller = Caller::here();
    let foreground = caller == Caller::Foreground;
    if let Some(wait) = max_wait.filter(|w| foreground && w.as_secs() > MAX_FOREGROUND_WAIT) {
        return usage_error_hint(
            json,
            &format!(
                "{wait_flag} {} exceeds {MAX_FOREGROUND_WAIT} (the Bash tool's kill is 600 s)",
                wait.as_secs()
            ),
            Some(&format!(
                "use {wait_flag} {MAX_FOREGROUND_WAIT} or --detach"
            )),
        );
    }
    let max_wait = max_wait.unwrap_or(DEFAULT_MAX_WAIT);
    let label: String = std::iter::once(program)
        .chain(rest.iter().take(2))
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
        // One line in every message that names it.
        .replace('\n', "\\n")
        .replace('\r', "\\r");

    let watch = Watch::start(parent_at_start);

    // Already inside a slot (a wrapped command running this one): no second
    // queue for the slot the parent holds, once its marker names a live lease.
    let settings = crate::config::Settings::default();
    let nested = crate::host_slots::nested(&settings);
    let (sizing, machine) = crate::host_slots::sizing_and_machine(&settings);
    let (Some(sizing), false, true) = (sizing, nested, greenharness_slots::SUPPORTED) else {
        let launch = if nested {
            Launch::Inherit
        } else {
            Launch::Unqueued
        };
        return spawn_and_say(program, rest, launch, None, &label, watch);
    };
    // The width this command may run at, held or not: a `--now` run happens
    // when the host is busy, so it is bounded too.
    let slot_cap = sizing.cap_for(machine.cores);
    let jobs = greenharness_slots::parallelism(weight, machine.cores, slot_cap);

    let dir = greenharness_slots::dir();
    // Every line of this run names the cap and cores it was sized for.
    let record = |waited: u128,
                  outcome: &str,
                  end: Option<greenharness_slots::WaitEnd>,
                  waited_by: Option<greenharness_slots::WaitedBy>,
                  why: Option<&str>| {
        greenharness_slots::record_wait_named(
            &dir,
            SLOT_RUN_HOLDER,
            greenharness_slots::WaitContext {
                cap: Some(slot_cap),
                cores: Some(machine.cores),
                end,
                waited_by,
                why,
                ..greenharness_slots::WaitContext::default()
            },
            weight,
            Some(jobs),
            waited,
            outcome,
        );
    };
    if now {
        record(0, "now", None, None, None);
        return spawn_and_say(program, rest, Launch::Unqueued, Some(jobs), &label, watch);
    }
    // A marker that names no live lease queues like none, said once.
    if let Some(line) = crate::host_slots::marker_refused_note(&settings) {
        say_err(&line);
    }
    let started = Instant::now();
    let waiter = match greenharness_slots::Waiter::new_in_on(
        &dir,
        sizing,
        weight,
        greenharness_slots::Holder::here(SLOT_RUN_HOLDER, &label),
        machine,
    ) {
        Ok(w) => w,
        Err(e) => {
            say_err(&format!(
                "{BIN}: host slots unavailable ({e}); running unqueued"
            ));
            return spawn_and_say(program, rest, Launch::Unqueued, Some(jobs), &label, watch);
        }
    };
    // A foreground wait's only bound is `--wait` (ADR-0022, amended
    // 2026-11-28); a detached worker also ends on a stalled line (f70).
    // Read lossily: a value that is not UTF-8 warns like any bad value.
    let stall_setting = std::env::var_os(STALL_ENV).map(|v| v.to_string_lossy().into_owned());
    let (bounds, stall_warning) = wait_bounds(caller, max_wait, stall_setting.as_deref());
    if let Some(warning) = stall_warning {
        say_err(&format!("{BIN}: {warning}"));
    }
    let mut last_said: Option<Instant> = None;
    let mut polls: u64 = 0;
    // What the last poll said held this wait, for the row of a wait that ends.
    let mut last_why: Option<String> = None;
    let id = waiter.id().to_string();
    let ended = greenharness_slots::wait_in_line_paced(
        waiter,
        bounds,
        |queue| {
            polls += 1;
            last_why = queue.reason.map(|r| r.describe());
            let due = last_said.map_or(true, |t| t.elapsed() >= Duration::from_secs(30));
            if due && (!queue.holders.is_empty() || queue.unknown > 0) {
                say_err(&format!("{BIN}: {}", crate::host_slots::behind(queue)));
                // The pointers once, not on every 30 s repeat.
                if last_said.is_none() {
                    say_err(&format!("  see: {BIN} slots"));
                    say_err(&format!(
                        "  id {id}; move ahead: {BIN} slot promote {id} --reason <text>"
                    ));
                }
                last_said = Some(Instant::now());
            }
        },
        |_| {
            // The queue is a local directory: 200 ms, jittered (ADR-0028).
            if !max_wait.is_zero() {
                std::thread::sleep(jittered(Duration::from_millis(200)));
            }
            match watch.check() {
                Some(stop) => ControlFlow::Break(stop),
                None => ControlFlow::Continue(()),
            }
        },
    );
    let waited = started.elapsed().as_millis();
    let rerun = rerun_command(weight, max_wait, program, rest);
    let target = std::iter::once(program)
        .chain(rest)
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ");
    // The end of a wait with nothing run: the fields every ending shares.
    let ended_with = |polls: u64| WaitEnd {
        json,
        target: target.clone(),
        state: "error",
        exit: 0,
        elapsed: started.elapsed(),
        cap: max_wait,
        polls,
        detail: "{}".to_string(),
        rerun: None,
    };
    let lease = match ended {
        Ok(lease) => {
            if let Some(error) = lease.record_error() {
                say_err(&format!("{BIN}: {}", crate::host_slots::record_lost(error)));
            }
            lease
        }
        Err(greenharness_slots::Ended::Caller(stop)) => {
            record(waited, "orphaned", None, None, None);
            say_err(&format!(
                "{BIN}: {}; left the line for '{label}', nothing ran",
                stop.cause()
            ));
            return stopped_wait(stop, ended_with(polls), &rerun);
        }
        Err(greenharness_slots::Ended::Line(end)) => {
            record(
                waited,
                "timeout",
                Some(end.end()),
                None,
                last_why.as_deref(),
            );
            let message = end_message(&end, max_wait, caller);
            say_err(&format!("{BIN}: {message}"));
            let detail = format!("{{\"message\":\"{}\"}}", crate::json::escape(&message));
            return match end {
                // A broken queue is not a busy host: retrying the same
                // command would fail the same way.
                greenharness_slots::LineEnd::PollFailed { .. } => {
                    say_err(&format!(
                        "  `{label}` did not run (exit {QUEUE_FAILED_EXIT})"
                    ));
                    WaitEnd {
                        state: "error",
                        exit: QUEUE_FAILED_EXIT,
                        detail,
                        ..ended_with(polls)
                    }
                    .finish()
                }
                // A detached worker's stalled line, or the ceiling: the host
                // is busy, so both exit 75 and print the foreground rerun.
                greenharness_slots::LineEnd::Stalled { .. }
                | greenharness_slots::LineEnd::Ceiling { .. } => {
                    say_err(&format!(
                        "  `{label}` did not run (exit {BUSY_EXIT}); retry later, or pass --now to skip the queue"
                    ));
                    if foreground {
                        say_err(&format!("  or detached: {BIN} slot run --detach -- <cmd>"));
                    }
                    WaitEnd {
                        state: "pending",
                        exit: BUSY_EXIT,
                        detail,
                        rerun: Some(&rerun),
                        ..ended_with(polls)
                    }
                    .finish()
                }
            };
        }
    };
    record(waited, "admitted", None, Some(lease.waited_by()), None);
    // Before the last stop check: a SIGINT from here on ends the run by the
    // default action, one from before is seen below and nothing is spawned.
    watch.restore_interrupt();
    if let Some(stop) = watch.check() {
        drop(lease);
        say_err(&format!(
            "{BIN}: {}; dropped the slot for '{label}', nothing ran",
            stop.cause()
        ));
        return stopped_wait(stop, ended_with(polls), &rerun);
    }
    let (code, note) = spawn(
        program,
        rest,
        Launch::Held(lease.marker()),
        Some(jobs),
        &label,
        watch,
    );
    drop(lease);
    if let Some(note) = note {
        say_err(&note);
    }
    code
}

/// [`spawn`] with no lease to drop first: the note goes out at once.
fn spawn_and_say(
    program: &OsString,
    rest: &[OsString],
    launch: Launch,
    jobs: Option<u32>,
    label: &str,
    watch: Watch,
) -> i32 {
    let (code, note) = spawn(program, rest, launch, jobs, label, watch);
    if let Some(note) = note {
        say_err(&note);
    }
    code
}

/// Why a `slot run` wait ended, in one line under 80 columns. A worker's
/// ceiling at [`DETACHED_MAX_WAIT`] says it was the default.
fn end_message(end: &greenharness_slots::LineEnd, max_wait: Duration, caller: Caller) -> String {
    match end {
        // Only a detached worker has a window (f70).
        greenharness_slots::LineEnd::Stalled { window, .. } => {
            format!(
                "no progress in the host slot line for {}s",
                window.as_secs()
            )
        }
        greenharness_slots::LineEnd::Ceiling { .. } => {
            let default = if caller == Caller::DetachedWorker && max_wait == DETACHED_MAX_WAIT {
                " (detached default)"
            } else {
                ""
            };
            format!(
                "no host slot within --wait {}s{default}",
                max_wait.as_secs()
            )
        }
        greenharness_slots::LineEnd::PollFailed { error } => {
            format!("the host slot queue failed while queued: {error}")
        }
    }
}

/// Run the command, inheriting stdio, and pass its exit status through: the
/// code, or 128 + the signal that ended it. `jobs` bounds its width
/// (`greenharness_slots::bound_width`); `None` (slots off, unsupported, or nested
/// under a holder whose own bounds it inherits) sets nothing. The command is
/// stopped when `watch` says the run must end; the second value is the line
/// to print about it, once the caller has dropped its lease.
fn spawn(
    program: &OsString,
    rest: &[OsString],
    launch: Launch,
    jobs: Option<u32>,
    label: &str,
    watch: Watch,
) -> (i32, Option<String>) {
    // Every path that runs the command comes through here, queued or not.
    watch.restore_interrupt();
    let mut cmd = Command::new(program);
    // The detached marker is the worker's, never its command's (f95).
    cmd.args(rest).env_remove(DETACHED_ENV);
    if let Some(jobs) = jobs {
        greenharness_slots::bound_width(&mut cmd, jobs);
    }
    match launch {
        Launch::Held(marker) => {
            cmd.env(greenharness_slots::HELD_ENV, marker);
        }
        Launch::Inherit | Launch::Unqueued => {}
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            say_err(&format!(
                "{BIN}: cannot run {}: {e}",
                program.to_string_lossy()
            ));
            return (127, None);
        }
    };
    match wait_watching(&mut child, watch) {
        Ok((status, None)) => (exit_code(status), None),
        Ok((status, Some(stop))) => {
            let how = match signal_of(status) {
                Some(sig) => format!("killed by {}, exit {}", signal_name(sig), 128 + sig),
                None => format!("exit {}", exit_code(status)),
            };
            let note = format!("{BIN}: {}; stopped '{label}' ({how})", stop.cause());
            (exit_code(status), Some(note))
        }
        Err(e) => {
            // The lease drops after this: the command must not outlive it.
            let _ = child.kill(); // InvalidInput only when it exited; `wait` reaps either way
            let _ = child.wait(); // the wait already failed once; the kill is what counts
            say_err(&format!(
                "{BIN}: cannot wait for {}: {e}; stopped it",
                program.to_string_lossy()
            ));
            (1, None)
        }
    }
}

/// Wait for `child`, polling `try_wait` (1 ms, doubled up to 50 ms) and the
/// watch. On a stop the command gets its signal, then [`STOP_GRACE`], then
/// SIGKILL; the status is the child's, reaped here, so no signal is sent to a
/// reused pid.
fn wait_watching(child: &mut Child, watch: Watch) -> std::io::Result<(ExitStatus, Option<Stop>)> {
    let mut pause = Duration::from_millis(1);
    loop {
        // A stop signal that lands after the command exited is moot: the
        // command's own status wins.
        if let Some(status) = child.try_wait()? {
            return Ok((status, None));
        }
        if let Some(stop) = watch.check() {
            return stop_child(child, stop).map(|status| (status, Some(stop)));
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
    }
}

fn stop_child(child: &mut Child, stop: Stop) -> std::io::Result<ExitStatus> {
    #[cfg(unix)]
    {
        // A pid past i32 cannot be signalled by number: the grace runs out and
        // `Child::kill` follows.
        if let Ok(pid) = i32::try_from(child.id()) {
            // SAFETY: the child is not reaped yet, so the pid is still ours.
            // -1: the child exited meanwhile; `try_wait` below reaps it.
            let _ = unsafe { libc_kill(pid, stop.forwarded()) };
        }
    }
    #[cfg(not(unix))]
    let _ = stop.forwarded();
    let deadline = Instant::now() + STOP_GRACE;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill(); // InvalidInput only when it exited meanwhile; `wait` has its status
    child.wait()
}

fn signal_of(status: ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal()
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

fn exit_code(status: std::process::ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return 128 + sig;
        }
    }
    1
}

/// `amont slots [--json]`.
/// `6 cores, 12 threads`: the threads only where they differ from the cores
/// (SMT), and a short tag when the count did not come from plain detection,
/// so the `slots` header stays inside 80 columns. `doctor` names the key.
pub fn cores_phrase(cores: u32, threads: u32, source: greenharness_slots::host::Source) -> String {
    use greenharness_slots::host::Source;
    let mut phrase = format!("{cores} cores");
    if threads != cores {
        phrase.push_str(&format!(", {threads} threads"));
    }
    let tag = match source {
        Source::Env => Some("env"),
        Source::Global | Source::System => Some("git"),
        Source::LogicalFallback => Some("logical"),
        Source::LimitedByAffinity => Some("affinity"),
        Source::Detected => None,
        // `Source` is non_exhaustive: a new variant needs a tag here.
        _ => None,
    };
    if let Some(tag) = tag {
        phrase.push_str(&format!(" ({tag})"));
    }
    phrase
}

/// Where a host key's value came from, in words a person can act on: the
/// variable or the `git config` scope and key, else the detection outcome.
fn source_label(source: greenharness_slots::host::Source, key: &str, env: &str) -> String {
    use greenharness_slots::host::Source;
    match source {
        Source::Env => env.to_string(),
        Source::Global => format!("git config --global {key}"),
        Source::System => format!("git config --system {key}"),
        other => other.name().to_string(),
    }
}

/// `host second slot: off (<source>)`: the switch with its own source, said
/// only when it changed the sizing.
fn second_slot_off_line(
    sizing: Option<greenharness_slots::Sizing>,
    off: Option<greenharness_slots::host::OffBy>,
) -> Option<String> {
    use greenharness_slots::host::{OffBy, Source, SECOND_SLOT_ENV, SECOND_SLOT_KEY};
    if sizing != Some(greenharness_slots::Sizing::AutoLoad) {
        return None;
    }
    let source = match off? {
        OffBy::Env => Source::Env,
        OffBy::Global => Source::Global,
        OffBy::System => Source::System,
    };
    Some(format!(
        "host second slot: off ({})",
        source_label(source, SECOND_SLOT_KEY, SECOND_SLOT_ENV)
    ))
}

/// The line `slots` puts under its header about the floor of 2: that it is
/// off, or, while it is on, a memory pressure that shuts it.
fn second_slot_line(
    sizing: greenharness_slots::Sizing,
    off: Option<greenharness_slots::host::OffBy>,
    memory: Option<greenharness_slots::MemoryPressure>,
) -> Option<String> {
    use greenharness_slots::{MemoryPressure, Sizing};
    match sizing {
        Sizing::Auto => match memory {
            Some(MemoryPressure::Normal) => None,
            Some(level @ (MemoryPressure::Warning | MemoryPressure::Critical)) => {
                Some(format!("memory pressure: {}", level.name()))
            }
            None => Some("memory pressure: unreadable".to_string()),
        },
        Sizing::AutoLoad => second_slot_off_line(Some(sizing), off),
        Sizing::Fixed(_) => None,
    }
}

/// The host sizing lines `doctor` prints, one per key so each fits in 80
/// columns: the core count and the slot count, each with the source that set
/// it, then the second-slot switch when it is off. Any warning about a key is
/// printed separately, once, by `host_slots::host_sizing`.
pub fn doctor_line() -> String {
    use greenharness_slots::host::{CORES_ENV, CORES_KEY, SLOTS_ENV, SLOTS_KEY};
    let settings = crate::config::Settings::default();
    let host = crate::host_slots::host_sizing(&settings);
    let slots = match host.slots.value {
        None => "off".to_string(),
        Some(greenharness_slots::Sizing::Auto | greenharness_slots::Sizing::AutoLoad) => {
            "auto".to_string()
        }
        Some(greenharness_slots::Sizing::Fixed(n)) => n.to_string(),
    };
    let mut lines = format!(
        "host cores: {}, {} threads ({})\nhost slots: {slots} ({})",
        host.cores.value,
        greenharness_slots::logical_cores(),
        source_label(host.cores.source, CORES_KEY, CORES_ENV),
        source_label(host.slots.source, SLOTS_KEY, SLOTS_ENV),
    );
    if let Some(line) = second_slot_off_line(host.slots.value, host.second_slot_off) {
        lines.push('\n');
        lines.push_str(&line);
    }
    lines
}

pub fn slots_command(args: &[OsString]) -> i32 {
    if let Some(bad) = args
        .iter()
        .find(|a| !SLOTS_SWITCHES.iter().any(|s| *a == *s))
    {
        eprintln!("{BIN}: slots: unknown argument {:?}", bad.to_string_lossy());
        return 2;
    }
    let json = !args.is_empty();
    let settings = crate::config::Settings::default();
    let host = crate::host_slots::host_sizing(&settings);
    let machine = greenharness_slots::Machine {
        cores: host.cores.value.max(1),
    };
    // Additive fields: the core count the slots are sized from, and its source.
    let cores_json = format!(
        "\"cores\":{},\"cores_source\":\"{}\"",
        machine.cores,
        host.cores.source.token()
    );
    let Some(sizing) = host.slots.value else {
        if json {
            println!(
                "{{\"cap\":0,{cores_json},\"held\":0,\"holders\":[],\"unknown\":0,\"waiting\":0,\"queue\":[],\"unrecorded\":[],\"complete\":true}}"
            );
        } else {
            let by = match host.slots.source {
                greenharness_slots::host::Source::Env => {
                    format!("{}=0", greenharness_slots::host::SLOTS_ENV)
                }
                _ => format!("{} 0", greenharness_slots::host::SLOTS_KEY),
            };
            println!("host slots are off ({by})");
        }
        return 0;
    };
    let status = match greenharness_slots::status_in_on(&greenharness_slots::dir(), sizing, machine)
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{BIN}: cannot read the host slots: {e}");
            return 1;
        }
    };
    let held = status.holders.len() + status.unknown;
    // The queue is an observation beside the count: a listing that cannot be
    // read shows no lines rather than failing the command.
    let queue = match greenharness_slots::queue_in(&greenharness_slots::dir()) {
        Ok(queue) => queue,
        Err(e) => {
            eprintln!("{BIN}: slots: cannot list the queue: {e}");
            Vec::new()
        }
    };
    let now = greenharness_slots::now_ms();
    // Who has the slot files of the held slots with no live record open:
    // one `lsof` and one `ps`, under one budget, only when there are any.
    let openers = if status.unrecorded.is_empty() {
        Openers::Found(Vec::new())
    } else {
        let files: Vec<std::path::PathBuf> =
            status.unrecorded.iter().map(|u| u.file.clone()).collect();
        openers_of(&files, std::process::id(), OPENERS_BUDGET, &mut run_capped)
    };
    let mode = match sizing {
        greenharness_slots::Sizing::Auto | greenharness_slots::Sizing::AutoLoad => format!(
            "auto: load {}, {}",
            greenharness_slots::load1().map_or("?".to_string(), |l| format!("{l:.1}")),
            cores_phrase(
                machine.cores,
                greenharness_slots::logical_cores(),
                host.cores.source
            )
        ),
        greenharness_slots::Sizing::Fixed(n) => format!("greengate.hostSlots {n}"),
    };
    if json {
        let holders: Vec<String> = status
            .holders
            .iter()
            .map(greenharness_slots::Holder::to_json)
            .collect();
        let queue: Vec<String> = queue.iter().map(|job| queue_json(job, now)).collect();
        let unrecorded = unrecorded_json(&status.unrecorded, &openers);
        println!(
            "{{\"cap\":{},{cores_json},\"held\":{held},\"holders\":[{}],\"unknown\":{},\"waiting\":{},\"queue\":[{}],\"unrecorded\":[{unrecorded}],\"complete\":{}}}",
            status.cap,
            holders.join(","),
            status.unknown,
            status.waiting,
            queue.join(","),
            status.complete
        );
        return 0;
    }
    println!("host slots: {held} of {} held ({mode})", status.cap);
    if let Some(line) = second_slot_line(
        sizing,
        host.second_slot_off,
        greenharness_slots::memory_pressure(),
    ) {
        println!("{line}");
    }
    if !status.complete {
        println!("incomplete: admission lock busy; unrecorded holds not counted; retry shortly");
    }
    for h in &status.holders {
        let jobs = h.jobs.map_or("-".to_string(), |j| j.to_string());
        println!(
            "  {}  pid {}  jobs {jobs}  session {}",
            h.describe(now),
            h.pid,
            h.short_session()
        );
    }
    for u in &status.unrecorded {
        println!("  {}", unrecorded_line(u, &openers));
    }
    println!("waiting: {}", status.waiting);
    for job in &queue {
        println!("{}", queue_line(job, now));
    }
    0
}

/// The whole time `slots` gives `lsof` and `ps` together.
const OPENERS_BUDGET: Duration = Duration::from_secs(3);

/// A process that has a slot file open, as `lsof` and `ps` name it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Opener {
    pid: u32,
    /// `lsof`'s `c` field, control characters stripped.
    command: String,
    /// The process's age from `ps`, in whole seconds: an upper bound on how
    /// long it has held the slot. `None` when `ps` did not list it.
    age_s: Option<u64>,
}

/// Why `lsof` gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunFail {
    Missing,
    Failed,
    Timeout,
}

impl RunFail {
    fn token(self) -> &'static str {
        match self {
            RunFail::Missing => "missing",
            RunFail::Failed => "failed",
            RunFail::Timeout => "timeout",
        }
    }

    fn text(self) -> &'static str {
        match self {
            RunFail::Missing => "lsof missing",
            RunFail::Failed => "lsof failed",
            RunFail::Timeout => "lsof timed out",
        }
    }
}

/// What the survey learnt about the openers of the unrecorded slot files.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Openers {
    /// Each slot file (as asked) with the processes that have it open.
    Found(Vec<(std::path::PathBuf, Vec<Opener>)>),
    Unknown(RunFail),
}

impl Openers {
    fn of(&self, file: &std::path::Path) -> Result<&[Opener], RunFail> {
        match self {
            Openers::Unknown(why) => Err(*why),
            Openers::Found(found) => Ok(found
                .iter()
                .find(|(f, _)| f == file)
                .map_or(&[][..], |(_, o)| o.as_slice())),
        }
    }
}

/// A command's exit code (`None` when killed by a signal) and its stdout.
type RunOutput = (Option<i32>, Vec<u8>);

/// How the survey runs a command: [`run_capped`], or a test's stand-in.
type Runner<'a> = dyn FnMut(&str, &[String], Duration) -> Result<RunOutput, RunFail> + 'a;

/// Run `program` with `args`, stdin and stderr null and `LC_ALL=C`, for at
/// most `budget`; on timeout the child is killed and reaped. stdout is read
/// on a thread so a full pipe never stalls the child.
fn run_capped(program: &str, args: &[String], budget: Duration) -> Result<RunOutput, RunFail> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                RunFail::Missing
            } else {
                RunFail::Failed
            }
        })?;
    let mut stdout = child.stdout.take().ok_or(RunFail::Failed)?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out); // best-effort: a short read is parsed as far as it goes
        out
    });
    let deadline = Instant::now() + budget;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                let _ = child.kill(); // best-effort: it may have just exited
                let _ = child.wait(); // reap it

                // The reader is not joined: a grandchild holding the pipe
                // would keep it past the budget. It ends with the pipe.
                drop(reader);
                return Err(RunFail::Timeout);
            }
            Err(_) => {
                let _ = child.kill(); // best-effort: the child is abandoned
                let _ = child.wait(); // reap it
                drop(reader); // not joined: it ends with the pipe
                return Err(RunFail::Failed);
            }
        }
    };
    let out = reader.join().map_err(|_| RunFail::Failed)?;
    Ok((status.code(), out))
}

/// The processes other than `own` that have each of `files` open: one
/// `lsof +c 0 -F0pcfn` over all of them, then one `ps` for their ages, both
/// within `budget`. `run` is [`run_capped`], or a test's stand-in.
fn openers_of(
    files: &[std::path::PathBuf],
    own: u32,
    budget: Duration,
    run: &mut Runner<'_>,
) -> Openers {
    let started = Instant::now();
    let mut args: Vec<String> = ["+c", "0", "-F0pcfn", "--"].map(String::from).to_vec();
    args.extend(files.iter().map(|f| f.to_string_lossy().into_owned()));
    let (code, out) = match run("lsof", &args, budget) {
        Ok(answer) => answer,
        Err(why) => return Openers::Unknown(why),
    };
    // lsof exits 1 when some named file has no opener: still an answer.
    if !matches!(code, Some(0 | 1)) {
        return Openers::Unknown(RunFail::Failed);
    }
    // lsof names a file by its real path (`/private/tmp` on macOS).
    let real: Vec<std::path::PathBuf> = files
        .iter()
        .map(|f| std::fs::canonicalize(f).unwrap_or_else(|_| f.clone()))
        .collect();
    let mut found: Vec<(std::path::PathBuf, Vec<Opener>)> =
        files.iter().map(|f| (f.clone(), Vec::new())).collect();
    for (pid, command, name) in lsof_files(&out) {
        if pid == own {
            continue;
        }
        let name = std::path::PathBuf::from(name);
        let Some(index) = real
            .iter()
            .position(|r| *r == name)
            .or_else(|| files.iter().position(|f| *f == name))
        else {
            continue;
        };
        let openers = &mut found[index].1;
        if !openers.iter().any(|o| o.pid == pid) {
            openers.push(Opener {
                pid,
                command,
                age_s: None,
            });
        }
    }
    let mut pids: Vec<u32> = found
        .iter()
        .flat_map(|(_, o)| o.iter().map(|o| o.pid))
        .collect();
    pids.sort_unstable();
    pids.dedup();
    if !pids.is_empty() {
        let left = budget.saturating_sub(started.elapsed());
        let list = pids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let ps_args: Vec<String> = ["-o", "pid=,etime=", "-p", &list]
            .map(String::from)
            .to_vec();
        // A `ps` that fails or lists nothing leaves the ages unknown.
        if let Ok((_, out)) = run("ps", &ps_args, left) {
            let ages = ps_ages(&String::from_utf8_lossy(&out));
            for opener in found.iter_mut().flat_map(|(_, o)| o.iter_mut()) {
                opener.age_s = ages.iter().find(|(p, _)| *p == opener.pid).map(|(_, a)| *a);
            }
        }
    }
    Openers::Found(found)
}

/// `(pid, command, file name)` for each file of `lsof -F0pcfn` output: NUL
/// ends each field, a newline each set; a `p` field starts a process, its
/// `c` names it, and each `n` names one of its files.
fn lsof_files(out: &[u8]) -> Vec<(u32, String, String)> {
    let mut files = Vec::new();
    let mut pid = None;
    let mut command = String::new();
    for field in out.split(|b| *b == 0) {
        let field = String::from_utf8_lossy(field);
        let field = field.trim_start_matches('\n');
        let mut chars = field.chars();
        let Some(tag) = chars.next() else { continue };
        let field_text = chars.as_str();
        match tag {
            'p' => {
                pid = field_text.parse::<u32>().ok();
                command.clear();
            }
            'c' => command = field_text.chars().filter(|c| !c.is_control()).collect(),
            'n' => {
                if let Some(pid) = pid {
                    files.push((pid, command.clone(), field_text.to_string()));
                }
            }
            _ => {}
        }
    }
    files
}

/// `(pid, age in seconds)` from `ps -o pid=,etime=` lines; a line that does
/// not parse is skipped.
fn ps_ages(out: &str) -> Vec<(u32, u64)> {
    out.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid = words.next()?.parse().ok()?;
            Some((pid, etime_seconds(words.next()?)?))
        })
        .collect()
}

/// `ps`'s `etime`, `[[dd-]hh:]mm:ss`, in seconds.
fn etime_seconds(etime: &str) -> Option<u64> {
    let (days, clock) = match etime.split_once('-') {
        Some((d, rest)) => (d.parse::<u64>().ok()?, rest),
        None => (0, etime),
    };
    let parts: Vec<u64> = clock
        .split(':')
        .map(|p| p.parse::<u64>().ok())
        .collect::<Option<_>>()?;
    let (h, m, s) = match parts.as_slice() {
        [m, s] => (0, *m, *s),
        [h, m, s] => (*h, *m, *s),
        _ => return None,
    };
    Some(((days * 24 + h) * 60 + m) * 60 + s)
}

/// `slot 0: no record; open by pid 50795 (amont, running 1h17m)`.
fn unrecorded_line(u: &greenharness_slots::Unrecorded, openers: &Openers) -> String {
    let by = match openers.of(&u.file) {
        Err(why) => format!("open by: unknown ({})", why.text()),
        Ok([]) => "open by: none".to_string(),
        Ok(list) => {
            let each: Vec<String> = list
                .iter()
                .map(|o| match o.age_s {
                    Some(age) => format!(
                        "pid {} ({}, running {})",
                        o.pid,
                        o.command,
                        greenharness_slots::wait_text(u128::from(age) * 1000)
                    ),
                    None => format!("pid {} ({})", o.pid, o.command),
                })
                .collect();
            format!("open by {}", each.join(", "))
        }
    };
    format!("slot {}: {}; {by}", u.slot, u.cause)
}

/// The `unrecorded` entries of `slots --json`, comma-joined.
fn unrecorded_json(unrecorded: &[greenharness_slots::Unrecorded], openers: &Openers) -> String {
    use crate::json::escape;
    unrecorded
        .iter()
        .map(|u| {
            let record_pid = match u.cause {
                greenharness_slots::RecordCause::Stale { pid } => pid.to_string(),
                greenharness_slots::RecordCause::NoRecord
                | greenharness_slots::RecordCause::OldClient
                | greenharness_slots::RecordCause::Unreadable => "null".to_string(),
            };
            let (open_by, error) = match openers.of(&u.file) {
                Err(why) => ("null".to_string(), format!("\"{}\"", why.token())),
                Ok(list) => {
                    let each: Vec<String> = list
                        .iter()
                        .map(|o| {
                            format!(
                                "{{\"pid\":{},\"command\":\"{}\",\"age_s\":{}}}",
                                o.pid,
                                escape(&o.command),
                                o.age_s.map_or("null".to_string(), |a| a.to_string())
                            )
                        })
                        .collect();
                    (format!("[{}]", each.join(",")), "null".to_string())
                }
            };
            format!(
                "{{\"slot\":{},\"cause\":\"{}\",\"record_pid\":{record_pid},\"open_by\":{open_by},\"open_by_error\":{error}}}",
                u.slot,
                u.cause.token()
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The widest a `slots` line may be.
const COLUMNS: usize = 80;

fn queue_line(job: &greenharness_slots::QueuedJob, now_ms: u128) -> String {
    match job.state {
        greenharness_slots::JobState::Waiting { position } => line_of(
            Some(position),
            &job.id,
            job.holder.as_ref(),
            Some(now_ms.saturating_sub(job.joined_ms)),
        ),
        greenharness_slots::JobState::Gone => line_of(None, &job.id, job.holder.as_ref(), None),
    }
}

/// One queued job from its parts; `waited_ms` is `None` for a gone job. The
/// position is `-` for a gone job; a live job's is the `--to` a promotion uses.
fn line_of(
    position: Option<usize>,
    id: &str,
    holder: Option<&greenharness_slots::Holder>,
    waited_ms: Option<u128>,
) -> String {
    let position = position.map_or("-".to_string(), |p| p.to_string());
    let (session, what) = match (holder, waited_ms) {
        (_, None) => ("-", "gone".to_string()),
        (None, Some(_)) => ("-", "old client".to_string()),
        (Some(h), Some(_)) => {
            let repo = std::path::Path::new(&h.repo)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| h.repo.clone());
            (
                h.short_session(),
                format!("{}: {} ({repo})", h.tool, h.command),
            )
        }
    };
    let wait = waited_ms.map_or("-".to_string(), greenharness_slots::wait_text);
    let head = format!("  {position:>2}  {id}  {wait}  {session}  ");
    let room = COLUMNS.saturating_sub(head.chars().count());
    let what = if what.chars().count() > room {
        let cut: String = what.chars().take(room.saturating_sub(1)).collect();
        format!("{cut}…")
    } else {
        what
    };
    format!("{head}{what}")
}

/// One queued job for `slots --json`: `position`, `waited_ms` and `gone` follow
/// its state; `session` to `repo` are `null` for an older client's ticket.
fn queue_json(job: &greenharness_slots::QueuedJob, now_ms: u128) -> String {
    use crate::json::escape;
    let text = |s: Option<&str>| s.map_or("null".to_string(), |s| format!("\"{}\"", escape(s)));
    let h = job.holder.as_ref();
    let (position, waited, gone) = match job.state {
        greenharness_slots::JobState::Waiting { position } => (
            position.to_string(),
            now_ms.saturating_sub(job.joined_ms).to_string(),
            false,
        ),
        greenharness_slots::JobState::Gone => ("null".to_string(), "null".to_string(), true),
    };
    format!(
        "{{\"id\":\"{}\",\"position\":{position},\"waited_ms\":{waited},\"session\":{},\"tool\":{},\"command\":{},\"repo\":{},\"gone\":{gone}}}",
        escape(&job.id),
        text(h.map(|h| h.session.as_str()).filter(|s| !s.is_empty())),
        text(h.map(|h| h.tool.as_str())),
        text(h.map(|h| h.command.as_str())),
        text(h.map(|h| h.repo.as_str())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    /// A clock the test moves by hand: monotonic time and wall milliseconds.
    struct HandClock {
        monotonic: std::cell::Cell<Duration>,
        wall_ms: std::cell::Cell<u128>,
    }

    #[cfg(unix)]
    impl greenharness_slots::LineClock for HandClock {
        fn monotonic(&self) -> Duration {
            self.monotonic.get()
        }

        fn wall_ms(&self) -> u128 {
            self.wall_ms.get()
        }
    }

    #[cfg(unix)]
    /// A wall time the slot directory's `admitted-at` stamp starts at.
    const WALL0: u128 = 1_700_000_000_000;

    #[cfg(unix)]
    /// A slot directory with its one slot held and a waiter behind it, the
    /// last admission stamped at [`WALL0`]. The lease keeps the slot held.
    fn a_full_line(
        tag: &str,
    ) -> (
        std::path::PathBuf,
        greenharness_slots::Lease,
        greenharness_slots::Waiter,
    ) {
        use greenharness_slots::{Holder, Sizing, WaitBounds, Waiter};
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("greengate-slotcmd-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); // best-effort: a leftover from an earlier run
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let holder =
            Waiter::new_in(&dir, Sizing::Fixed(1), 1, Holder::here("t", "holder")).unwrap();
        let bounds = WaitBounds {
            window: None,
            ceiling: Duration::from_secs(5),
        };
        let held = greenharness_slots::wait_in_line_paced(
            holder,
            bounds,
            |_| {},
            |_| ControlFlow::<()>::Continue(()),
        )
        .expect("an empty line admits the first waiter");
        std::fs::write(dir.join("admitted-at"), WALL0.to_string()).unwrap();
        let waiter =
            Waiter::new_in(&dir, Sizing::Fixed(1), 1, Holder::here("t", "waiter")).unwrap();
        (dir, held, waiter)
    }

    #[cfg(unix)]
    /// Waits `waiter` on a hand clock moved 10 s a pause. When `admit_every`
    /// is set, the pause stamps an admission elsewhere that often. Returns how
    /// the wait ended and the longest time it was still waiting.
    fn wait_by_hand(
        dir: &std::path::Path,
        waiter: greenharness_slots::Waiter,
        bounds: greenharness_slots::WaitBounds,
        admit_every: Option<u64>,
    ) -> (greenharness_slots::LineEnd, Duration) {
        let clock = HandClock {
            monotonic: std::cell::Cell::new(Duration::ZERO),
            wall_ms: std::cell::Cell::new(WALL0),
        };
        let mut waited = Duration::ZERO;
        let ended = greenharness_slots::wait_in_line_clocked(
            waiter,
            bounds,
            &clock,
            |_| {},
            |_| {
                waited = clock.monotonic.get();
                let now = clock.monotonic.get() + Duration::from_secs(10);
                clock.monotonic.set(now);
                clock.wall_ms.set(WALL0 + now.as_millis());
                if admit_every.is_some_and(|every| now.as_secs() % every == 0) {
                    std::fs::write(dir.join("admitted-at"), clock.wall_ms.get().to_string())
                        .unwrap();
                }
                ControlFlow::<()>::Continue(())
            },
        );
        match ended {
            Err(greenharness_slots::Ended::Line(end)) => (end, waited),
            Err(greenharness_slots::Ended::Caller(())) => panic!("the pause never breaks"),
            Ok(_) => panic!("the slot is held: nothing may be admitted"),
        }
    }

    /// f70: a detached worker's line that does not move (the slot held, no
    /// admission anywhere, no change of place) ends on the stall at 300 s.
    #[test]
    #[cfg(unix)]
    fn a_detached_worker_ends_on_a_stalled_line() {
        let (dir, _held, waiter) = a_full_line("stalled");
        let (bounds, warning) = wait_bounds(Caller::DetachedWorker, DETACHED_MAX_WAIT, None);
        assert_eq!(warning, None);
        match wait_by_hand(&dir, waiter, bounds, None) {
            (greenharness_slots::LineEnd::Stalled { window, .. }, waited) => {
                assert_eq!(window, Duration::from_secs(300));
                assert!(waited < Duration::from_secs(300), "{waited:?}");
            }
            (other, _) => panic!("expected a stall, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir); // best-effort: scratch
    }

    /// f70: a moving line (an admission elsewhere every minute) keeps a
    /// detached worker waiting past the old 1800 s, to its 3600 s bound.
    #[test]
    #[cfg(unix)]
    fn a_detached_worker_waits_past_1800_s_while_the_line_moves() {
        let (dir, _held, waiter) = a_full_line("moving");
        let (bounds, _) = wait_bounds(Caller::DetachedWorker, DETACHED_MAX_WAIT, None);
        match wait_by_hand(&dir, waiter, bounds, Some(60)) {
            (greenharness_slots::LineEnd::Ceiling { waited }, last) => {
                assert!(waited >= DETACHED_MAX_WAIT, "{waited:?}");
                assert!(last > Duration::from_secs(1800), "{last:?}");
            }
            (other, _) => panic!("expected the 3600 s bound, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir); // best-effort: scratch
    }

    /// f70: a worker's own `--wait` shorter than the window ends at that
    /// ceiling, never on a stall; a bad seam value is 300 s and a warning.
    #[test]
    #[cfg(unix)]
    fn a_short_detached_wait_ends_at_its_ceiling_and_a_bad_seam_warns() {
        let (dir, _held, waiter) = a_full_line("short");
        let (bounds, _) = wait_bounds(Caller::DetachedWorker, Duration::from_secs(200), None);
        match wait_by_hand(&dir, waiter, bounds, None) {
            (greenharness_slots::LineEnd::Ceiling { waited }, _) => {
                assert!(waited >= Duration::from_secs(200), "{waited:?}");
            }
            (other, _) => panic!("expected the ceiling, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir); // best-effort: scratch
        let (bounds, warning) = wait_bounds(Caller::DetachedWorker, DETACHED_MAX_WAIT, Some("abc"));
        assert_eq!(bounds.window, Some(Duration::from_secs(300)));
        assert!(warning.is_some_and(|w| w.contains(STALL_ENV)));
        let (bounds, _) = wait_bounds(Caller::DetachedWorker, DETACHED_MAX_WAIT, Some("2"));
        assert_eq!(bounds.window, Some(Duration::from_secs(2)));
    }

    /// A foreground wait has no stall window and ignores the seam (t21).
    #[test]
    fn a_foreground_wait_has_no_stall_window() {
        let (bounds, warning) =
            wait_bounds(Caller::Foreground, Duration::from_secs(90), Some("abc"));
        assert_eq!(bounds.window, None);
        assert_eq!(bounds.ceiling, Duration::from_secs(90));
        assert_eq!(warning, None);
    }

    /// The two ends a worker can reach read differently; only a ceiling at
    /// the detached default says so, and each fits in 80 columns.
    #[test]
    fn a_workers_end_lines_say_which_end() {
        use greenharness_slots::LineEnd;
        let stalled = LineEnd::Stalled {
            window: Duration::from_secs(300),
            position: 1,
        };
        let ceiling = LineEnd::Ceiling {
            waited: DETACHED_MAX_WAIT,
        };
        let stall = end_message(&stalled, DETACHED_MAX_WAIT, Caller::DetachedWorker);
        let bound = end_message(&ceiling, DETACHED_MAX_WAIT, Caller::DetachedWorker);
        assert_eq!(stall, "no progress in the host slot line for 300s");
        assert_eq!(bound, "no host slot within --wait 3600s (detached default)");
        assert_eq!(
            end_message(&ceiling, Duration::from_secs(1), Caller::DetachedWorker),
            "no host slot within --wait 1s"
        );
        assert_eq!(
            end_message(&ceiling, DETACHED_MAX_WAIT, Caller::Foreground),
            "no host slot within --wait 3600s"
        );
        for line in [stall, bound] {
            assert!(format!("{BIN}: {line}").len() < 80, "{line}");
        }
    }

    fn rerun(weight: u32, secs: u64, words: &[&str]) -> String {
        let args: Vec<OsString> = words.iter().map(OsString::from).collect();
        let (program, rest) = args.split_first().unwrap();
        String::from_utf8(rerun_command(
            weight,
            Duration::from_secs(secs),
            program,
            rest,
        ))
        .unwrap()
    }

    /// The rerun line carries `--weight` and `--wait` only when they differ,
    /// drops a worker's 3600 s, and quotes what a shell would split.
    #[test]
    fn the_rerun_line_is_the_command_as_run() {
        assert_eq!(
            rerun(1, 90, &["cargo", "test"]),
            "greengate slot run -- cargo test"
        );
        assert_eq!(
            rerun(3, 30, &["true"]),
            "greengate slot run --weight 3 --wait 30 -- true"
        );
        assert_eq!(
            rerun(1, 570, &["true"]),
            "greengate slot run --wait 570 -- true"
        );
        assert_eq!(
            rerun(1, DETACHED_MAX_WAIT.as_secs(), &["true"]),
            "greengate slot run -- true"
        );
        assert_eq!(
            rerun(1, 90, &["sh", "-c", "a b; $x", "it's", "", "new\nline"]),
            "greengate slot run -- sh -c 'a b; $x' 'it'\\''s' '' $'new\\nline'"
        );
    }

    /// A carriage return alone takes the one-line quoting too.
    #[test]
    fn a_carriage_return_is_escaped_in_the_rerun_line() {
        assert_eq!(
            rerun(1, 90, &["echo", "a\rb"]),
            "greengate slot run -- echo $'a\\rb'"
        );
    }

    /// An argument that is not UTF-8 is carried byte for byte.
    #[cfg(unix)]
    #[test]
    fn a_non_utf8_argument_survives_the_rerun_line() {
        use std::os::unix::ffi::OsStringExt;
        let program = OsString::from("echo");
        let odd = OsString::from_vec(vec![b'a', 0xff, b' ']);
        let line = rerun_command(1, DEFAULT_MAX_WAIT, &program, &[odd]);
        assert_eq!(line, b"greengate slot run -- echo 'a\xff '".to_vec());
    }

    /// The poll interval keeps within 20 % of 200 ms.
    #[test]
    fn the_poll_jitter_stays_within_twenty_percent() {
        for _ in 0..200 {
            let d = jittered(Duration::from_millis(200));
            assert!(
                d >= Duration::from_millis(160) && d <= Duration::from_millis(240),
                "{d:?}"
            );
        }
    }

    /// Only a stop that ended the waiting alone prints the rerun line.
    #[test]
    fn only_sigint_and_sigterm_name_a_rerun() {
        let end = |stop: Stop| {
            let rerun = b"greengate slot run -- true".to_vec();
            let base = WaitEnd {
                json: false,
                target: String::new(),
                state: "error",
                exit: 0,
                elapsed: Duration::ZERO,
                cap: Duration::ZERO,
                polls: 0,
                detail: "{}".to_string(),
                rerun: None,
            };
            (
                stop.exit_code(),
                stopped_end(stop, base, &rerun).rerun.is_some(),
            )
        };
        assert_eq!(end(Stop::Signal(SIGINT)), (130, true));
        assert_eq!(end(Stop::Signal(SIGTERM)), (143, true));
        assert_eq!(end(Stop::Signal(SIGHUP)), (129, false));
        assert_eq!(end(Stop::ParentGone(41)), (129, false));
    }

    /// `ps`'s `etime` in its three shapes, and nonsense refused.
    #[test]
    fn etime_reads_minutes_hours_and_days() {
        assert_eq!(etime_seconds("05:03"), Some(303));
        assert_eq!(etime_seconds("1:02:03"), Some(3723));
        assert_eq!(etime_seconds("3-01:02:03"), Some(3 * 86_400 + 3723));
        assert_eq!(etime_seconds("01-10:58:04"), Some(86_400 + 39_484));
        assert_eq!(etime_seconds("x"), None);
        assert_eq!(etime_seconds("1:2:3:4"), None);
    }

    /// `lsof -F0pcfn` as macOS prints it: each pid with its command and
    /// files; control characters in a command are dropped.
    #[test]
    fn lsof_fields_name_each_pid_with_its_files() {
        let out = b"p41949\0cgs\x07leep\0\nf3\0n/private/tmp/a/slot-0\0\nf4\0n/private/tmp/a/slot-1\0\np62749\0crelais\0\nf16\0n/private/tmp/a/slot-1\0\n";
        assert_eq!(
            lsof_files(out),
            [
                (
                    41949,
                    "gsleep".to_string(),
                    "/private/tmp/a/slot-0".to_string()
                ),
                (
                    41949,
                    "gsleep".to_string(),
                    "/private/tmp/a/slot-1".to_string()
                ),
                (
                    62749,
                    "relais".to_string(),
                    "/private/tmp/a/slot-1".to_string()
                ),
            ]
        );
    }

    fn fake(
        lsof: Result<RunOutput, RunFail>,
        ps: &'static str,
    ) -> impl FnMut(&str, &[String], Duration) -> Result<RunOutput, RunFail> {
        move |program, _args, _budget| match program {
            "lsof" => lsof.clone(),
            _ => Ok((Some(0), ps.as_bytes().to_vec())),
        }
    }

    /// Each slot file gets only its own openers, the survey's own pid is left
    /// out, and `ps` gives the ages; a pid `ps` does not list has none.
    #[test]
    fn openers_are_matched_to_their_slot_file_with_ages() {
        let files = [
            std::path::PathBuf::from("/nowhere/slot-0"),
            std::path::PathBuf::from("/nowhere/slot-1"),
        ];
        let lsof = b"p7\0camont\0\nf3\0n/nowhere/slot-0\0\np8\0cslots\0\nf3\0n/nowhere/slot-0\0\np9\0crelais\0\nf5\0n/nowhere/slot-1\0\n".to_vec();
        let mut run = fake(Ok((Some(0), lsof)), "    7    1:17:03\n");
        let got = openers_of(&files, 8, OPENERS_BUDGET, &mut run);
        let amont = Opener {
            pid: 7,
            command: "amont".into(),
            age_s: Some(4623),
        };
        let relais = Opener {
            pid: 9,
            command: "relais".into(),
            age_s: None,
        };
        assert_eq!(got.of(&files[0]), Ok(&[amont][..]));
        assert_eq!(got.of(&files[1]), Ok(&[relais][..]));
    }

    /// lsof exit 1 with no output is an answer (no opener); a missing lsof,
    /// a timeout or another exit is not.
    #[test]
    fn lsof_failures_are_named_and_exit_one_is_an_answer() {
        let files = [std::path::PathBuf::from("/nowhere/slot-0")];
        let none = openers_of(
            &files,
            1,
            OPENERS_BUDGET,
            &mut fake(Ok((Some(1), Vec::new())), ""),
        );
        assert_eq!(none.of(&files[0]), Ok(&[][..]));
        for (answer, why) in [
            (Err(RunFail::Missing), RunFail::Missing),
            (Err(RunFail::Timeout), RunFail::Timeout),
            (Ok((Some(2), Vec::new())), RunFail::Failed),
            (Ok((None, Vec::new())), RunFail::Failed),
        ] {
            let got = openers_of(&files, 1, OPENERS_BUDGET, &mut fake(answer, ""));
            assert_eq!(got, Openers::Unknown(why));
        }
    }

    /// The survey's line and JSON entry for each cause and each answer.
    #[test]
    fn an_unrecorded_slot_reads_its_cause_and_openers() {
        use greenharness_slots::{RecordCause, Unrecorded};
        let file = std::path::PathBuf::from("/nowhere/slot-0");
        let u = |cause| Unrecorded {
            slot: 0,
            file: file.clone(),
            cause,
        };
        let found = Openers::Found(vec![(
            file.clone(),
            vec![
                Opener {
                    pid: 50795,
                    command: "amont".into(),
                    age_s: Some(4620),
                },
                Opener {
                    pid: 12,
                    command: "x".into(),
                    age_s: None,
                },
            ],
        )]);
        assert_eq!(
            unrecorded_line(&u(RecordCause::NoRecord), &found),
            "slot 0: no record; open by pid 50795 (amont, running 1h17m), pid 12 (x)"
        );
        assert_eq!(
            unrecorded_line(
                &u(RecordCause::Stale { pid: 4 }),
                &Openers::Found(Vec::new())
            ),
            "slot 0: stale record (pid 4 exited); open by: none"
        );
        assert_eq!(
            unrecorded_line(
                &u(RecordCause::OldClient),
                &Openers::Unknown(RunFail::Timeout)
            ),
            "slot 0: old client; open by: unknown (lsof timed out)"
        );
        assert_eq!(
            unrecorded_json(&[u(RecordCause::NoRecord)], &found),
            "{\"slot\":0,\"cause\":\"no_record\",\"record_pid\":null,\"open_by\":[{\"pid\":50795,\"command\":\"amont\",\"age_s\":4620},{\"pid\":12,\"command\":\"x\",\"age_s\":null}],\"open_by_error\":null}"
        );
        assert_eq!(
            unrecorded_json(&[u(RecordCause::Stale { pid: 4 })], &Openers::Unknown(RunFail::Missing)),
            "{\"slot\":0,\"cause\":\"stale\",\"record_pid\":4,\"open_by\":null,\"open_by_error\":\"missing\"}"
        );
    }

    /// The real runner: a missing program and a child past its budget, which
    /// is killed and reaped well before it would end.
    #[cfg(unix)]
    #[test]
    fn the_runner_names_a_missing_program_and_kills_a_slow_one() {
        assert_eq!(
            run_capped("greengate-no-such-program", &[], Duration::from_secs(1)),
            Err(RunFail::Missing)
        );
        let started = Instant::now();
        assert_eq!(
            run_capped("sleep", &["10".to_string()], Duration::from_millis(200)),
            Err(RunFail::Timeout)
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        let (code, out) = run_capped("echo", &["hi".to_string()], Duration::from_secs(5)).unwrap();
        assert_eq!((code, out), (Some(0), b"hi\n".to_vec()));
    }

    fn os(v: &[&str]) -> Vec<OsString> {
        v.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_cores_phrase_names_threads_and_overrides_only_when_they_matter() {
        use greenharness_slots::host::Source;
        assert_eq!(cores_phrase(6, 12, Source::Detected), "6 cores, 12 threads");
        assert_eq!(cores_phrase(10, 10, Source::Detected), "10 cores");
        assert_eq!(
            cores_phrase(4, 12, Source::Env),
            "4 cores, 12 threads (env)"
        );
        assert_eq!(
            cores_phrase(4, 12, Source::Global),
            "4 cores, 12 threads (git)"
        );
        assert_eq!(
            cores_phrase(8, 8, Source::LogicalFallback),
            "8 cores (logical)"
        );
        // A large host with every slot held, a heavy load and the longest tag
        // still fits in 80 columns.
        let header = format!(
            "host slots: 64 of 64 held (auto: load 99.9, {})",
            cores_phrase(128, 256, Source::LimitedByAffinity)
        );
        assert!(header.len() <= 80, "{} columns: {header}", header.len());
    }

    /// A queue line stays within 80 columns with a 7-digit pid and a
    /// 200-character command, and keeps its leading fields whole.
    #[test]
    fn a_queue_line_fits_80_columns() {
        let holder = greenharness_slots::Holder {
            pid: 4_194_303,
            tool: "greengate slot run".to_string(),
            repo: "/Users/x/Developer/Perso/a-rather-long-worktree-name".to_string(),
            command: "c".repeat(200),
            session: "0b1c2d3e-aaaa-bbbb".to_string(),
            started_ms: 0,
            jobs: Some(2),
        };
        let line = line_of(Some(12), "4194303-17", Some(&holder), Some(3_900_000));
        assert!(line.chars().count() <= COLUMNS, "{line}");
        assert!(
            line.starts_with("  12  4194303-17  1h05m  0b1c2d3e  greengate slot run: c"),
            "{line}"
        );
        assert!(line.ends_with('…'), "{line}");
        assert_eq!(line_of(None, "1-0", None, None), "   -  1-0  -  -  gone");
        assert_eq!(
            line_of(Some(0), "1-0", None, Some(0)),
            "   0  1-0  <1m  -  old client"
        );
    }

    #[test]
    fn promote_takes_one_job_a_reason_and_an_optional_place() {
        let (id, reason, to) = parse_promote(
            &os(&["123-4", "--reason", "the person waits", "--to=2"]),
            &[],
        )
        .unwrap();
        assert_eq!(
            (id.as_str(), reason.as_str(), to),
            ("123-4", "the person waits", 2)
        );
        assert_eq!(
            parse_promote(&os(&["--reason=r", "9-0"]), &[]).unwrap().2,
            0
        );
        assert!(parse_promote(&os(&["9-0"]), &[])
            .unwrap_err()
            .contains("--reason"));
        assert!(parse_promote(&os(&["9-0", "--reason", " "]), &[])
            .unwrap_err()
            .contains("--reason"));
        assert!(parse_promote(&os(&["--reason", "r"]), &[])
            .unwrap_err()
            .contains("name the job"));
        assert!(parse_promote(&os(&["9-0", "8-0", "--reason", "r"]), &[])
            .unwrap_err()
            .contains("one job"));
        assert!(
            parse_promote(&os(&["9-0", "--reason", "r", "--to", "x"]), &[])
                .unwrap_err()
                .contains("--to")
        );
        assert!(parse_promote(&os(&["9-0", "--why", "r"]), &[])
            .unwrap_err()
            .contains("unknown"));
    }

    /// Each verb's parser takes every flag on its own list, and the exported
    /// lists the dispatcher reads are exactly the verbs' lists: a flag listed
    /// with no arm, or an arm with no listing, fails here or at the gate.
    #[test]
    fn each_listed_flag_is_parsed_by_its_verb() {
        for flag in PROMOTE_VALUED {
            let got = parse_promote(&os(&["9-0", "--reason", "r", flag, "1"]), &[]);
            assert!(got.is_ok(), "promote refused its own {flag}: {got:?}");
        }
        for flag in RUN_VALUED {
            let got = parse(&os(&[flag, "1"]));
            assert!(got.is_ok(), "run refused its own {flag}: {got:?}");
        }
        for flag in RUN_SWITCHES {
            let got = parse(&os(&[flag]));
            assert!(got.is_ok(), "run refused its own {flag}: {got:?}");
        }
        assert_eq!(SLOT_VALUED, [RUN_VALUED, PROMOTE_VALUED].concat());
        // The dispatcher passes another verb's flag; the verb refuses it.
        assert_eq!(
            parse_promote(&os(&["9-0", "--reason", "r", "--weight", "2"]), &[]).unwrap_err(),
            "unknown argument \"--weight\""
        );
        // A value an arm takes is never read as a flag.
        let (_, reason, _) = parse_promote(&os(&["9-0", "--reason", "-x"]), &[]).unwrap();
        assert_eq!(reason, "-x");
    }

    /// The words after `--` are the job's id only: a flag-looking one is an
    /// id, not a flag, and a second job is refused.
    #[test]
    fn the_operand_after_dashes_is_the_job_and_only_the_job() {
        let (id, reason, _) = parse_promote(&os(&["--reason", "r"]), &os(&["9-0"])).unwrap();
        assert_eq!((id.as_str(), reason.as_str()), ("9-0", "r"));
        let (id, _, to) = parse_promote(&os(&["--reason", "r"]), &os(&["--to"])).unwrap();
        assert_eq!((id.as_str(), to), ("--to", 0), "a flag after -- is an id");
        assert!(parse_promote(&os(&["9-0", "--reason", "r"]), &os(&["8-0"]))
            .unwrap_err()
            .contains("one job"));
        assert!(parse_promote(&os(&["--reason", "r"]), &os(&["9-0", "8-0"]))
            .unwrap_err()
            .contains("one job"));
    }

    fn said(answer: greenharness_slots::PromoteAnswer, to: usize) -> (String, i32) {
        let (lines, code) = promote_report(answer, "42-1", to);
        // The off refusal is the one this switch adds: it fits 80 columns.
        // The older refusals keep their wording.
        if lines.iter().any(|l| l.contains("refused (off)")) {
            assert!(
                lines.iter().all(|l| l.chars().count() <= 80),
                "a line is over 80 columns: {lines:?}"
            );
        }
        (lines.join("\n"), code)
    }

    #[test]
    fn a_lock_that_stayed_held_exits_75_with_the_retry_command() {
        let busy = greenharness_slots::PromoteError::LockBusy {
            waited: std::time::Duration::from_secs(10),
        };
        let (text, code) = said(Err(busy), 2);
        assert_eq!(code, BUSY_EXIT);
        assert!(
            text.contains("stayed held for 10s; nothing moved"),
            "{text}"
        );
        assert!(
            text.contains("retry: greengate slot promote 42-1 --to 2 --reason <text>"),
            "{text}"
        );
    }

    #[test]
    fn an_io_error_exits_74_and_names_its_cause_once() {
        let error = greenharness_slots::PromoteError::Io {
            step: "reading the queue in",
            path: std::path::PathBuf::from("/x/queue"),
            source: std::io::Error::other("disk gone"),
        };
        let (text, code) = said(Err(error), 0);
        assert_eq!(code, QUEUE_FAILED_EXIT);
        assert_eq!(text.matches("disk gone").count(), 1, "{text}");
    }

    #[test]
    fn each_refusal_says_its_limit_and_what_to_do_next() {
        use greenharness_slots::host::OffBy;
        use greenharness_slots::Refused;
        let cases = [
            (
                Refused::NoRoom {
                    id: "42-1".into(),
                    to: 2,
                },
                "try: greengate slot promote 42-1 --to 3 --reason <text>",
            ),
            (
                Refused::NoRoom {
                    id: "42-1".into(),
                    to: 2,
                },
                "see: greengate slots",
            ),
            (
                Refused::NoSession,
                "CLAUDE_CODE_SESSION_ID, GREENLIFT_SESSION_ID, RELAIS_SESSION_ID or CLAUDE_SESSION_ID",
            ),
            (
                Refused::NoReason,
                "greengate slot promote 42-1 --reason <text>",
            ),
            (
                Refused::NotQueued { id: "42-1".into() },
                "see: greengate slots",
            ),
            (
                Refused::Off { by: OffBy::Global },
                "set by: git config --global greengate.hostPromote 0",
            ),
            (
                Refused::Off { by: OffBy::System },
                "set by: git config --system greengate.hostPromote 0",
            ),
            (
                Refused::Off { by: OffBy::Env },
                "set by: GREENGATE_HOST_PROMOTE=0 in the environment",
            ),
        ];
        for (refused, hint) in cases {
            let limit = refused.limit();
            let (text, code) = said(Ok(Err(refused)), 0);
            assert_eq!(code, 1);
            assert!(text.contains(&format!("refused ({limit})")), "{text}");
            assert!(text.contains(hint), "{hint:?} missing from {text}");
        }
    }

    #[test]
    fn flags_take_a_separate_or_an_inline_value_and_nothing_else() {
        let flags = parse(&os(&["--weight", "2", "--on-timeout=run"])).unwrap();
        assert_eq!(value(&flags, "--weight"), Some("2"));
        assert_eq!(value(&flags, "--on-timeout"), Some("run"));
        assert!(parse(&os(&["--wieght", "2"]))
            .unwrap_err()
            .contains("unknown"));
        assert!(parse(&os(&["extra"])).unwrap_err().contains("unknown"));
        assert!(parse(&os(&["--max-wait"]))
            .unwrap_err()
            .contains("needs a value"));
    }

    /// A writer whose reader is gone, as a dead parent's stderr pipe is.
    struct BrokenPipe;

    impl Write for BrokenPipe {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }

    #[test]
    fn a_line_to_a_closed_pipe_is_dropped_without_a_panic() {
        say(&mut BrokenPipe, "greengate: parent 41 exited");
        let mut open = Vec::new();
        say(&mut open, "kept");
        assert_eq!(open, b"kept\n");
    }

    #[test]
    fn the_command_is_everything_after_the_first_dashes() {
        let args = os(&[
            "run",
            "--weight",
            "2",
            "--",
            "cargo",
            "test",
            "--",
            "--nocapture",
        ]);
        let (own, cmd) = split_at_dashes(&args);
        assert_eq!(own, &os(&["run", "--weight", "2"])[..]);
        assert_eq!(cmd, &os(&["cargo", "test", "--", "--nocapture"])[..]);
    }

    /// The floor's line under the `slots` header: the pressure while it can
    /// shut the floor, the switch when that is off, nothing for a fixed count.
    #[test]
    fn slots_says_what_shuts_the_second_slot() {
        use greenharness_slots::host::OffBy;
        use greenharness_slots::{MemoryPressure, Sizing};
        let auto = |memory| second_slot_line(Sizing::Auto, None, memory);
        assert_eq!(auto(Some(MemoryPressure::Normal)), None);
        for (memory, line) in [
            (Some(MemoryPressure::Warning), "memory pressure: warning"),
            (Some(MemoryPressure::Critical), "memory pressure: critical"),
            (None, "memory pressure: unreadable"),
        ] {
            assert_eq!(auto(memory).as_deref(), Some(line));
        }
        let warning = Some(MemoryPressure::Warning);
        assert_eq!(
            second_slot_line(Sizing::AutoLoad, Some(OffBy::System), warning).as_deref(),
            Some("host second slot: off (git config --system greengate.hostSecondSlot)")
        );
        let fixed = second_slot_line(Sizing::Fixed(3), Some(OffBy::Global), warning);
        assert_eq!(fixed, None);
    }
}
