//! `land --detach`, its hidden worker, and `land --wait`.
//!
//! The launcher judges `HEAD`, writes the receipt once as `running`, starts
//! a worker that holds the receipt's `flock`, and returns. The worker pushes
//! only the judged sha, never retries, and always finalizes the receipt.
//! `--wait` reads the receipt: a `running` receipt whose lock is free belongs
//! to a dead worker (a pid is reused; a lock is not).

use crate::json_read::{self, Value};
use crate::land::WaitOutput;
use crate::land::{
    finish, lock_held, now_nanos, quoted, receipt_body, receipt_dir, shell_word, short, shown_ref,
    verdict_word, write_atomic, Meta, Options, Report, Status,
};
use crate::names::BIN;
use crate::posix_signal::{libc_pipe, libc_read, libc_signal, libc_write, SIGHUP, SIGINT, SIGTERM};
use std::fs::File;
use std::os::unix::io::FromRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a launch waits for another launch's check to end.
const LAUNCH_LOCK_BUDGET: Duration = Duration::from_secs(10);

/// Exit code of `--wait` when the worker died without finalizing: a
/// refusal, as the plan says; the died lines tell it apart.
const WORKER_DIED: i32 = 1;

fn wait_command(receipt: &Path) -> String {
    format!("{BIN} land --wait {}", quoted(&receipt.to_string_lossy()))
}

fn lock_path(receipt: &Path) -> PathBuf {
    let mut lock = receipt.as_os_str().to_owned();
    lock.push(".lock");
    PathBuf::from(lock)
}

/// What `--wait` and the worker read back from a receipt.
struct View {
    status: String,
    exit: Option<i32>,
    branch: String,
    dst: String,
    remote_before: String,
    remote_after: String,
    started: i64,
    judged: String,
    log: String,
    worker_pid: Option<u32>,
    flags: Vec<String>,
}

