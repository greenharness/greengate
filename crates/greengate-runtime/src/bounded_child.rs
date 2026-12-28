//! Run a child process under a deadline and a capture limit.
//!
//! The child leads its own process group, so a deadline or an overflow kills
//! the child and every descendant with it. Stdout and stderr are drained on
//! their own threads while the caller's thread polls `try_wait`, so a child
//! that fills one pipe while the other is quiet cannot deadlock. The deadline
//! covers both the child's exit and end-of-file on both pipes: a descendant
//! that outlives the leader and holds a pipe open cannot extend the call.
//!
//! A timeout or an overflow is reported as such, with whatever was captured
//! up to that point. It is never an exit status, so a caller cannot parse a
//! truncated stream as a success.

use crate::posix_signal::{kill_process_group, SIGKILL, SIGTERM};
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often the caller's thread looks at the child and the readers.
const POLL: Duration = Duration::from_millis(5);
/// How long a group gets between SIGTERM and SIGKILL, and how long the
/// readers get to see end-of-file once it is dead.
const GRACE: Duration = Duration::from_millis(200);
const CHUNK: usize = 8 * 1024;

/// What the child reads on standard input.
#[derive(Debug, Clone, Copy)]
pub enum Stdin<'a> {
    /// `/dev/null`.
    Null,
    /// These bytes, written on a separate thread, then end-of-file. A child
    /// that stops reading early is not an error.
    Bytes(&'a [u8]),
}

/// The limits one call enforces.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Wall-clock bound on exit and on end-of-file of both streams.
    pub deadline: Duration,
    /// Most bytes kept per stream; one byte more is an overflow.
    pub max_stream_bytes: usize,
}

/// What was captured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    /// The child's process id; it has been reaped by the time this is returned.
    pub pid: u32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// How a bounded run ended. Only [`ChildRead::Exited`] is a complete read.
#[derive(Debug)]
pub enum ChildRead {
    /// The child exited and both streams reached end-of-file within limits.
    Exited {
        status: ExitStatus,
        captured: Captured,
    },
    /// The deadline passed first; the group was killed. The capture is partial.
    TimedOut(Captured),
    /// A stream exceeded `max_stream_bytes`; the group was killed. The
    /// capture is truncated at the limit.
    Overflowed(Captured),
}

struct Stream {
    bytes: Mutex<Vec<u8>>,
    finished: AtomicBool,
}

impl Stream {
    fn take(&self) -> Vec<u8> {
        std::mem::take(
            &mut *self
                .bytes
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }
}

struct Reader {
    stream: Arc<Stream>,
    handle: JoinHandle<io::Result<()>>,
}

fn drain<R: Read + Send + 'static>(
    mut pipe: R,
    max_bytes: usize,
    overflow: Arc<AtomicBool>,
) -> Reader {
    let stream = Arc::new(Stream {
        bytes: Mutex::new(Vec::new()),
        finished: AtomicBool::new(false),
    });
    let shared = Arc::clone(&stream);
    let handle = std::thread::spawn(move || {
        let mut chunk = [0u8; CHUNK];
        let outcome = loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break Ok(()),
                Ok(read_len) => {
                    let mut bytes = shared
                        .bytes
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let room = max_bytes.saturating_sub(bytes.len());
                    bytes.extend_from_slice(&chunk[..read_len.min(room)]);
                    if read_len > room {
                        overflow.store(true, Ordering::SeqCst);
                        break Ok(());
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => break Err(e),
            }
        };
        shared.finished.store(true, Ordering::SeqCst);
        outcome
    });
    Reader { stream, handle }
}

/// Spawn `command` in its own process group and read it to the end under
/// `limits`.
///
/// `command`'s stdin, stdout and stderr are replaced. Returns `Err` when the
/// child cannot be spawned, a pipe fails to read, or its stdin fails to write
/// for a reason other than the child closing it; in every case the group has
/// been killed and the child reaped before returning.
///
/// Blocks the caller for at most `limits.deadline` plus a grace of a few
/// hundred milliseconds. A descendant that leaves the group (`setsid`) keeps
/// its pipe and is not killed; the call still returns at the deadline, and
/// its reader thread ends when that descendant closes the pipe.
pub fn run(command: &mut Command, stdin: Stdin<'_>, limits: Limits) -> io::Result<ChildRead> {
    run_with_grace(command, stdin, limits, GRACE)
}

