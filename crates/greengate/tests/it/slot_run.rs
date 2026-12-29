//! `amont slot run` and `amont slots` (ADR-0014): any command queues for a
//! host slot, and the queue says who holds it.
//!
//! Unpinned, like `busy_defers.rs`: `.cargo/config.toml` turns slots off for
//! the test process. Each test turns them on again, removes any held marker,
//! and uses a slot directory of its own with one fixed slot, so no load test
//! or ramp is involved.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn slot_dir(tag: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "greengate-slotrun-{}-{tag}-{seq}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

fn amont(slots: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_greengate"));
    crate::common::sandbox_env(&mut cmd);
    configure(&mut cmd, slots);
    cmd.args(args);
    cmd
}

/// The environment every run here shares, for the binary and for a `sh`
/// parent that starts it (each is sandboxed by its caller).
///
/// The child also gets SIGHUP and SIGINT at their default. `nohup` ignores the
/// first and a background job of a non-interactive shell the second, both are
/// inherited, and `slot run` honours both (no parent watch, no SIGINT stop), so
/// without this the launcher of `cargo test` changes what the tests see (f86).
fn configure(cmd: &mut Command, slots: &Path) {
    default_signals(cmd);
    cmd.current_dir(crate::common::sandbox().join("cwd"))
        .env_remove("GREENHARNESS_HOST_SLOT")
        // A run under `slot run --detach` must not make each test a detached
        // worker, whatever the launcher's environment holds (f95).
        .env_remove("GREENGATE_SLOT_DETACHED")
        .env("GREENHARNESS_SLOT_DIR", slots)
        .env("GREENGATE_HOST_SLOTS", "1")
        // Pinned so every width and cap here is the same on any host.
        .env("GREENGATE_HOST_CORES", cores().to_string());
}