fn text(doc: &Value, key: &str) -> String {
    doc.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn number(doc: &Value, key: &str) -> Option<i64> {
    match doc.get(key) {
        Some(Value::Num(n)) => n.parse().ok(),
        _ => None,
    }
}

fn read_view(path: &Path) -> Option<View> {
    let doc = json_read::parse(std::fs::read_to_string(path).ok()?.trim())?;
    Some(View {
        status: doc.get("status")?.as_str()?.to_string(),
        exit: number(&doc, "exit").and_then(|n| i32::try_from(n).ok()),
        branch: text(&doc, "branch"),
        dst: text(&doc, "dst"),
        remote_before: text(&doc, "remote_before"),
        remote_after: text(&doc, "remote_after"),
        started: number(&doc, "started").unwrap_or(0),
        judged: text(&doc, "judged"),
        log: text(&doc, "log"),
        worker_pid: number(&doc, "worker_pid")
            .and_then(|n| u32::try_from(n).ok())
            .filter(|pid| *pid != 0),
        flags: doc
            .get("flags")
            .map(|f| {
                f.items()
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// The status word a final receipt carries, as the exit code it stands for.
fn code_of_word(word: &str) -> i32 {
    match word {
        "landed" => 0,
        "usage" => 2,
        "unreachable" | "unverified" => 3,
        "not-observed" => 4,
        "answer-needed" => 5,
        "interrupted" => 130,
        _ => 1,
    }
}

/// The object the land will push, as `land` resolves it: HEAD, or the tag
/// itself (an annotated tag is its tag object, not the commit it points
/// at, so it matches what `resolve_tag` pushes). `None` when git cannot
/// name it.
fn judged_head(tag: Option<&str>) -> Option<String> {
    match tag {
        Some(name) => {
            let dst = format!("refs/tags/{name}");
            crate::git::stdout(&["rev-parse", "--verify", "-q", &dst])
        }
        None => crate::git::stdout(&["rev-parse", "HEAD"]),
    }
    .filter(|sha| !sha.is_empty())
}

/// The receipt a land has until its worker takes it over: what the launcher
/// knows without resolving anything.
fn skeleton(options: &Options) -> Report {
    let mut report = Report::new(Status::Refused);
    match &options.tag {
        Some(name) => {
            report.dst = format!("refs/tags/{name}");
            report.branch = report.dst.clone();
        }
        None => {
            if let Some(branch) =
                crate::git::stdout(&["symbolic-ref", "--quiet", "--short", "HEAD"])
            {
                report.dst = format!("refs/heads/{branch}");
                report.branch = branch;
            }
        }
    }
    report
}

/// A launch that does not start a worker: the reason on stderr, and under
/// `--json` the refused document on stdout, as every other land prints one.
fn refused_launch(options: &Options, why: &str) -> i32 {
    eprintln!("{BIN}: land: {why}");
    finish(&Report::new(Status::Refused), options.json)
}

/// `land --detach`: judge, record, start the worker, print where to wait.
pub(crate) fn launch(options: &Options) -> i32 {
    let Some(dir) = receipt_dir() else {
        return refused_launch(options, "could not find the git directory");
    };
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return refused_launch(options, &format!("could not create {}: {e}", dir.display()));
    }
    // The check for a live worker, the receipt and the spawn are one step:
    // two launches that pass the check together would both start.
    let launch_lock = match std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("land.lock"))
    {
        Ok(file) => file,
        Err(e) => return refused_launch(options, &format!("could not open the launch lock: {e}")),
    };
    if !crate::fdlock::exclusive_within(&launch_lock, LAUNCH_LOCK_BUDGET) {
        return refused_launch(options, "another launch is in progress; try again");
    }
    if let Some(live) = live_receipt(&dir) {
        let why = format!(
            "a detached land is already running: {}\n    {}",
            live.display(),
            wait_command(&live)
        );
        return refused_launch(options, &why);
    }
    crate::land::prune_receipts(&dir);

    let Some(judged) = judged_head(options.tag.as_deref()) else {
        let what = options
            .tag
            .as_deref()
            .map_or_else(|| "HEAD".to_string(), |name| format!("the tag {name}"));
        return refused_launch(
            options,
            &format!("no commit to judge: git cannot resolve {what}"),
        );
    };
    if options.tag.is_none() {
        if let Some(refused) = crate::land::behind_at_launch(options.progress()) {
            return finish(&refused, options.json);
        }
    }
    let started = now_nanos();
    let receipt = dir.join(format!("{started}-{}.json", std::process::id()));
    let log = receipt.with_extension("log");
    let lock = match std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path(&receipt))
    {
        Ok(file) => file,
        Err(e) => return refused_launch(options, &format!("could not open the receipt lock: {e}")),
    };
    if !crate::fdlock::try_exclusive(&lock) {
        return refused_launch(options, "the receipt lock is already held");
    }
    let report = skeleton(options);
    let meta = Meta {
        judged: judged.clone(),
        log: log.to_string_lossy().into_owned(),
        worker_pid: None,
        flags: options.rerun_flags(),
    };
    let body = receipt_body(&report, "running", None, (started, None), Some(&meta));
    if let Err(e) = write_atomic(&receipt, &body) {
        return refused_launch(
            options,
            &format!("could not write the receipt {}: {e}", receipt.display()),
        );
    }

    let fd = std::os::unix::io::AsRawFd::as_raw_fd(&lock);
    let mut worker_args: Vec<String> = vec![
        "land".into(),
        "--worker".into(),
        "--receipt".into(),
        receipt.to_string_lossy().into_owned(),
        "--lock-fd".into(),
        fd.to_string(),
    ];
    worker_args.extend(options.rerun_flags());
    let worker_args: Vec<&str> = worker_args.iter().map(String::as_str).collect();
    if let Err(e) = crate::rehearsal::spawn_amont(&worker_args, &log, Some(fd)) {
        let mut failed = report;
        failed.status = Status::Refused;
        let body = receipt_body(
            &failed,
            failed.status.as_str(),
            Some(failed.status.code()),
            (started, Some(now_nanos())),
            Some(&meta),
        );
        if let Err(write_error) = write_atomic(&receipt, &body) {
            eprintln!("{BIN}: land: could not finalize the receipt: {write_error}");
        }
        return refused_launch(options, &format!("could not start the worker: {e}"));
    }
    drop(launch_lock);

    let wait = wait_command(&receipt);
    if options.json {
        println!(
            "{}",
            crate::json::object(&[
                crate::json::string_field("status", "detached"),
                crate::json::string_field("receipt", &receipt.to_string_lossy()),
                crate::json::string_field("log", &meta.log),
                crate::json::string_field("wait", &wait),
            ])
        );
    } else {
        println!("{wait}");
    }
    eprintln!("detached {} {}", short(&judged), shown_ref(&report));
    eprintln!("not landed yet: wait on the receipt");
    0
}

/// A `running` receipt of this worktree whose worker is alive.
fn live_receipt(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    entries.flatten().map(|e| e.path()).find(|path| {
        path.extension().is_some_and(|e| e == "json")
            && read_view(path).is_some_and(|view| view.status == "running")
            && lock_held(path)
    })
}

/// The receipt's last writer: the worker, once, or the signal watcher.
struct Finalizer {
    path: PathBuf,
    started: i64,
    meta: Meta,
    skeleton: Report,
    /// Held for the whole final write: a signal that arrives during it waits
    /// for the rename, so the process never exits with the receipt half done.
    done: Mutex<bool>,
}

impl Finalizer {
    /// Writes the final receipt once. Returns whether this call wrote it:
    /// `false` when an earlier call already finalized the receipt.
    fn write(&self, report: &Report) -> bool {
        let mut done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        if *done {
            return false;
        }
        *done = true;
        let mut report = report.clone();
        if report.branch.is_empty() && report.dst.is_empty() {
            report.branch = self.skeleton.branch.clone();
            report.dst = self.skeleton.dst.clone();
        }
        let body = receipt_body(
            &report,
            report.status.as_str(),
            Some(report.status.code()),
            (self.started, Some(now_nanos())),
            Some(&self.meta),
        );
        if let Err(e) = write_atomic(&self.path, &body) {
            eprintln!(
                "{BIN}: land: could not write the receipt {}: {e}",
                self.path.display()
            );
        }
        true
    }
}

static SIGNAL_PIPE_WRITE: AtomicI32 = AtomicI32::new(-1);
static PENDING_SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(sig: i32) {
    // Stores and one write: the watcher thread does the rest.
    PENDING_SIGNAL.store(sig, Ordering::SeqCst);
    let fd = SIGNAL_PIPE_WRITE.load(Ordering::SeqCst);
    if fd >= 0 {
        let byte = 1u8;
        // SAFETY: write(2) of one byte is async-signal-safe.
        unsafe {
            libc_write(fd, &byte as *const u8, 1);
        }
    }
}

/// On SIGTERM, SIGINT or SIGHUP: finalize `interrupted`, stop the worker's
/// children, exit 128+n.
fn finalize_on_signals(fin: Arc<Finalizer>) {
    let mut fds = [0i32; 2];
    // SAFETY: pipe(2) fills two descriptors.
    if unsafe { libc_pipe(fds.as_mut_ptr()) } != 0 {
        eprintln!("{BIN}: land: no signal pipe; a signal will not finalize the receipt");
        return;
    }
    // Nothing the worker starts inherits the pipe.
    for fd in fds {
        if !crate::fdlock::set_cloexec(fd) {
            eprintln!("{BIN}: land: could not set close-on-exec on the signal pipe");
        }
    }
    SIGNAL_PIPE_WRITE.store(fds[1], Ordering::SeqCst);
    let read_fd = fds[0];
    std::thread::spawn(move || {
        let mut byte = 0u8;
        loop {
            // SAFETY: read(2) into one owned byte.
            let n = unsafe { libc_read(read_fd, &mut byte as *mut u8, 1) };
            if n > 0 {
                break;
            }
            if n == 0 {
                return;
            }
            // -1: interrupted by a signal; read again.
        }
        let sig = PENDING_SIGNAL.load(Ordering::SeqCst);
        let mut report = fin.skeleton.clone();
        report.status = Status::Interrupted(sig);
        if !fin.write(&report) {
            // The land had already finalized its receipt: the signal came
            // after the result, so it changes neither the receipt nor the
            // exit code. The main thread finishes as usual.
            return;
        }
        // A push may already have left: the remote state is unknown.
        if fin.skeleton.dst.is_empty() {
            eprintln!("{BIN}: land: interrupted by signal {sig}; the remote state is unknown");
        } else {
            eprintln!(
                "{BIN}: land: interrupted by signal {sig}; the remote state is unknown: check git ls-remote <remote> {}",
                fin.skeleton.dst
            );
        }
        crate::fdlock::kill_group(std::process::id() as i32, SIGTERM);
        std::process::exit(128 + sig);
    });
    // SAFETY: `on_signal` only stores and writes.
    unsafe {
        for sig in [SIGHUP, SIGINT, SIGTERM] {
            libc_signal(sig, on_signal as *const () as usize);
        }
    }
}

/// The hidden `land --worker`: take the receipt, land the judged sha, finalize.
pub(crate) fn worker(options: &Options) -> i32 {
    // The parser refuses `--worker` without both (usage, exit 2); no
    // receipt path is known here to finalize.
    let (Some(receipt), Some(lock_fd)) = (&options.receipt, options.lock_fd) else {
        return 2;
    };
    let path = PathBuf::from(receipt);
    // First: nothing this worker starts may hold the lock after it dies. A
    // descriptor at 0-2 is stdio, never the lock; refuse rather than take it.
    if lock_fd <= 2 || !crate::fdlock::set_cloexec(lock_fd) {
        eprintln!("{BIN}: land: the lock descriptor {lock_fd} is not usable");
        return finalize_refused(&path, read_view(&path).as_ref());
    }
    // SAFETY: the launcher passed this descriptor (checked above to be no
    // stdio descriptor), an open lock file nothing else in this process owns.
    let _lock = unsafe { File::from_raw_fd(lock_fd) };
    let Some(view) = read_view(&path) else {
        eprintln!("{BIN}: land: cannot read the receipt {receipt}");
        return finalize_refused(&path, None);
    };
    let mut skeleton = Report::new(Status::Refused);
    skeleton.branch = view.branch.clone();
    skeleton.dst = view.dst.clone();
    let meta = Meta {
        judged: view.judged.clone(),
        log: view.log.clone(),
        worker_pid: Some(std::process::id()),
        flags: view.flags.clone(),
    };
    let body = receipt_body(
        &skeleton,
        "running",
        None,
        (view.started, None),
        Some(&meta),
    );
    if let Err(e) = write_atomic(&path, &body) {
        // Nothing may be pushed that the receipt cannot record.
        eprintln!(
            "{BIN}: land: could not take over the receipt {receipt}: {e}; nothing was pushed"
        );
        return finalize_refused(&path, Some(&view));
    }
    let fin = Arc::new(Finalizer {
        path,
        started: view.started,
        meta,
        skeleton,
        done: Mutex::new(false),
    });
    finalize_on_signals(Arc::clone(&fin));

    let report = match &options.tag {
        Some(name) => crate::land::land_tag(name, Some(&view.judged)),
        None => crate::land::land(options.mode(), Some(&view.judged), options.progress()),
    };
    let _ = fin.write(&report); // the signal watcher may have finalized it first; either way it is final
    finish(&report, options.json)
}

/// A worker that cannot take its receipt over still finalizes it, so no
/// `--wait` reads a dead `running` receipt. What the launcher recorded (the
/// ref, the judged sha, the log, the flags) is kept when it can be read.
fn finalize_refused(path: &Path, view: Option<&View>) -> i32 {
    let mut report = Report::new(Status::Refused);
    let now = now_nanos();
    let meta = view.map(|v| {
        report.branch = v.branch.clone();
        report.dst = v.dst.clone();
        Meta {
            judged: v.judged.clone(),
            log: v.log.clone(),
            worker_pid: Some(std::process::id()),
            flags: v.flags.clone(),
        }
    });
    let started = view.map_or(now, |v| v.started);
    let body = receipt_body(
        &report,
        report.status.as_str(),
        Some(report.status.code()),
        (started, Some(now)),
        meta.as_ref(),
    );
    if let Err(e) = write_atomic(path, &body) {
        eprintln!(
            "{BIN}: land: could not finalize the receipt {}: {e}",
            path.display()
        );
    }
    report.status.code()
}

/// Stdout and stderr lines of `wait`, without the panic of `println!` on a
/// closed pipe: the handlers ignore SIGPIPE, so a caller that closes early
/// (`| head -1`) gets an EPIPE error, and the exit code must stay the verdict.
/// Only a closed pipe is expected to fail here, and the verdict is the exit
/// code either way; any other write error has nowhere better to go.
macro_rules! say {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}
macro_rules! warn {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

/// What one read of the receipt showed.
enum Seen {
    /// The worker finalized the receipt.
    Finished(View),
    Running,
    /// `running`, and no worker holds the lock.
    Died(View),
    Unreadable,
}

/// How [`follow`] ended.
enum Ended {
    Finished(View),
    Died(View),
    /// The cap ran out with the worker still running.
    Pending,
    /// SIGINT or SIGTERM, by number.
    Signal(i32),
    /// Five reads in a row failed, or the last read before the cap did.
    Unreadable,
}

/// A good read resets the count; five failed reads in a row end the wait.
const MAX_FAILED_READS: u32 = 5;
const FIRST_INTERVAL: Duration = Duration::from_secs(5);
const MAX_INTERVAL: Duration = Duration::from_secs(30);

/// The poll loop of ADR-0114: the first read is immediate, then 5 s growing by
/// 1.5 to 30 s, each interval jittered by 20 %, the last sleep cut to the time
/// left. `now` is the time since the wait began; the died-worker check runs
/// before the cap check, so a dead worker at the deadline is exit 1, not 75.
fn follow(
    cap: Duration,
    mut read: impl FnMut() -> Seen,
    now: impl Fn() -> Duration,
    mut pause: impl FnMut(Duration),
    signal: impl Fn() -> Option<i32>,
    mut jitter: impl FnMut() -> f64,
) -> (Ended, u32) {
    let mut interval = FIRST_INTERVAL;
    let (mut polls, mut failed) = (0u32, 0u32);
    loop {
        if let Some(n) = signal() {
            return (Ended::Signal(n), polls);
        }
        polls += 1;
        match read() {
            Seen::Finished(view) => return (Ended::Finished(view), polls),
            Seen::Died(view) => return (Ended::Died(view), polls),
            Seen::Unreadable => {
                failed += 1;
                if failed >= MAX_FAILED_READS {
                    return (Ended::Unreadable, polls);
                }
            }
            Seen::Running => failed = 0,
        }
        let elapsed = now();
        if elapsed >= cap {
            // The last read failed: nothing says the worker is still running.
            if failed > 0 {
                return (Ended::Unreadable, polls);
            }
            return (Ended::Pending, polls);
        }
        pause(crate::ship_run::jittered(interval, jitter()).min(cap - elapsed));
        interval = interval.mul_f64(1.5).min(MAX_INTERVAL);
    }
}

fn look(path: &Path) -> Seen {
    let Some(view) = read_view(path) else {
        return Seen::Unreadable;
    };
    if view.status != "running" {
        return Seen::Finished(view);
    }
    if lock_held(path) {
        return Seen::Running;
    }
    // The worker may have finalized between the read and the lock.
    match read_view(path) {
        Some(again) if again.status == "running" => Seen::Died(again),
        Some(again) => Seen::Finished(again),
        None => Seen::Unreadable,
    }
}

/// `greengate land --wait '<receipt>'`, with `--max-wait N` when the cap is
/// not the default: the line printed when the wait stops short.
fn wait_rerun(receipt: &str, cap_s: u64) -> String {
    let mut line = format!("{BIN} land --wait {}", quoted(receipt));
    if cap_s != crate::ship_run::DEFAULT_WAIT_SECONDS {
        line.push_str(&format!(" --max-wait {cap_s}"));
    }
    line
}

/// The `state` of the `--json` object.
#[derive(Clone, Copy)]
enum State {
    Ok,
    Error,
    Pending,
    Stopped,
}

impl State {
    fn as_str(self) -> &'static str {
        match self {
            State::Ok => "ok",
            State::Error => "error",
            State::Pending => "pending",
            State::Stopped => "stopped",
        }
    }

    /// The wait ended before the land: the `rerun:` line is printed.
    fn stops(self) -> bool {
        match self {
            State::Pending | State::Stopped => true,
            State::Ok | State::Error => false,
        }
    }
}

/// What the `--json` object of ADR-0114 section 4 says; `detail` is the
/// verb's own, already-escaped members.
struct Object<'a> {
    receipt: &'a str,
    state: State,
    exit: i32,
    elapsed_s: u64,
    cap_s: u64,
    polls: u32,
    detail: &'a str,
    rerun: Option<&'a str>,
}

fn json_object(report: &Object) -> String {
    use crate::json::escape;
    let rerun = report
        .rerun
        .map_or(String::new(), |r| format!(",\"rerun\":\"{}\"", escape(r)));
    format!(
        "{{\"verb\":\"greengate land --wait\",\"target\":\"{}\",\"state\":\"{}\",\"exit\":{},\"elapsed_s\":{},\"cap_s\":{},\"polls\":{},\"detail\":{{{}}}{rerun}}}",
        escape(report.receipt),
        report.state.as_str(),
        report.exit,
        report.elapsed_s,
        report.cap_s,
        report.polls,
        report.detail
    )
}

/// A usage error of `--wait` once `--json` was parsed: the object too.
pub(crate) fn usage_json(receipt: &str, cap_s: u64, why: &str) -> String {
    json_object(&Object {
        receipt,
        state: State::Error,
        exit: 2,
        elapsed_s: 0,
        cap_s,
        polls: 0,
        detail: &format!("\"why\":\"{}\"", crate::json::escape(why)),
        rerun: None,
    })
}

/// Sleeps `how_long` (nominal time, shortened by the test clock), in slices,
/// and returns early on SIGINT or SIGTERM: a plain sleep would run out its
/// 30 s first.
fn sliced_pause(how_long: Duration) {
    let end = std::time::Instant::now() + crate::clock::scaled(how_long);
    while crate::ship_run::RECEIVED_SIGNAL.load(Ordering::SeqCst) == 0 {
        let left = end.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(crate::ship_run::SIGNAL_SLICE));
    }
}

/// `land --wait <receipt> [--max-wait SECONDS] [--json]`. It keeps the land's
/// own exits (0, 1, 3, 4, 5, 2) and adds 75 when the cap ends with the worker
/// still running, and 130 and 143 when a signal stops the waiting (the worker
/// is its own process and goes on).
pub(crate) fn wait(receipt: &str, cap_s: u64, output: WaitOutput) -> i32 {
    let json = output == WaitOutput::Json;
    // First: a signal before the handlers exist would end the process with
    // no stop line and no `rerun:`.
    crate::ship_run::install_signal_handlers();
    let path = Path::new(receipt);
    let Some(first) = read_view(path) else {
        let why = format!("no readable receipt at {receipt}");
        warn!("{BIN}: land: {why}");
        if json {
            say!("{}", usage_json(receipt, cap_s, &why));
        }
        return 2;
    };
    warn!("waiting on {receipt} (log: {})", first.log);
    let began = std::time::Instant::now();
    // The cap is nominal seconds; a test clock shortens each by one factor.
    let unit = crate::clock::scaled(Duration::from_secs(1)).as_secs_f64();
    let nominal = move || began.elapsed().div_f64(unit.max(f64::EPSILON));
    let (ended, polls) = follow(
        Duration::from_secs(cap_s),
        || look(path),
        nominal,
        sliced_pause,
        || match crate::ship_run::RECEIVED_SIGNAL.load(Ordering::SeqCst) {
            0 => None,
            n => Some(n),
        },
        || {
            // Not random, only spread: macOS clocks tick in microseconds, so
            // the sub-microsecond digits are always 0; the microseconds and
            // the pid keep two waits started together apart.
            let micros = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.subsec_micros());
            f64::from((micros ^ std::process::id().wrapping_mul(2_654_435_761)) % 1000) / 1000.0
        },
    );
    let elapsed_s = nominal().as_secs();
    let rerun = wait_rerun(receipt, cap_s);
    let (state, exit, detail) = match ended {
        Ended::Finished(view) => {
            let shown = if view.branch.is_empty() {
                view.dst.strip_prefix("refs/tags/").unwrap_or(&view.dst)
            } else {
                &view.branch
            };
            let verdict =
                verdict_word(&view.status, &view.remote_before, &view.remote_after, shown);
            let exit = view.exit.unwrap_or_else(|| code_of_word(&view.status));
            if !json {
                say!("{verdict}");
            }
            // As a foreground land ends: where to answer, and the land to
            // run again, the tag included. Talk, so stderr.
            if view.status == Status::AnswerNeeded.as_str() {
                warn!(
                    "{}",
                    crate::land::answer_line(&crate::land::again_for(&view.dst))
                );
            }
            let detail = format!(
                "\"status\":\"{}\",\"verdict\":\"{}\",\"log\":\"{}\"",
                crate::json::escape(&view.status),
                crate::json::escape(&verdict),
                crate::json::escape(&view.log)
            );
            let state = if exit == 0 { State::Ok } else { State::Error };
            (state, exit, detail)
        }
        Ended::Died(view) => {
            let detail = format!(
                "\"status\":\"running\",\"why\":\"worker died\",\"log\":\"{}\"",
                crate::json::escape(&view.log)
            );
            let exit = died(&view, output);
            (State::Error, exit, detail)
        }
        Ended::Unreadable => {
            warn!("{BIN}: land: the receipt {receipt} is gone or unreadable");
            (
                State::Error,
                2,
                "\"why\":\"receipt unreadable\"".to_string(),
            )
        }
        Ended::Pending => {
            warn!("still running after {cap_s} s: the land goes on without this wait");
            (State::Pending, 75, "\"status\":\"running\"".to_string())
        }
        Ended::Signal(n) => {
            warn!("stopped waiting (signal {n}): the land goes on without this wait");
            (
                State::Stopped,
                128 + n,
                "\"status\":\"running\"".to_string(),
            )
        }
    };
    let stops = state.stops();
    if json {
        let rerun_field = stops.then_some(rerun.as_str());
        say!(
            "{}",
            json_object(&Object {
                receipt,
                state,
                exit,
                elapsed_s,
                cap_s,
                polls,
                detail: &detail,
                rerun: rerun_field,
            })
        );
    }
    if stops {
        // Last on stderr, and nothing after it.
        warn!("rerun: {rerun}");
    }
    exit
}