/// [`run`], with `grace` between SIGTERM and SIGKILL when the group is killed:
/// for a child that has cleanup of its own to do on SIGTERM.
pub(crate) fn run_with_grace(
    command: &mut Command,
    stdin: Stdin<'_>,
    limits: Limits,
    grace: Duration,
) -> io::Result<ChildRead> {
    let started = Instant::now();
    command
        .stdin(match stdin {
            Stdin::Null => Stdio::null(),
            Stdin::Bytes(_) => Stdio::piped(),
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = command.spawn()?;
    let pid = child.id();

    let overflow = Arc::new(AtomicBool::new(false));
    let readers = match (child.stdout.take(), child.stderr.take()) {
        (Some(stdout_pipe), Some(stderr_pipe)) => [
            drain(stdout_pipe, limits.max_stream_bytes, Arc::clone(&overflow)),
            drain(stderr_pipe, limits.max_stream_bytes, Arc::clone(&overflow)),
        ],
        _ => {
            terminate(&mut child, pid, grace);
            return Err(io::Error::other("child pipes were not created"));
        }
    };
    let writer = match (stdin, child.stdin.take()) {
        (Stdin::Bytes(bytes), Some(mut pipe)) => {
            let bytes = bytes.to_vec();
            Some(std::thread::spawn(move || pipe.write_all(&bytes)))
        }
        (Stdin::Null, _) | (Stdin::Bytes(_), None) => None,
    };

    let polled = match poll(&mut child, &readers, &overflow, started + limits.deadline) {
        Ok(polled) => polled,
        Err(e) => {
            terminate(&mut child, pid, grace);
            return Err(e);
        }
    };
    let (status, overflowed) = match polled {
        Polled::Done(status) => (Some(status), false),
        Polled::Overflow => (None, true),
        Polled::Deadline => (None, false),
    };
    if status.is_none() {
        terminate(&mut child, pid, grace);
    }
    let grace_end = Instant::now() + GRACE;
    while Instant::now() < grace_end && !readers.iter().all(finished) {
        std::thread::sleep(POLL);
    }

    let mut read_error = None;
    let mut streams = Vec::new();
    for Reader { stream, handle } in readers {
        // A reader still blocked on a pipe an escaped descendant holds is
        // left to end on its own; its bytes so far are still in `stream`.
        if handle.is_finished() {
            if let Ok(Err(e)) = handle.join() {
                read_error.get_or_insert(e);
            }
        }
        streams.push(stream);
    }
    let mut write_error = None;
    if let Some(handle) = writer {
        if handle.is_finished() {
            match handle.join() {
                Ok(Err(e)) if e.kind() != io::ErrorKind::BrokenPipe => write_error = Some(e),
                Ok(_) | Err(_) => {}
            }
        }
    }
    let captured = Captured {
        pid,
        stdout: streams[0].take(),
        stderr: streams[1].take(),
    };
    if let Some(e) = read_error.or(write_error) {
        return Err(e);
    }
    Ok(match status {
        Some(status) => ChildRead::Exited { status, captured },
        None if overflowed => ChildRead::Overflowed(captured),
        None => ChildRead::TimedOut(captured),
    })
}

fn finished(reader: &Reader) -> bool {
    reader.stream.finished.load(Ordering::SeqCst)
}

enum Polled {
    Done(ExitStatus),
    Overflow,
    Deadline,
}

fn poll(
    child: &mut Child,
    readers: &[Reader; 2],
    overflow: &AtomicBool,
    deadline: Instant,
) -> io::Result<Polled> {
    let mut status = None;
    loop {
        if overflow.load(Ordering::SeqCst) {
            return Ok(Polled::Overflow);
        }
        if status.is_none() {
            status = child.try_wait()?;
        }
        if let Some(status) = status {
            if readers.iter().all(finished) {
                return Ok(Polled::Done(status));
            }
        }
        if Instant::now() >= deadline {
            return Ok(Polled::Deadline);
        }
        std::thread::sleep(POLL);
    }
}

/// Kill the child's whole group (SIGTERM, then SIGKILL after a grace) and
/// reap the child.
fn terminate(child: &mut Child, pgid: u32, grace: Duration) {
    kill_process_group(pgid, SIGTERM);
    // The leader is not reaped during the grace: a reaped leader frees its pid,
    // and with it the pgid, for reuse before SIGKILL is sent. An exited,
    // unreaped leader keeps the group's id reserved.
    std::thread::sleep(grace);
    // Descendants may have ignored SIGTERM even when the leader exited.
    kill_process_group(pgid, SIGKILL);
    // Reaps, or returns the status a `try_wait` already collected.
    let _ = child.wait(); // the child is dead after SIGKILL; a wait error leaves nothing to reap
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    fn limits(deadline_ms: u64) -> Limits {
        Limits {
            deadline: Duration::from_millis(deadline_ms),
            max_stream_bytes: 1 << 20,
        }
    }

    fn alive(pid: u32) -> bool {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    #[test]
    fn bounded_child_times_out_and_the_child_is_gone() {
        let started = Instant::now();
        let read = run(&mut sh("sleep 30"), Stdin::Null, limits(300)).unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
        let ChildRead::TimedOut(captured) = read else {
            panic!("expected a timeout, got {read:?}");
        };
        assert!(!alive(captured.pid), "the child was reaped");
    }

    #[test]
    fn bounded_child_captures_more_than_a_pipe_buffer() {
        let read = run(
            &mut sh("yes a | head -c 200000"),
            Stdin::Null,
            limits(10_000),
        )
        .unwrap();
        let ChildRead::Exited { status, captured } = read else {
            panic!("expected an exit, got {read:?}");
        };
        assert!(status.success());
        assert_eq!(captured.stdout.len(), 200_000);
    }

    #[test]
    fn bounded_child_ends_at_the_deadline_when_a_grandchild_holds_the_pipe() {
        let started = Instant::now();
        let read = run(&mut sh("sleep 30 & echo hi"), Stdin::Null, limits(400)).unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
        let ChildRead::TimedOut(captured) = read else {
            panic!("expected a timeout, got {read:?}");
        };
        assert_eq!(captured.stdout, b"hi\n");
    }

    #[test]
    fn bounded_child_marks_overflow_as_a_failed_read() {
        let small = Limits {
            deadline: Duration::from_secs(10),
            max_stream_bytes: 1000,
        };
        let read = run(&mut sh("yes a | head -c 100000"), Stdin::Null, small).unwrap();
        let ChildRead::Overflowed(captured) = read else {
            panic!("expected an overflow, got {read:?}");
        };
        assert_eq!(captured.stdout.len(), 1000);
    }

    #[test]
    fn bounded_child_feeds_stdin_then_closes_it() {
        let read = run(&mut sh("cat"), Stdin::Bytes(b"abc"), limits(10_000)).unwrap();
        let ChildRead::Exited { captured, .. } = read else {
            panic!("expected an exit, got {read:?}");
        };
        assert_eq!(captured.stdout, b"abc");
    }
}