/// Put SIGHUP and SIGINT back to their default in the child, whatever this
/// process inherited. A test that wants one ignored says `trap ''` in its own
/// `sh`, which runs after. `sh` ignores SIGINT again for a `&` job (POSIX XCU
/// 2.11), so no test may send SIGINT to a run started by [`start_parent_with`].
fn default_signals(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }
    const SIGHUP: i32 = 1;
    const SIGINT: i32 = 2;
    const SIG_DFL: usize = 0;
    const SIG_ERR: usize = usize::MAX;
    // SAFETY: between fork and exec the closure only calls `signal`, which is
    // async-signal-safe, and reads `errno`; it allocates nothing.
    unsafe {
        cmd.pre_exec(|| {
            for sig in [SIGHUP, SIGINT] {
                if signal(sig, SIG_DFL) == SIG_ERR {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
}

fn spawn(slots: &Path, args: &[&str]) -> Child {
    amont(slots, args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn amont")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `slots --json` carries the core count and a stable token for its source.
#[test]
fn slots_json_names_the_cores_and_their_source() {
    let slots = slot_dir("json-cores");
    let out = amont(&slots, &["slots", "--json"])
        .output()
        .expect("amont slots --json");
    let json = String::from_utf8_lossy(&out.stdout);
    assert!(
        json.contains("\"cores\":8,\"cores_source\":\"env\""),
        "{json}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// A survey taken while the admission lock is busy says it is incomplete,
/// in the human output and in `--json` (f51); a free lock says complete.
#[test]
fn a_survey_with_the_admission_lock_busy_says_it_is_incomplete() {
    use std::io::{BufRead, BufReader};
    let slots = slot_dir("busy-incomplete");
    let free = amont(&slots, &["slots", "--json"]).output().expect("slots");
    assert!(
        String::from_utf8_lossy(&free.stdout).contains("\"complete\":true"),
        "{}",
        text(&free)
    );
    // Hold the admission lock from another process (flock, as the slots do).
    struct Kill(std::process::Child);
    impl Drop for Kill {
        fn drop(&mut self) {
            let _ = self.0.kill(); // best-effort: the child may already have exited
            let _ = self.0.wait(); // best-effort: reaps the child; a drop reports nothing
        }
    }
    let mut holder = Command::new("perl")
        .args([
            "-e",
            "use Fcntl qw(:flock); open(F, '>>', $ARGV[0]) or die; flock(F, LOCK_EX|LOCK_NB) or die; $|=1; print \"held\\n\"; sleep 60;",
        ])
        .arg(slots.join("admission"))
        .stdout(Stdio::piped())
        .spawn()
        .map(Kill)
        .expect("spawn perl");
    let mut line = String::new();
    BufReader::new(holder.0.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line.trim(), "held");
    let json = amont(&slots, &["slots", "--json"]).output().expect("slots");
    let human = amont(&slots, &["slots"]).output().expect("slots");
    drop(holder);
    assert!(
        String::from_utf8_lossy(&json.stdout).contains("\"complete\":false"),
        "{}",
        text(&json)
    );
    assert_eq!(
        String::from_utf8_lossy(&human.stdout).lines().nth(1),
        Some("incomplete: admission lock busy; unrecorded holds not counted; retry shortly"),
        "{}",
        text(&human)
    );
    let again = amont(&slots, &["slots", "--json"]).output().expect("slots");
    assert!(
        String::from_utf8_lossy(&again.stdout).contains("\"complete\":true"),
        "{}",
        text(&again)
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// With host slots off there is nothing to probe: the survey is complete.
#[test]
fn a_survey_with_host_slots_off_says_complete() {
    let slots = slot_dir("off-complete");
    let out = amont(&slots, &["slots", "--json"])
        .env("GREENGATE_HOST_SLOTS", "0")
        .output()
        .expect("slots");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("\"complete\":true"),
        "{}",
        text(&out)
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: a scratch dir
}

/// Wait until `amont slots --json` shows `waiters` waiters, so the next one queues
/// behind them in ticket order, never by a guessed sleep.
fn until_waiting(slots: &Path, waiters: usize) {
    let deadline = Instant::now() + Duration::from_secs(30);
    let want = format!("\"waiting\":{waiters}");
    loop {
        let out = amont(slots, &["slots", "--json"])
            .output()
            .expect("amont slots");
        let json = String::from_utf8_lossy(&out.stdout).into_owned();
        if json.contains(&want) {
            return;
        }
        assert!(Instant::now() < deadline, "no {waiters} waiting: {json}");
        std::thread::yield_now();
    }
}

/// Wait until `amont slots --json` shows a holder, so a test never races the
/// first wrapper's admission with a sleep.
fn until_held(slots: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let out = amont(slots, &["slots", "--json"])
            .output()
            .expect("amont slots");
        let json = String::from_utf8_lossy(&out.stdout).into_owned();
        if json.contains("\"held\":1") {
            return json;
        }
        assert!(Instant::now() < deadline, "no holder appeared: {json}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// One slot, two wrapped commands: the second waits, says whom it waits
/// behind, and runs after the first; each exit status passes through.
#[test]
fn a_second_command_queues_behind_the_first_and_names_it() {
    let slots = slot_dir("queue");
    let first = spawn(
        &slots,
        &["slot", "run", "--", "sh", "-c", "sleep 3; exit 3"],
    );
    let json = until_held(&slots);
    assert!(json.contains("\"tool\":\"greengate slot run\""), "{json}");
    assert!(json.contains("sleep 3"), "{json}");
    let second = amont(
        &slots,
        &["slot", "run", "--", "sh", "-c", "echo second-ran"],
    )
    .output()
    .expect("second");
    let out = text(&second);
    assert_eq!(second.status.code(), Some(0), "{out}");
    assert!(
        out.contains("queued behind greengate slot run: sh -c sleep 3"),
        "{out}"
    );
    assert!(out.contains("second-ran"), "{out}");
    let first = first.wait_with_output().expect("first");
    assert_eq!(first.status.code(), Some(3), "{}", text(&first));
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert_eq!(
        waits.matches("\"outcome\":\"admitted\"").count(),
        2,
        "{waits}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A wait past `--wait` exits 75 and runs nothing (ADR-0022), and its
/// journal row says the ceiling ended it.
#[test]
fn a_timed_out_wait_exits_75_without_running_anything() {
    let slots = slot_dir("timeout");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "4"]);
    until_held(&slots);
    let marker = slots.join("ran");
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--wait",
            "1",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
    )
    .output()
    .expect("timed out");
    assert_eq!(out.status.code(), Some(75), "{}", text(&out));
    assert!(!marker.exists(), "nothing may run on a timeout");
    assert!(
        text(&out).contains("no host slot within --wait 1s"),
        "{}",
        text(&out)
    );
    assert!(
        text(&out).contains("or detached: greengate slot run --detach -- <cmd>"),
        "{}",
        text(&out)
    );
    // The last stderr line is the command to run again, as it was run.
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    let last = err.lines().last().unwrap_or_default().to_string();
    assert_eq!(
        last,
        format!(
            "rerun: greengate slot run --wait 1 -- touch {}",
            marker.display()
        ),
        "{err}"
    );
    assert!(out.stdout.is_empty(), "no --json, no stdout");
    assert!(
        text(&out).contains("pass --now to skip the queue"),
        "{}",
        text(&out)
    );
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(
        waits.contains("\"outcome\":\"timeout\",\"end\":\"ceiling\""),
        "{waits}"
    );
    let _ = holder.wait(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A full line does not end a wait early (ADR-0022, amended 2026-11-28): with
/// the stall seam set to 2 s the waiter still waits for its `--max-wait`,
/// exits 75 there, says so, and journals `"end":"ceiling"`.
#[test]
fn a_full_line_ends_a_wait_at_the_max_wait_never_on_a_stall() {
    let slots = slot_dir("ceiling");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "20"]);
    until_held(&slots);
    let marker = slots.join("ran");
    let started = Instant::now();
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--max-wait",
            "5",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
    )
    .env("GREENHARNESS_SLOT_STALL_S", "2")
    .output()
    .expect("waited");
    assert_eq!(out.status.code(), Some(75), "{}", text(&out));
    assert!(
        started.elapsed() >= Duration::from_secs(5),
        "it gave up before its --max-wait: {:?}",
        started.elapsed()
    );
    assert!(!marker.exists(), "nothing may run when a wait ends");
    assert!(
        text(&out).contains("no host slot within --wait 5s"),
        "{}",
        text(&out)
    );
    assert!(
        !text(&out).contains("no progress in the host slot line"),
        "{}",
        text(&out)
    );
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(waits.contains("\"end\":\"ceiling\""), "{waits}");
    assert!(!waits.contains("\"end\":\"stalled\""), "{waits}");
    let _ = holder.kill(); // best-effort: the holder is not under test
    let _ = holder.wait(); // best-effort: reap the killed holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// `--on-timeout run` is refused (ADR-0022): a wait that ends runs nothing.
/// `--now` is the up-front way to skip the queue, and it takes no value.
#[test]
fn on_timeout_run_is_refused_and_now_is_a_switch() {
    let slots = slot_dir("flags");
    let out = amont(
        &slots,
        &["slot", "run", "--on-timeout", "run", "--", "true"],
    )
    .output()
    .expect("refused");
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(
        text(&out).contains("--on-timeout was removed"),
        "{}",
        text(&out)
    );
    assert!(
        text(&out).contains("slot run --now -- <cmd>"),
        "{}",
        text(&out)
    );
    for line in text(&out).lines() {
        assert!(line.chars().count() < 80, "over 79 columns: {line}");
    }
    for bad in [&["--now=1"][..], &["--now", "--max-wait", "5"][..]] {
        let mut args = vec!["slot", "run"];
        args.extend_from_slice(bad);
        args.extend_from_slice(&["--", "true"]);
        let out = amont(&slots, &args).output().expect("usage");
        assert_eq!(out.status.code(), Some(2), "{bad:?}: {}", text(&out));
    }
    let out = amont(
        &slots,
        &["slot", "run", "--on-timeout", "exit", "--", "true"],
    )
    .output()
    .expect("deprecated");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("deprecated"), "{}", text(&out));
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// `--now` runs at once beside a holder, unqueued, and journals `now`.
#[test]
fn now_skips_the_queue_and_is_journalled() {
    let slots = slot_dir("now");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "4"]);
    until_held(&slots);
    let marker = slots.join("ran");
    let started = Instant::now();
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--now",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
    )
    .output()
    .expect("now");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(marker.exists());
    assert!(started.elapsed() < Duration::from_secs(3), "--now waited");
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(waits.contains("\"outcome\":\"now\""), "{waits}");
    let _ = holder.wait(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A wrapper under a held slot does not queue for the slot its parent holds,
/// and the wrapped command's own flags are its own.
#[test]
fn a_nested_wrapper_runs_at_once_and_flags_after_dashes_pass_through() {
    let slots = slot_dir("nested");
    // The holder's command records the marker it was given: the child below
    // carries exactly that, as a real child inherits it.
    let given = slots.join("marker");
    let record = format!(
        "printf %s \"$GREENHARNESS_HOST_SLOT\" > '{}'; sleep 3",
        given.display()
    );
    let mut holder = spawn(&slots, &["slot", "run", "--", "sh", "-c", &record]);
    until_held(&slots);
    let deadline = Instant::now() + Duration::from_secs(30);
    let marker = loop {
        let marker = std::fs::read_to_string(&given).unwrap_or_default();
        if !marker.is_empty() {
            break marker;
        }
        assert!(Instant::now() < deadline, "the holder exported no marker");
        std::thread::sleep(Duration::from_millis(20));
    };
    // The holder exports its own lease (t15 phase 2), the one its record names.
    let lease = marker.strip_prefix("held:").expect("a held:<lease> marker");
    let records: String = std::fs::read_dir(slots.join("holders"))
        .expect("holders")
        .filter_map(|e| std::fs::read_to_string(e.ok()?.path()).ok())
        .collect();
    assert!(records.contains(lease), "{marker} not in {records}");
    let started = Instant::now();
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--",
            "sh",
            "-c",
            "echo got:\"$1\" m:\"$GREENHARNESS_HOST_SLOT\"",
            "x",
            "--help",
        ],
    )
    .env("GREENHARNESS_HOST_SLOT", &marker)
    .output()
    .expect("nested");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("got:--help"), "{}", text(&out));
    // A nested wrapper passes the inherited marker through untouched.
    assert!(
        text(&out).contains(&format!("m:{marker}")),
        "{}",
        text(&out)
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "a nested wrapper queued"
    );
    let _ = holder.wait(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A bare `held` (a holder older than the lease writers) is refused (t15
/// phase 3): one refusal line naming both writers, one `marker_refused` row
/// with reason `bare`, then it queues and is admitted; no `marker_bare` row.
#[test]
fn a_bare_marker_is_refused_and_queues() {
    let slots = slot_dir("bare");
    let out = amont(&slots, &["slot", "run", "--", "true"])
        .env("GREENHARNESS_HOST_SLOT", "held")
        .output()
        .expect("bare");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let said = text(&out);
    assert_eq!(
        said.matches("GREENHARNESS_HOST_SLOT=held names no live lease (bare); queueing")
            .count(),
        1,
        "{said}"
    );
    assert!(
        said.contains("its holder predates greengate 6.0 or relais 0.96; see: greengate slots"),
        "{said}"
    );
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert_eq!(
        waits.matches("\"outcome\":\"marker_refused\"").count(),
        1,
        "{waits}"
    );
    assert!(waits.contains("\"reason\":\"bare\""), "{waits}");
    assert!(!waits.contains("marker_bare"), "{waits}");
    assert_eq!(
        waits.matches("\"outcome\":\"admitted\"").count(),
        1,
        "{waits}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A marker that names no live lease (`=1`, set by hand) queues like none:
/// one refusal line, one `marker_refused` row, then a grant, and the exit
/// status stays the command's. With slots off, nothing is said or written.
#[test]
fn a_refused_marker_queues_and_says_so_once() {
    let slots = slot_dir("refused");
    let out = amont(&slots, &["slot", "run", "--", "sh", "-c", "exit 7"])
        .env("GREENHARNESS_HOST_SLOT", "1")
        .output()
        .expect("refused");
    assert_eq!(out.status.code(), Some(7), "{}", text(&out));
    let said = text(&out);
    assert_eq!(
        said.matches("GREENHARNESS_HOST_SLOT=1 names no live lease (malformed); queueing")
            .count(),
        1,
        "{said}"
    );
    assert!(
        said.contains("unset it; only a slot holder sets it"),
        "{said}"
    );
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert_eq!(
        waits.matches("\"outcome\":\"marker_refused\"").count(),
        1,
        "{waits}"
    );
    assert!(waits.contains("\"reason\":\"malformed\""), "{waits}");
    assert_eq!(
        waits.matches("\"outcome\":\"admitted\"").count(),
        1,
        "{waits}"
    );

    let off = slot_dir("refused-off");
    let out = amont(&off, &["slot", "run", "--", "true"])
        .env("GREENHARNESS_HOST_SLOT", "1")
        .env("GREENGATE_HOST_SLOTS", "0")
        .output()
        .expect("slots off");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        !text(&out).contains("names no live lease"),
        "{}",
        text(&out)
    );
    assert!(!off.join("waits.jsonl").exists());
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
    let _ = std::fs::remove_dir_all(&off); // best-effort: scratch
}

/// The wrapper alone holds the slot: a daemon the command leaves behind
/// (`setsid`, detached) does not keep it once the command exits.
#[test]
fn a_detached_daemon_does_not_keep_the_slot() {
    let slots = slot_dir("daemon");
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--",
            "sh",
            "-c",
            "(sleep 20 >/dev/null 2>&1 &); exit 0",
        ],
    )
    .output()
    .expect("daemon");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let started = Instant::now();
    let next = amont(&slots, &["slot", "run", "--max-wait", "5", "--", "true"])
        .output()
        .expect("next");
    assert_eq!(next.status.code(), Some(0), "{}", text(&next));
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "the daemon held the slot"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

const WIDTH_KEYS: [&str; 6] = [
    "MAKEFLAGS",
    "CARGO_BUILD_JOBS",
    "RUST_TEST_THREADS",
    "NEXTEST_TEST_THREADS",
    "VITEST_MAX_WORKERS",
    "GOMAXPROCS",
];

/// `amont slot run -- env` with `cap` slots, the width keys cleared first
/// (a `make check` parent exports its own MAKEFLAGS), then `preset` set.
fn env_under(slots: &Path, cap: &str, flags: &[&str], preset: &[(&str, &str)]) -> String {
    let mut args = vec!["slot", "run"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--", "env"]);
    let mut cmd = amont(slots, &args);
    cmd.env("GREENGATE_HOST_SLOTS", cap);
    for key in WIDTH_KEYS {
        cmd.env_remove(key);
    }
    for (k, v) in preset {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("slot run env");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn var<'a>(env: &'a str, key: &str) -> Option<&'a str> {
    env.lines()
        .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
}

/// The core count the width tests pin through `GREENGATE_HOST_CORES`.
fn cores() -> u32 {
    8
}

/// A held command runs `weight × cores / cap` wide, through every key,
/// and `amont slots` shows the width beside the holder.
#[test]
fn a_held_command_is_bounded_to_its_share_of_the_cores() {
    let slots = slot_dir("width");
    // 8 cores pinned, 4 slots: weight 1 runs 2 wide, weight 3 runs 6 wide.
    for (weight, jobs) in [(1u32, 2u32), (3, 6)] {
        let env = env_under(&slots, "4", &["--weight", &weight.to_string()], &[]);
        assert_eq!(
            var(&env, "CARGO_BUILD_JOBS"),
            Some(jobs.to_string().as_str()),
            "{env}"
        );
        assert_eq!(
            var(&env, "RUST_TEST_THREADS"),
            Some(jobs.to_string().as_str()),
            "{env}"
        );
        assert_eq!(
            var(&env, "NEXTEST_TEST_THREADS"),
            Some(jobs.to_string().as_str()),
            "{env}"
        );
        assert_eq!(
            var(&env, "VITEST_MAX_WORKERS"),
            Some(jobs.to_string().as_str()),
            "{env}"
        );
        assert_eq!(
            var(&env, "GOMAXPROCS"),
            Some(jobs.to_string().as_str()),
            "{env}"
        );
        assert_eq!(
            var(&env, "MAKEFLAGS"),
            Some(format!("-j{jobs}").as_str()),
            "{env}"
        );
    }
    let holder = spawn(&slots, &["slot", "run", "--", "sleep", "3"]);
    let json = until_held(&slots);
    assert!(
        json.contains(&format!("\"jobs\":{}", cores().max(1))),
        "{json}"
    );
    let out = amont(&slots, &["slots"]).output().expect("amont slots");
    assert!(
        text(&out).contains(&format!("jobs {}", cores().max(1))),
        "{}",
        text(&out)
    );
    let _ = holder.wait_with_output(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// The command's own setting wins, an empty one is replaced, and a
/// MAKEFLAGS with flags but no job bound gains one.
#[test]
fn a_preset_width_wins_and_an_empty_one_does_not() {
    let slots = slot_dir("preset");
    let env = env_under(
        &slots,
        "4",
        &[],
        &[
            ("CARGO_BUILD_JOBS", "9"),
            ("RUST_TEST_THREADS", ""),
            ("MAKEFLAGS", "--no-print-directory"),
        ],
    );
    let jobs = 2; // 8 cores pinned, 4 slots, weight 1
    assert_eq!(var(&env, "CARGO_BUILD_JOBS"), Some("9"), "{env}");
    assert_eq!(
        var(&env, "RUST_TEST_THREADS"),
        Some(jobs.to_string().as_str()),
        "{env}"
    );
    assert_eq!(
        var(&env, "MAKEFLAGS"),
        Some(format!("--no-print-directory -j{jobs}").as_str()),
        "{env}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A `--now` command runs unqueued, and is bounded too: that happens when the
/// host is busy.
#[test]
fn a_now_command_is_bounded_too() {
    let slots = slot_dir("unqueued");
    let first = spawn(&slots, &["slot", "run", "--", "sleep", "5"]);
    until_held(&slots);
    let env = env_under(&slots, "1", &["--now"], &[]);
    assert_eq!(
        var(&env, "CARGO_BUILD_JOBS"),
        Some(cores().max(1).to_string().as_str()),
        "{env}"
    );
    let _ = first.wait_with_output(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// `amont` run as one agent session: the runner's own session variables
/// removed, then one set, so the test's session never leaks in.
fn as_session(slots: &Path, session: &str, args: &[&str]) -> Command {
    let mut cmd = amont(slots, args);
    cmd.env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("GREENLIFT_SESSION_ID")
        .env_remove("RELAIS_SESSION_ID")
        .env_remove("CLAUDE_SESSION_ID")
        .env("CLAUDE_CODE_SESSION_ID", session);
    cmd
}

/// A child's stderr, read on a thread as it is written, so a test can wait
/// for a line before it ends what the child waits on.
struct Said {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: std::thread::JoinHandle<()>,
}

fn said_by(child: &mut Child) -> Said {
    use std::io::{ErrorKind, Read as _};
    let mut err = child.stderr.take().expect("stderr is piped");
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&bytes);
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match err.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => sink.lock().unwrap().extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });
    Said { bytes, reader }
}

impl Said {
    /// Wait until the child has said `want`, at most 30 s.
    fn until(&self, want: &str) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let said = String::from_utf8_lossy(&self.bytes.lock().unwrap()).into_owned();
            if said.contains(want) {
                return;
            }
            assert!(Instant::now() < deadline, "never said {want:?}: {said}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Everything the child said, once its stderr has closed.
    fn all(self) -> String {
        self.reader.join().expect("stderr reader");
        let bytes = std::mem::take(&mut *self.bytes.lock().unwrap());
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// The `slots --json` queue, parsed.
fn queue_of(slots: &Path) -> Vec<serde_json::Value> {
    let out = amont(slots, &["slots", "--json"]).output().expect("slots");
    let json: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("slots --json is JSON");
    json["queue"].as_array().cloned().unwrap_or_default()
}

/// t13 on the built binary: two jobs wait behind a held slot, the queue
/// names their sessions, another session's move is refused by name, and the
/// job's own session moves it to the head with a journalled row.
#[test]
fn a_session_moves_its_own_waiting_job_to_the_head() {
    let slots = slot_dir("promote");
    // The holder holds until the test says so, never on a timer: on a busy
    // host the steps below can outlast any sleep.
    let release = slots.join("release-holder");
    let release_arg = release.to_string_lossy().into_owned();
    // Releases the holder on every exit, a failed assertion included, so a
    // red run does not leave its holder looping on a scratch file.
    struct Release(PathBuf);
    impl Drop for Release {
        fn drop(&mut self) {
            let _ = std::fs::write(&self.0, ""); // best-effort: the test is over
        }
    }
    let _release_on_exit = Release(release.clone());
    let first = spawn(
        &slots,
        &[
            "slot",
            "run",
            "--",
            "sh",
            "-c",
            "while [ ! -e \"$0\" ]; do sleep 0.1; done",
            &release_arg,
        ],
    );
    until_held(&slots);
    let theirs = as_session(&slots, "session-theirs", &["slot", "run", "--", "true"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("theirs");
    until_waiting(&slots, 1);
    let mut mine = as_session(&slots, "session-mine", &["slot", "run", "--", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("mine");
    let mine_said = said_by(&mut mine);
    until_waiting(&slots, 2);
    let queue = queue_of(&slots);
    assert_eq!(queue.len(), 2, "{queue:?}");
    assert_eq!(queue[0]["session"], "session-theirs", "{queue:?}");
    assert_eq!(queue[1]["session"], "session-mine", "{queue:?}");
    assert_eq!(queue[1]["position"], 1, "{queue:?}");
    let id = queue[1]["id"].as_str().expect("an id").to_string();

    let refused = as_session(
        &slots,
        "session-theirs",
        &["slot", "promote", &id, "--reason", "mine first"],
    )
    .output()
    .expect("promote");
    assert_eq!(refused.status.code(), Some(1), "{}", text(&refused));
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("refused (own-session)"),
        "{}",
        text(&refused)
    );

    let moved = as_session(
        &slots,
        "session-mine",
        &["slot", "promote", &id, "--reason", "the person waits on it"],
    )
    .output()
    .expect("promote");
    assert_eq!(moved.status.code(), Some(0), "{}", text(&moved));
    // Every message goes to stderr: the exit status is the result.
    assert!(
        String::from_utf8_lossy(&moved.stderr).starts_with(&format!(
            "moved {id} from 1 to 0, past 1 job; 2 of 3 moves left"
        )),
        "{}",
        text(&moved)
    );
    assert!(moved.stdout.is_empty(), "{}", text(&moved));
    let queue = queue_of(&slots);
    assert_eq!(queue[0]["id"], id.as_str(), "{queue:?}");
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert_eq!(
        waits.matches("\"outcome\":\"promoted\"").count(),
        1,
        "{waits}"
    );
    assert!(
        waits.contains("\"reason\":\"the person waits on it\""),
        "{waits}"
    );
    assert!(waits.contains("\"limit\":\"own-session\""), "{waits}");

    // The waiter says its id on a poll that finds the holder, and polls
    // every 200 ms. Its first poll can answer an empty queue (it missed the
    // admission lock that this test's `slots --json` calls hold), and the
    // steps above can end before the second. A holder released on sight then
    // grants the waiter silently, so release it only once the line is said.
    mine_said.until(&format!("id {id}; move ahead: greengate slot promote {id}"));
    std::fs::write(&release, "").expect("release the holder");
    let mine = mine.wait().expect("mine");
    let said = mine_said.all();
    let theirs = theirs.wait_with_output().expect("theirs");
    assert_eq!(
        (mine.code(), theirs.status.code()),
        (Some(0), Some(0)),
        "{said}"
    );
    let _ = first.wait_with_output(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// The off switch on the built binary: the environment, then the host git
/// key, each refuses by name with its source and journals one row; an
/// environment `1` never undoes a host `0`.
#[test]
fn promote_off_refuses_by_name_from_each_source() {
    let slots = slot_dir("promote-off");
    let run = |env: &[(&str, &str)], gitconfig: Option<&str>| {
        let mut cmd = as_session(
            &slots,
            "session-mine",
            &["slot", "promote", "1-0", "--reason", "mine first"],
        );
        cmd.env_remove("GREENGATE_HOST_PROMOTE");
        if let Some(body) = gitconfig {
            let file = slots.join("gitconfig");
            std::fs::write(&file, body).unwrap();
            cmd.env("GIT_CONFIG_GLOBAL", &file);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.output().expect("promote")
    };

    let by_env = run(&[("GREENGATE_HOST_PROMOTE", "0")], None);
    let said = String::from_utf8_lossy(&by_env.stderr).into_owned();
    assert_eq!(by_env.status.code(), Some(1), "{said}");
    assert!(said.contains("refused (off): promotion is off"), "{said}");
    assert!(said.contains("set by: GREENGATE_HOST_PROMOTE=0"), "{said}");
    assert!(by_env.stdout.is_empty(), "{said}");

    let by_git = run(&[], Some("[greengate]\n\thostPromote = 0\n"));
    let said = String::from_utf8_lossy(&by_git.stderr).into_owned();
    assert_eq!(by_git.status.code(), Some(1), "{said}");
    assert!(
        said.contains("set by: git config --global greengate.hostPromote 0"),
        "{said}"
    );

    // An environment 1 does not undo it, and says so once.
    let forced = run(
        &[("GREENGATE_HOST_PROMOTE", "1")],
        Some("[greengate]\n\thostPromote = 0\n"),
    );
    let said = String::from_utf8_lossy(&forced.stderr).into_owned();
    assert_eq!(forced.status.code(), Some(1), "{said}");
    assert!(said.contains("does not turn promotion back on"), "{said}");

    // Unset, promotion follows the crate's rules (no such job here).
    let on = run(&[], Some("[greengate]\n\thostPromote = 1\n"));
    let said = String::from_utf8_lossy(&on.stderr).into_owned();
    assert!(said.contains("refused (not-queued)"), "{said}");

    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert_eq!(waits.matches("\"limit\":\"off\"").count(), 3, "{waits}");
    assert!(
        waits.contains("\"limit\":\"off\",\"source\":\"env\""),
        "{waits}"
    );
    assert!(
        waits.contains("\"limit\":\"off\",\"source\":\"global\""),
        "{waits}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A promote refused before the queue is touched creates no slot directory,
/// and a word after `--` is the job.
#[test]
fn a_bad_promote_creates_no_slot_directory() {
    let slots = slot_dir("promote-bad").join("never-made");
    let bad = as_session(
        &slots,
        "session-mine",
        &["slot", "promote", "1-0", "--reason", "  "],
    )
    .output()
    .expect("promote");
    assert_eq!(bad.status.code(), Some(2), "{}", text(&bad));
    let off = as_session(&slots, "", &["slot", "promote", "1-0", "--reason", "r"])
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .output()
        .expect("promote");
    assert_eq!(off.status.code(), Some(1), "{}", text(&off));
    assert!(
        String::from_utf8_lossy(&off.stderr).contains("refused (no-session)"),
        "{}",
        text(&off)
    );
    assert!(!slots.exists(), "no slot directory may appear");

    // After `--` the operand is the job, even when it looks like a flag.
    let made = slot_dir("promote-dashes");
    let after = as_session(
        &made,
        "session-mine",
        &["slot", "promote", "--reason", "r", "--", "7-7"],
    )
    .output()
    .expect("promote");
    assert_eq!(after.status.code(), Some(1), "{}", text(&after));
    assert!(
        String::from_utf8_lossy(&after.stderr).contains("no waiting job 7-7"),
        "{}",
        text(&after)
    );
    let _ = std::fs::remove_dir_all(&made); // best-effort: scratch
}

/// SIGKILLs every pid it holds when the test ends, a failed assertion
/// included, so a red run leaves no looping holder behind.
struct Reaper(Mutex<Vec<String>>);

impl Reaper {
    fn new() -> Reaper {
        Reaper(Mutex::new(Vec::new()))
    }

    fn add(&self, pid: &str) {
        self.0.lock().unwrap().push(pid.to_string());
    }
}

impl Drop for Reaper {
    fn drop(&mut self) {
        for pid in self.0.lock().unwrap().iter() {
            let _ = Command::new("kill").args(["-9", pid]).output(); // best-effort: the test is over
        }
    }
}

fn signal(name: &str, pid: &str) {
    let out = Command::new("kill")
        .args([name, pid])
        .output()
        .expect("kill");
    assert!(out.status.success(), "kill {name} {pid}: {}", text(&out));
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .output()
        .expect("kill -0")
        .status
        .success()
}

/// Poll `ready` until it holds, within 30 s, the bound [`until_held`] gives the
/// same states. The slowest wait of 5 full-suite runs at load up to 360 took
/// 1.6 s. One earlier run at load 350 still passed 10 s here (f86, cause
/// inferred as load, not reproduced).
fn within_30s(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready() {
        assert!(Instant::now() < deadline, "not within 30 s: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn slots_json(slots: &Path) -> String {
    let out = amont(slots, &["slots", "--json"])
        .output()
        .expect("amont slots");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn journal_rows(slots: &Path, outcome: &str) -> usize {
    std::fs::read_to_string(slots.join("waits.jsonl"))
        .unwrap_or_default()
        .matches(&format!("\"outcome\":\"{outcome}\""))
        .count()
}

/// The command pid a wrapped command wrote to `file`, once it ran.
fn pid_in(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let pid = text.trim();
    (!pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit())).then(|| pid.to_string())
}

/// A `sh` parent that starts `slot run` in the background, prints the run's
/// pid and waits. `prefix` runs first (`trap '' HUP` for nohup's case). The
/// command writes its pid to `pid_file`, then loops until `release` exists.
struct Parent {
    child: Child,
    run_pid: String,
}

fn start_parent(slots: &Path, prefix: &str, pid_file: &Path, release: &Path) -> Parent {
    start_parent_with(slots, prefix, "", pid_file, release)
}

/// [`start_parent`] whose command runs `command_prefix` first (`trap '' TERM`
/// for a command that ignores the stop signal).
fn start_parent_with(
    slots: &Path,
    prefix: &str,
    command_prefix: &str,
    pid_file: &Path,
    release: &Path,
) -> Parent {
    let script =
        format!("{prefix} \"$0\" slot run -- sh -c \"$1\" sh \"$2\" \"$3\" & echo $!; wait");
    let mut parent = Command::new("sh");
    crate::common::sandbox_env(&mut parent);
    configure(&mut parent, slots);
    let mut child = parent
        .arg("-c")
        .arg(script)
        .arg(env!("CARGO_BIN_EXE_greengate"))
        .arg(format!(
            "{command_prefix} echo $$ > \"$1\"; while [ ! -e \"$2\" ]; do sleep 0.1; done"
        ))
        .arg(pid_file)
        .arg(release)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("parent");
    let mut first = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(child.stdout.as_mut().expect("stdout")),
        &mut first,
    )
    .expect("the run's pid");
    let run_pid = first.trim().to_string();
    assert!(!run_pid.is_empty(), "the parent printed no pid");
    Parent { child, run_pid }
}

impl Parent {
    fn kill(&mut self) {
        self.child.kill().expect("SIGKILL the parent");
        self.child.wait().expect("reap the parent");
    }
}

/// Holds the one slot until `release` is written, on every exit.
fn hold_the_slot(slots: &Path, release: &Path) -> (Child, ReleaseOnDrop) {
    let release_arg = release.to_string_lossy().into_owned();
    let holder = spawn(
        slots,
        &[
            "slot",
            "run",
            "--",
            "sh",
            "-c",
            "while [ ! -e \"$0\" ]; do sleep 0.1; done",
            &release_arg,
        ],
    );
    until_held(slots);
    (holder, ReleaseOnDrop(release.to_path_buf()))
}

struct ReleaseOnDrop(PathBuf);

impl Drop for ReleaseOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::write(&self.0, ""); // best-effort: the test is over
    }
}

/// The held-side setup: a parent, its run holding the slot, the command's pid.
fn held_under_parent(slots: &Path, prefix: &str, reaper: &Reaper) -> (Parent, String, PathBuf) {
    held_under_parent_with(slots, prefix, "", reaper)
}

fn held_under_parent_with(
    slots: &Path,
    prefix: &str,
    command_prefix: &str,
    reaper: &Reaper,
) -> (Parent, String, PathBuf) {
    let pid_file = slots.join("command-pid");
    let release = slots.join("release-command");
    let parent = start_parent_with(slots, prefix, command_prefix, &pid_file, &release);
    reaper.add(&parent.run_pid);
    within_30s("the slot is held", || {
        slots_json(slots).contains("\"held\":1")
    });
    within_30s("the command wrote its pid", || pid_in(&pid_file).is_some());
    let command_pid = pid_in(&pid_file).expect("pid");
    reaper.add(&command_pid);
    (parent, command_pid, release)
}

fn held_run_is_gone(slots: &Path, run_pid: &str, command_pid: &str) {
    within_30s("the run and its command are gone", || {
        !alive(run_pid) && !alive(command_pid)
    });
    within_30s("the slot is free", || {
        slots_json(slots).contains("\"held\":0")
    });
    within_30s("one released row", || journal_rows(slots, "released") == 1);
    assert_eq!(journal_rows(slots, "released"), 1);
}

/// A run whose parent is SIGKILLed stops its command, frees the slot and
/// exits (f31).
#[test]
fn a_run_ends_with_its_parent_while_it_holds() {
    let slots = slot_dir("orphan-held");
    let reaper = Reaper::new();
    let (mut parent, command_pid, _release) = held_under_parent(&slots, "", &reaper);
    parent.kill();
    held_run_is_gone(&slots, &parent.run_pid, &command_pid);
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A run waiting in line when its parent dies leaves the line and runs
/// nothing.
#[test]
fn a_waiting_run_leaves_the_line_with_its_parent() {
    let slots = slot_dir("orphan-waiting");
    let reaper = Reaper::new();
    let release_holder = slots.join("release-holder");
    let (holder, _release) = hold_the_slot(&slots, &release_holder);
    let marker = slots.join("second-ran");
    let mut parent = start_parent(&slots, "", &marker, &slots.join("never"));
    reaper.add(&parent.run_pid);
    until_waiting(&slots, 1);
    parent.kill();
    within_30s("the waiter left the line", || {
        slots_json(&slots).contains("\"waiting\":0")
    });
    within_30s("one orphaned row", || journal_rows(&slots, "orphaned") == 1);
    within_30s("the run exited", || !alive(&parent.run_pid));
    assert_eq!(journal_rows(&slots, "orphaned"), 1);
    assert!(!marker.exists(), "the orphaned waiter ran its command");
    std::fs::write(&release_holder, "").expect("release the holder");
    let holder = holder.wait_with_output().expect("holder");
    assert_eq!(holder.status.code(), Some(0), "{}", text(&holder));
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// The same with a stderr nobody reads. Rust's std ignores SIGPIPE, so a
/// write to the closed pipe fails with EPIPE instead of killing the run; the
/// unit test in `slot_cmd.rs` proves the helper does not panic on it. This
/// test proves only that the slot and the journal come out right: a panic
/// would unwind and drop the lease too, so it cannot tell the two apart.
#[test]
fn a_run_with_a_dead_stderr_still_frees_its_slot() {
    let slots = slot_dir("orphan-stderr");
    let reaper = Reaper::new();
    let (mut parent, command_pid, _release) = held_under_parent(&slots, "", &reaper);
    drop(parent.child.stderr.take());
    parent.kill();
    held_run_is_gone(&slots, &parent.run_pid, &command_pid);
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// SIGTERM to a run holding a slot stops its command and frees the slot;
/// SIGTERM to a waiting one leaves the line.
#[test]
fn a_signalled_run_stops_its_command_and_frees_its_place() {
    let slots = slot_dir("signal");
    let reaper = Reaper::new();
    let (parent, command_pid, _release) = held_under_parent(&slots, "", &reaper);
    signal("-TERM", &parent.run_pid);
    held_run_is_gone(&slots, &parent.run_pid, &command_pid);
    drop(parent);

    let release_holder = slots.join("release-holder");
    let (holder, _release_holder) = hold_the_slot(&slots, &release_holder);
    let marker = slots.join("second-ran");
    let waiting = start_parent(&slots, "", &marker, &slots.join("never"));
    reaper.add(&waiting.run_pid);
    until_waiting(&slots, 1);
    signal("-TERM", &waiting.run_pid);
    within_30s("the waiter left the line", || {
        slots_json(&slots).contains("\"waiting\":0")
    });
    within_30s("one orphaned row", || journal_rows(&slots, "orphaned") == 1);
    within_30s("the run exited", || !alive(&waiting.run_pid));
    assert!(!marker.exists(), "the signalled waiter ran its command");
    std::fs::write(&release_holder, "").expect("release the holder");
    let holder = holder.wait_with_output().expect("holder");
    assert_eq!(holder.status.code(), Some(0), "{}", text(&holder));
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A command that ignores SIGTERM is killed once the grace runs out, and the
/// slot is freed.
#[test]
fn a_command_ignoring_the_stop_is_killed_after_the_grace() {
    let slots = slot_dir("signal-ignored");
    let reaper = Reaper::new();
    let (parent, command_pid, _release) =
        held_under_parent_with(&slots, "", "trap '' TERM;", &reaper);
    signal("-TERM", &parent.run_pid);
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        alive(&command_pid),
        "the command died before the grace ran out"
    );
    held_run_is_gone(&slots, &parent.run_pid, &command_pid);
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A run started with SIGHUP ignored (`nohup`) outlives its parent.
#[test]
fn a_nohup_run_outlives_its_parent() {
    let slots = slot_dir("nohup");
    let reaper = Reaper::new();
    let (mut parent, command_pid, release) = held_under_parent(&slots, "trap '' HUP;", &reaper);
    parent.kill();
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        let json = slots_json(&slots);
        assert!(json.contains("\"held\":1"), "the run ended early: {json}");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(alive(&parent.run_pid) && alive(&command_pid));
    std::fs::write(&release, "").expect("release the command");
    within_30s("the run ended", || !alive(&parent.run_pid));
    within_30s("the slot is free", || {
        slots_json(&slots).contains("\"held\":0")
    });
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// Read a detached log until it ends with an exit line, or fail after 30 s.
fn detached_log(path: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let log = std::fs::read_to_string(path).unwrap_or_default();
        if log.contains("\nslot run exited ") && log.ends_with('\n') {
            return log;
        }
        assert!(Instant::now() < deadline, "no exit line in {path}: {log}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// `--detach` returns 0 with the log path alone on stdout; the log holds the
/// command's output (an argument with spaces and a quote intact) and ends
/// with its exit line (t39).
#[test]
fn a_detached_run_logs_the_command_and_its_exit() {
    let slots = slot_dir("detach");
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--detach",
            "--",
            "sh",
            "-c",
            "echo \"$0\"; exit 3",
            "a b'c",
        ],
    )
    .output()
    .expect("detach");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert!(
        path.contains("/detached/") && path.ends_with(".log"),
        "{path}"
    );
    let log = detached_log(&path);
    assert!(log.starts_with("slot run queued, pid "), "{log}");
    assert!(log.contains("a b'c\n"), "{log}");
    assert!(log.ends_with("\nslot run exited 3\n"), "{log}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A detached wait that runs out ends `exited 75`, and its journal row says
/// why it was not admitted; `--detach` and `--now` together are a usage error.
#[test]
fn a_detached_timeout_logs_75_and_the_row_carries_why() {
    let slots = slot_dir("detach-timeout");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "20"]);
    until_held(&slots);
    // A bad stall seam is said once in the log, and a 1 s `--wait` (shorter
    // than any window) still ends at its ceiling (f70).
    let out = amont(
        &slots,
        &["slot", "run", "--detach", "--max-wait", "1", "--", "true"],
    )
    .env("GREENHARNESS_SLOT_STALL_S", "abc")
    .output()
    .expect("detach");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let log = detached_log(&path);
    assert!(log.ends_with("\nslot run exited 75\n"), "{log}");
    assert!(log.contains("no host slot within --wait 1s\n"), "{log}");
    assert_eq!(
        log.matches("GREENHARNESS_SLOT_STALL_S=\"abc\"").count(),
        1,
        "the bad seam is said once: {log}"
    );
    assert!(
        !log.contains("or detached"),
        "a worker's log does not advise detaching: {log}"
    );
    assert!(
        log.contains("\nrerun: greengate slot run --wait 1 -- true\n"),
        "the worker prints a foreground rerun line: {log}"
    );
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(waits.contains("\"why\":\"slots full 1/1\""), "{waits}");
    let both = amont(&slots, &["slot", "run", "--detach", "--now", "--", "true"])
        .output()
        .expect("both");
    assert_eq!(both.status.code(), Some(2), "{}", text(&both));
    assert!(text(&both).contains("--detach cannot be used with --now"));
    let flag = amont(
        &slots,
        &[
            "slot",
            "run",
            "--detach",
            "--on-timeout",
            "run",
            "--",
            "true",
        ],
    )
    .output()
    .expect("flag");
    assert_eq!(flag.status.code(), Some(2), "{}", text(&flag));
    let _ = holder.kill(); // best-effort: the holder is not under test
    let _ = holder.wait(); // best-effort: reap the killed holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// f70: a detached worker whose line does not move ends on the stall, not at
/// its ceiling: with the seam at 2 s it logs the stall, ends `exited 75`
/// while the holder still holds the slot, journals `"end":"stalled"`, and
/// prints the foreground rerun line with no `--wait 3600`. Reverting `run` to
/// `window: None` fails this test: it is the guard on the wiring.
#[test]
fn a_detached_worker_ends_on_a_stalled_line() {
    let slots = slot_dir("detach-stall");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "30"]);
    until_held(&slots);
    let out = amont(&slots, &["slot", "run", "--detach", "--", "true"])
        .env("GREENHARNESS_SLOT_STALL_S", "2")
        .output()
        .expect("detach");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let log = detached_log(&path);
    assert!(
        holder.try_wait().expect("holder").is_none(),
        "the worker must end while the slot is still held: {log}"
    );
    assert!(slots_json(&slots).contains("\"held\":1"), "{log}");
    assert!(log.ends_with("\nslot run exited 75\n"), "{log}");
    assert!(
        log.contains("no progress in the host slot line for 2s\n"),
        "{log}"
    );
    assert!(!log.contains("no host slot within"), "{log}");
    assert!(
        log.contains("\nrerun: greengate slot run -- true\n"),
        "a foreground rerun, no --wait 3600: {log}"
    );
    let waits = std::fs::read_to_string(slots.join("waits.jsonl")).unwrap_or_default();
    assert!(
        waits.contains("\"outcome\":\"timeout\",\"end\":\"stalled\""),
        "{waits}"
    );
    let _ = holder.kill(); // best-effort: the holder is not under test
    let _ = holder.wait(); // best-effort: reap the killed holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// f95: the command a detached worker runs does not see the worker's marker,
/// so a nested `slot run` that queues on its own (no held marker) keeps its
/// own `--wait` and has no stall window. It queues behind its worker, which
/// holds the only slot; with the marker leaked it would end on the 1 s stall.
#[test]
fn a_detached_workers_command_does_not_see_the_marker() {
    let slots = slot_dir("detach-marker");
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--detach",
            "--",
            "sh",
            "-c",
            "echo \"marker=${GREENGATE_SLOT_DETACHED-unset}\"; \
             exec env -u GREENHARNESS_HOST_SLOT \"$0\" slot run --max-wait 4 -- true",
            env!("CARGO_BIN_EXE_greengate"),
        ],
    )
    .env("GREENHARNESS_SLOT_STALL_S", "1")
    .output()
    .expect("detach");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let log = detached_log(&path);
    assert!(log.contains("\nmarker=unset\n"), "{log}");
    assert!(log.contains("no host slot within --wait 4s\n"), "{log}");
    assert!(!log.contains("no progress in the host slot line"), "{log}");
    assert!(log.ends_with("\nslot run exited 75\n"), "{log}");
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// Two detached runs behind a full line are admitted in the order they
/// queued; `kill <pid>` of a queued worker leaves the line (`exited 143`).
#[test]
fn detached_runs_keep_their_order_and_a_kill_leaves_the_line() {
    let slots = slot_dir("detach-order");
    let order = slots.join("order");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "8"]);
    until_held(&slots);
    let mut logs = Vec::new();
    for (n, word) in ["one", "two"].iter().enumerate() {
        let cmd = format!("echo {word} >> {}", order.display());
        let out = amont(&slots, &["slot", "run", "--detach", "--", "sh", "-c", &cmd])
            .output()
            .expect("detach");
        logs.push(String::from_utf8_lossy(&out.stdout).trim().to_string());
        until_waiting(&slots, n + 1);
    }
    let out = amont(&slots, &["slot", "run", "--detach", "--", "true"])
        .output()
        .expect("third");
    let pid = text(&out)
        .split("pid ")
        .nth(1)
        .and_then(|r| r.split(';').next())
        .expect("a pid")
        .to_string();
    let third = String::from_utf8_lossy(&out.stdout).trim().to_string();
    until_waiting(&slots, 3);
    signal("-TERM", &pid);
    let log = detached_log(&third);
    assert!(log.ends_with("\nslot run exited 143\n"), "{log}");
    for l in &logs {
        detached_log(l);
    }
    assert_eq!(std::fs::read_to_string(&order).unwrap(), "one\ntwo\n");
    let _ = holder.wait(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// The same wait through the alias and under `--json`: one object on stdout,
/// and the `rerun` field is the last stderr line (ADR-0114 sections 3 and 4).
#[test]
fn a_timeout_under_json_prints_one_object_and_the_same_rerun_line() {
    let slots = slot_dir("timeout-json");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "4"]);
    until_held(&slots);
    let out = amont(
        &slots,
        &[
            "slot",
            "run",
            "--json",
            "--weight",
            "1",
            "--max-wait",
            "1",
            "--",
            "echo",
            "it's here",
        ],
    )
    .output()
    .expect("timed out");
    assert_eq!(out.status.code(), Some(75), "{}", text(&out));
    let obj: serde_json::Value = serde_json::from_slice(&out.stdout).expect("one object");
    assert_eq!(obj["verb"], "greengate slot run");
    assert_eq!(obj["state"], "pending");
    assert_eq!(obj["exit"], 75);
    assert_eq!(obj["cap_s"], 1);
    assert!(obj["polls"].as_u64().unwrap_or(0) >= 1, "{obj}");
    assert_eq!(obj["target"], "echo it's here");
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    let last = err.lines().last().unwrap_or_default();
    assert_eq!(
        last,
        format!("rerun: {}", obj["rerun"].as_str().unwrap()),
        "{err}"
    );
    assert_eq!(
        obj["rerun"],
        "greengate slot run --wait 1 -- echo 'it'\\''s here'"
    );
    // Run as a shell would, the line queues the same command again.
    let again = Command::new("sh")
        .arg("-c")
        .arg(obj["rerun"].as_str().unwrap().replacen(
            "greengate",
            env!("CARGO_BIN_EXE_greengate"),
            1,
        ))
        .env("GREENHARNESS_SLOT_DIR", &slots)
        .env("GREENGATE_HOST_SLOTS", "1")
        .env("GREENGATE_HOST_CORES", cores().to_string())
        .env_remove("GREENHARNESS_HOST_SLOT")
        .output()
        .expect("rerun");
    assert!(
        matches!(again.status.code(), Some(0) | Some(75)),
        "{}",
        text(&again)
    );
    let _ = holder.wait(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// Both spellings of the cap, a cap past 570, and `--detach` past it.
#[test]
fn the_cap_has_one_flag_an_alias_and_a_limit() {
    let slots = slot_dir("cap");
    let both = amont(
        &slots,
        &[
            "slot",
            "run",
            "--wait",
            "1",
            "--max-wait",
            "2",
            "--",
            "true",
        ],
    )
    .output()
    .expect("both");
    assert_eq!(both.status.code(), Some(2), "{}", text(&both));
    assert!(
        text(&both).contains("--wait and --max-wait"),
        "{}",
        text(&both)
    );
    for flag in ["--wait", "--max-wait"] {
        let over = amont(&slots, &["slot", "run", flag, "571", "--", "true"])
            .output()
            .expect("over");
        assert_eq!(over.status.code(), Some(2), "{}", text(&over));
        assert!(
            text(&over).contains(&format!("{flag} 571 exceeds 570")),
            "{}",
            text(&over)
        );
        let edge = amont(&slots, &["slot", "run", flag, "570", "--", "true"])
            .output()
            .expect("edge");
        assert_eq!(edge.status.code(), Some(0), "{}", text(&edge));
    }
    let json = amont(
        &slots,
        &["slot", "run", "--json", "--wait", "9999", "--", "true"],
    )
    .output()
    .expect("json");
    assert_eq!(json.status.code(), Some(2), "{}", text(&json));
    let obj: serde_json::Value = serde_json::from_slice(&json.stdout).expect("one object");
    assert_eq!(
        (obj["state"].as_str(), obj["exit"].as_i64()),
        (Some("error"), Some(2))
    );
    let worker = amont(
        &slots,
        &["slot", "run", "--detach", "--wait", "600", "--", "true"],
    )
    .output()
    .expect("detach");
    assert_eq!(worker.status.code(), Some(0), "{}", text(&worker));
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// `--wait 0` looks once and ends 75 without sleeping a poll.
#[test]
fn wait_zero_reads_the_queue_once() {
    let slots = slot_dir("wait-zero");
    let mut holder = spawn(&slots, &["slot", "run", "--", "sleep", "4"]);
    until_held(&slots);
    let started = Instant::now();
    let out = amont(&slots, &["slot", "run", "--wait", "0", "--", "true"])
        .output()
        .expect("zero");
    assert_eq!(out.status.code(), Some(75), "{}", text(&out));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert!(text(&out).contains("--wait 0s"), "{}", text(&out));
    let json = amont(
        &slots,
        &["slot", "run", "--json", "--wait", "0", "--", "true"],
    )
    .output()
    .expect("zero json");
    assert_eq!(json.status.code(), Some(75), "{}", text(&json));
    let obj: serde_json::Value = serde_json::from_slice(&json.stdout).expect("one object");
    assert_eq!(obj["polls"], 1, "one read of the queue: {obj}");
    let _ = holder.wait(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A command's own 75, 10 or 11 is its code, never the verb's: no `rerun:`
/// line and no object, with or without `--json`.
#[test]
fn a_commands_own_75_prints_no_rerun_line() {
    let slots = slot_dir("child-75");
    for code in ["75", "10", "11"] {
        let out = amont(
            &slots,
            &[
                "slot",
                "run",
                "--json",
                "--now",
                "--",
                "sh",
                "-c",
                &format!("exit {code}"),
            ],
        )
        .output()
        .expect("child");
        assert_eq!(
            out.status.code(),
            Some(code.parse().unwrap()),
            "{}",
            text(&out)
        );
        assert!(!text(&out).contains("rerun"), "{}", text(&out));
        assert!(
            out.stdout.is_empty(),
            "the command owns stdout: {}",
            text(&out)
        );
    }
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// SIGINT and SIGTERM while queued leave the line, exit 130 and 143, and end
/// with the rerun line; the holder is untouched.
#[test]
fn a_signal_while_queued_exits_130_or_143_with_the_rerun_line() {
    for (name, code, state) in [("-INT", 130, "stopped"), ("-TERM", 143, "stopped")] {
        let slots = slot_dir("queued-signal");
        // Held until released, never for a guessed time: the holder must
        // outlast the waiter however slow the host is (f86).
        let release_holder = slots.join("release-holder");
        let (holder, _release) = hold_the_slot(&slots, &release_holder);
        let waiter = spawn(&slots, &["slot", "run", "--json", "--", "true"]);
        until_waiting(&slots, 1);
        signal(name, &waiter.id().to_string());
        let out = waiter.wait_with_output().expect("waiter");
        assert_eq!(out.status.code(), Some(code), "{}", text(&out));
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(
            err.lines().last(),
            Some("rerun: greengate slot run -- true"),
            "{err}"
        );
        assert!(err.contains("left the line"), "{err}");
        let obj: serde_json::Value = serde_json::from_slice(&out.stdout).expect("one object");
        assert_eq!(obj["state"], state);
        assert_eq!(obj["exit"], code);
        assert_eq!(obj["rerun"], "greengate slot run -- true");
        assert!(
            slots_json(&slots).contains("\"held\":1"),
            "the holder keeps its slot"
        );
        std::fs::write(&release_holder, "").expect("release the holder");
        let holder = holder.wait_with_output().expect("holder");
        assert_eq!(holder.status.code(), Some(0), "{}", text(&holder));
        let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
    }
}

/// Once admitted, SIGINT is the default again: it ends the run itself (by the
/// signal, not by the stop path), and prints no stop line and no rerun line.
#[test]
fn sigint_after_admission_is_not_a_stopped_wait() {
    use std::os::unix::process::ExitStatusExt;
    let slots = slot_dir("admitted-int");
    let pid_file = slots.join("command-pid");
    let script = format!("echo $$ > {}; exec sleep 30", pid_file.display());
    let run = spawn(&slots, &["slot", "run", "--", "sh", "-c", &script]);
    until_held(&slots);
    within_30s("the command wrote its pid", || pid_in(&pid_file).is_some());
    signal("-INT", &run.id().to_string());
    let out = run.wait_with_output().expect("run");
    assert_eq!(out.status.signal(), Some(2), "{}", text(&out));
    assert!(
        !text(&out).contains("rerun") && !text(&out).contains("left the line"),
        "{}",
        text(&out)
    );
    if let Some(pid) = pid_in(&pid_file) {
        let _ = Command::new("kill").arg(pid).output(); // best-effort: the orphaned command
    }
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A SIGINT that lands at admission, before the command starts, runs nothing:
/// 130, the dropped slot and the rerun line.
#[test]
fn sigint_at_admission_runs_nothing_and_prints_the_rerun_line() {
    let slots = slot_dir("admission-int");
    let marker = slots.join("marker");
    let marker_arg = marker.display().to_string();
    let out = amont(&slots, &["slot", "run", "--", "touch", &marker_arg])
        .env("GREENGATE_TEST_SIGINT_AT_ADMISSION", "1")
        .output()
        .expect("run");
    assert_eq!(out.status.code(), Some(130), "{}", text(&out));
    assert!(!marker.exists(), "the command ran: {}", text(&out));
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(err.contains("dropped the slot"), "{err}");
    let last = err.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("rerun: greengate slot run -- touch ") && last.contains("marker"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// An argument holding a newline stays on the one `rerun:` line, bash reads it
/// back byte for byte, and the label shows the newline escaped.
#[test]
fn an_argument_with_a_newline_keeps_the_rerun_line_whole() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let slots = slot_dir("rerun-newline");
    let release_holder = slots.join("release-holder");
    let (holder, _release) = hold_the_slot(&slots, &release_holder);
    let arg = b"a\nb'c\\d\r\n\xff".to_vec();
    let out = amont(
        &slots,
        &["slot", "run", "--wait", "0", "--", "printf", "%s"],
    )
    .arg(std::ffi::OsString::from_vec(arg.clone()))
    .output()
    .expect("timed out");
    assert_eq!(out.status.code(), Some(75), "{}", text(&out));
    let err = out.stderr.strip_suffix(b"\n").expect("a final newline");
    let last = err.split(|b| *b == b'\n').next_back().unwrap_or_default();
    let words = last
        .strip_prefix(b"rerun: greengate slot run --wait 0 -- ")
        .unwrap_or_else(|| panic!("{}", text(&out)));
    let again = Command::new("bash")
        .arg("-c")
        .arg(std::ffi::OsStr::from_bytes(words))
        .output()
        .expect("bash");
    assert_eq!(again.stdout, arg, "{}", text(&again));
    assert!(
        text(&out).contains("`printf %s a\\nb'c\\d\\r\\n\u{fffd}` did not run"),
        "{}",
        text(&out)
    );

    let json = amont(
        &slots,
        &[
            "slot", "run", "--json", "--wait", "0", "--", "echo", "é\nit's",
        ],
    )
    .output()
    .expect("timed out, json");
    assert_eq!(json.status.code(), Some(75), "{}", text(&json));
    let wait_end: serde_json::Value = serde_json::from_slice(&json.stdout).expect("one object");
    let err = String::from_utf8_lossy(&json.stderr).into_owned();
    assert_eq!(
        err.lines().last(),
        Some(format!("rerun: {}", wait_end["rerun"].as_str().unwrap()).as_str()),
        "{err}"
    );
    std::fs::write(&release_holder, "").expect("release the holder");
    let _ = holder.wait_with_output(); // best-effort: reap the holder
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// A run started with SIGINT ignored (a background job of a non-interactive
/// shell) leaves it ignored for its command: the wait does not catch it, and
/// admission does not put the default back.
#[test]
fn an_ignored_sigint_stays_ignored_for_the_command() {
    let slots = slot_dir("ignored-int");
    let script = format!(
        "trap '' INT; exec {} slot run -- sh -c 'kill -INT $$; echo survived'",
        env!("CARGO_BIN_EXE_greengate")
    );
    let mut cmd = Command::new("sh");
    crate::common::sandbox_env(&mut cmd);
    configure(&mut cmd, &slots);
    let out = cmd.arg("-c").arg(script).output().expect("sh");
    assert!(text(&out).contains("survived"), "{}", text(&out));
    let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
}

/// [`configure`] gives a child its default signals even when this process
/// ignores them. The test re-runs itself under `trap '' HUP INT`, so it fails
/// without the reset however `cargo test` was started.
#[test]
fn a_configured_child_gets_default_signals() {
    use std::os::unix::process::ExitStatusExt;
    const NAME: &str = "slot_run::a_configured_child_gets_default_signals";
    const INNER: &str = "GREENGATE_TEST_IGNORED_SIGNALS";
    if std::env::var_os(INNER).is_some() {
        let slots = slot_dir("default-signals");
        for (name, number) in [("HUP", 1), ("INT", 2)] {
            let mut cmd = Command::new("sh");
            crate::common::sandbox_env(&mut cmd);
            configure(&mut cmd, &slots);
            let out = cmd
                .args(["-c", &format!("kill -{name} $$; echo survived")])
                .output()
                .expect("sh");
            assert_eq!(out.status.signal(), Some(number), "{name}: {}", text(&out));
        }
        let _ = std::fs::remove_dir_all(&slots); // best-effort: scratch
        return;
    }
    let out = Command::new("sh")
        .args(["-c", "trap '' HUP INT; exec \"$0\" --exact \"$1\""])
        .arg(std::env::current_exe().expect("this test binary"))
        .arg(NAME)
        .env(INNER, "1")
        .output()
        .expect("sh");
    let said = text(&out);
    assert!(out.status.success(), "{said}");
    // A filter that matches nothing also exits 0.
    assert!(said.contains("1 passed"), "{said}");
}