/// A worker that died without finalizing: exit 1, and the lines that say how
/// to land again. Stdout, except under `--json`, which keeps it for the object.
fn died(view: &View, output: WaitOutput) -> i32 {
    let pid = view
        .worker_pid
        .map_or_else(|| "unknown".to_string(), |p| p.to_string());
    let flags: Vec<String> = view.flags.iter().map(|f| shell_word(f)).collect();
    let lines = [
        format!("worker {pid} died"),
        format!("  log: {}", quoted(&view.log)),
        format!("  rerun: {BIN} land --detach {}", flags.join(" ")),
    ];
    for line in lines {
        match output {
            WaitOutput::Json => warn!("{line}"),
            WaitOutput::Text => say!("{line}"),
        }
    }
    WORKER_DIED
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    fn view(status: &str) -> View {
        View {
            status: status.to_string(),
            exit: None,
            branch: String::new(),
            dst: String::new(),
            remote_before: String::new(),
            remote_after: String::new(),
            started: 0,
            judged: String::new(),
            log: String::new(),
            worker_pid: None,
            flags: vec![],
        }
    }

    /// Runs `follow` on a fake clock that only `pause` advances, returning how
    /// it ended, the polls, and every pause it asked for.
    fn run(
        cap: u64,
        seen: Vec<Seen>,
        signal_after: Option<(u32, i32)>,
    ) -> (Ended, u32, Vec<Duration>) {
        run_jittered(cap, seen, signal_after, 0.5)
    }

    /// [`run`] with every jitter draw fixed at `draw` (0.5 is no jitter).
    fn run_jittered(
        cap: u64,
        mut seen: Vec<Seen>,
        signal_after: Option<(u32, i32)>,
        draw: f64,
    ) -> (Ended, u32, Vec<Duration>) {
        seen.reverse();
        let clock = Cell::new(Duration::ZERO);
        let pauses = RefCell::new(vec![]);
        let reads = Cell::new(0u32);
        let (ended, polls) = follow(
            Duration::from_secs(cap),
            || {
                reads.set(reads.get() + 1);
                seen.pop().unwrap_or(Seen::Running)
            },
            || clock.get(),
            |d| {
                pauses.borrow_mut().push(d);
                clock.set(clock.get() + d);
            },
            || {
                signal_after
                    .filter(|(n, _)| reads.get() >= *n)
                    .map(|(_, s)| s)
            },
            || draw,
        );
        (ended, polls, pauses.into_inner())
    }

    #[test]
    fn each_interval_is_jittered_by_twenty_percent() {
        for (draw, first, second) in [(0.0, 4.0, 6.0), (1.0, 6.0, 9.0)] {
            let (_, _, pauses) = run_jittered(570, vec![], None, draw);
            let secs: Vec<f64> = pauses.iter().map(Duration::as_secs_f64).collect();
            assert_eq!(&secs[..2], &[first, second], "draw {draw}");
        }
    }

    #[test]
    fn the_cap_ends_a_running_worker_pending_and_zero_reads_once() {
        let (ended, polls, pauses) = run(0, vec![], None);
        assert!(matches!(ended, Ended::Pending));
        assert_eq!((polls, pauses.len()), (1, 0));
        let (ended, _, pauses) = run(20, vec![], None);
        assert!(matches!(ended, Ended::Pending));
        // 5, 7.5, then the last sleep is cut to the 7.5 s left.
        let secs: Vec<f64> = pauses.iter().map(Duration::as_secs_f64).collect();
        assert_eq!(secs, vec![5.0, 7.5, 7.5]);
    }

    #[test]
    fn the_interval_grows_by_half_to_thirty() {
        let (_, _, pauses) = run(570, vec![], None);
        let secs: Vec<f64> = pauses.iter().map(Duration::as_secs_f64).collect();
        assert_eq!(&secs[..6], &[5.0, 7.5, 11.25, 16.875, 25.3125, 30.0]);
        assert!(secs[6..secs.len() - 1].iter().all(|s| *s == 30.0));
    }

    #[test]
    fn a_finished_receipt_ends_the_wait_before_the_cap() {
        let (ended, polls, _) = run(0, vec![Seen::Finished(view("landed"))], None);
        assert!(matches!(ended, Ended::Finished(_)));
        assert_eq!(polls, 1);
    }

    #[test]
    fn a_dead_worker_at_the_deadline_is_a_death_not_pending() {
        let (ended, _, _) = run(0, vec![Seen::Died(view("running"))], None);
        assert!(matches!(ended, Ended::Died(_)));
    }

    #[test]
    fn five_failed_reads_in_a_row_end_the_wait_and_a_good_read_resets() {
        let bad = || Seen::Unreadable;
        let (ended, polls, _) = run(570, vec![bad(), bad(), bad(), bad(), bad()], None);
        assert!(matches!(ended, Ended::Unreadable));
        assert_eq!(polls, 5);
        let (ended, _, _) = run(
            570,
            vec![
                bad(),
                bad(),
                bad(),
                bad(),
                Seen::Running,
                bad(),
                bad(),
                bad(),
                bad(),
            ],
            None,
        );
        assert!(matches!(ended, Ended::Pending), "the count was reset");
        let (ended, _, _) = run(0, vec![Seen::Unreadable], None);
        assert!(
            matches!(ended, Ended::Unreadable),
            "a failed read at the cap is not pending"
        );
    }

    #[test]
    fn a_signal_stops_the_waiting() {
        let (ended, _, _) = run(570, vec![], Some((2, 15)));
        assert!(matches!(ended, Ended::Signal(15)));
    }

    #[test]
    fn the_rerun_line_is_the_wait_with_its_cap_when_not_the_default() {
        assert_eq!(
            wait_rerun("/t/r 1.json", 540),
            format!("{BIN} land --wait '/t/r 1.json'")
        );
        assert_eq!(
            wait_rerun("/t/r", 60),
            format!("{BIN} land --wait '/t/r' --max-wait 60")
        );
    }

    #[test]
    fn the_json_object_has_the_contract_keys() {
        let mut object = Object {
            receipt: "/t/r",
            state: State::Pending,
            exit: 75,
            elapsed_s: 540,
            cap_s: 540,
            polls: 31,
            detail: "\"status\":\"running\"",
            rerun: Some("x y"),
        };
        let line = json_object(&object);
        assert_eq!(
            line,
            "{\"verb\":\"greengate land --wait\",\"target\":\"/t/r\",\"state\":\"pending\",\"exit\":75,\"elapsed_s\":540,\"cap_s\":540,\"polls\":31,\"detail\":{\"status\":\"running\"},\"rerun\":\"x y\"}"
        );
        object.rerun = None;
        assert!(!json_object(&object).contains("rerun"));
    }

    /// `land --wait` exits with the code of the receipt's word; a word this
    /// version does not know stays a refusal.
    #[test]
    fn a_receipt_word_maps_to_its_exit_code() {
        assert_eq!(super::code_of_word("answer-needed"), 5);
        assert_eq!(super::code_of_word("not-observed"), 4);
        assert_eq!(super::code_of_word("a-word-from-later"), 1);
    }
}
