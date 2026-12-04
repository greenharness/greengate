//! The held marker (amont host-slot-admission t10, t15): what
//! [`HELD_ENV`](crate::HELD_ENV) must say before a process skips the queue
//! for a slot its ancestor holds.
//!
//! A real holder exports `held:<lease>`, its [`Lease`](crate::Lease) id
//! (`<pid>-<seq>`), and a child inherits it unchanged. This module is the one
//! reader both greengate and relais call. It answers [`Marker::Held`] only
//! when a holder record names that lease, its writer is alive, and its slot is
//! locked. Anything else is [`Marker::Refused`]: the command queues like an
//! unmarked one, with one stderr line ([`refused_line`]) and one journal row
//! ([`MarkerLog::record`]).
//!
//! The check stops careless and habitual use, not a determined agent: the
//! holder records are readable, so a live lease id can be copied. Nothing
//! secret is added, deliberately (t10's threat model).

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{
    append_journal, cwd_repo, escape, now_ms, platform, raw, repo_field, session_id, Holder,
};

/// The prefix of the marker a holder exports: `held:<lease>`.
pub const MARKER_PREFIX: &str = "held:";

/// The marker a crate before [`LEASE_WRITER_SINCE`] exports: no lease named.
const BARE: &str = "held";

/// The first greengate release whose holders export `held:<lease>` (6.0.0;
/// the 5.6.0 once planned for it never shipped). Before it, a greengate
/// holder exports bare `held`, which the reader refuses (t15 phase 3).
pub(crate) const LEASE_WRITER_SINCE: &str = "6.0";

/// The first relais release whose holders export `held:<lease>` (0.96.0,
/// relais#649). A constant of another tool's line: it never moves, since
/// it names a release already out.
pub(crate) const RELAIS_LEASE_WRITER_SINCE: &str = "0.96";

/// How much of a marker value a line or a row repeats.
const SHOWN_CHARS: usize = 64;

/// What [`HELD_ENV`](crate::HELD_ENV) says about this process.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Marker {
    /// Unset or empty: this process holds nothing, and queues.
    Absent,
    /// An ancestor holds a slot: no second queue. The reader always answers
    /// `bare: false`, since the old bare `held` is refused
    /// ([`Refusal::Bare`]); the field stays until the next major so that no
    /// caller's match breaks. A caller asks [`Marker::is_held`], never
    /// `bare`.
    // holds-until: the next major of this crate drops `bare` (one held state).
    Held { bare: bool },
    /// Set, but naming no live lease: this process queues.
    Refused { given: String, reason: Refusal },
}

impl Marker {
    /// Whether an ancestor holds a slot for this process.
    pub fn is_held(&self) -> bool {
        matches!(self, Marker::Held { .. })
    }
}

/// Why a marker was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The bare `held` a holder exports from before greengate 6.0 or relais
    /// 0.96, the first releases whose holders name their lease.
    Bare,
    /// Neither `held` nor `held:<pid>-<seq>`: `1`, a path, any other text.
    Malformed,
    /// No holder record names the lease.
    UnknownLease,
    /// A record names it, but its writer is gone.
    DeadPid,
    /// A live record names it, but no slot of the lease is locked.
    SlotFree,
    /// A record names it, but does not parse: a real holder's record,
    /// damaged.
    BadRecord,
    /// The slot directory could not be read, or is not this user's.
    Io,
}

impl Refusal {
    /// The journal word: `bare`, `malformed`, `unknown_lease`, `dead_pid`,
    /// `slot_free`, `bad_record`, `io`. A refusal naming a lease in the
    /// records (`dead_pid`, `slot_free`, `bad_record`) is a real child failing
    /// the check; the others are a forged or stale marker, or an unreadable
    /// directory.
    pub fn as_str(self) -> &'static str {
        match self {
            Refusal::Bare => "bare",
            Refusal::Malformed => "malformed",
            Refusal::UnknownLease => "unknown_lease",
            Refusal::DeadPid => "dead_pid",
            Refusal::SlotFree => "slot_free",
            Refusal::BadRecord => "bad_record",
            Refusal::Io => "io",
        }
    }
}

/// `held:<id>`: the marker a holder of the lease `id` exports.
pub fn held_value(id: &str) -> String {
    format!("{MARKER_PREFIX}{id}")
}

/// This process's marker, read from [`HELD_ENV`](crate::HELD_ENV) against
/// [`dir`](crate::dir). Reads the slot files every call: a caller that asks
/// more than once keeps the first answer.
pub fn held_marker() -> Marker {
    held_marker_in(&crate::dir(), std::env::var_os(crate::HELD_ENV).as_deref())
}

/// [`held_marker`] for a given directory and value: the seam tests use.
pub fn held_marker_in(dir: &Path, given: Option<&OsStr>) -> Marker {
    let Some(given) = given.filter(|v| !v.is_empty()) else {
        return Marker::Absent;
    };
    let text = given.to_string_lossy();
    let refuse = |reason| Marker::Refused {
        given: text.clone().into_owned(),
        reason,
    };
    if text == BARE {
        return refuse(Refusal::Bare);
    }
    let Some(id) = text.strip_prefix(MARKER_PREFIX).filter(|id| lease_id(id)) else {
        return refuse(Refusal::Malformed);
    };
    match live(dir, id) {
        Ok(()) => Marker::Held { bare: false },
        Err(reason) => refuse(reason),
    }
}

/// Characters a terminal must not receive raw: controls, and the invisible
/// format characters of the shared table ([`crate::is_invisible_format`]).
fn needs_escape(c: char) -> bool {
    c.is_control() || crate::is_invisible_format(c)
}

/// `<pid>-<seq>`: two runs of ASCII digits joined by one dash.
fn lease_id(id: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    id.split_once('-')
        .is_some_and(|(pid, seq)| digits(pid) && digits(seq))
}

/// Whether the lease `id` is live in `dir`: a `holders/slot-N.who` record
/// names it and its writer is alive, and one of its slots is locked. The
/// slots are probed under the admission lock, so a probe never races an
/// admission; when that lock is busy, a live record suffices, as
/// [`status_in_on`](crate::status_in_on) allows. The directory is checked,
/// never made. The `admission` file is never removed once created, so when
/// it is absent nothing can be admitting and the slots are probed directly.
/// A record that does not parse is skipped, as `read_holders` (the rule
/// `status` reads holders by) skips it.
fn live(dir: &Path, id: &str) -> Result<(), Refusal> {
    platform::check_private(dir).map_err(|_| Refusal::Io)?;
    let entries = match fs::read_dir(dir.join("holders")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(Refusal::UnknownLease),
        Err(_) => return Err(Refusal::Io),
    };
    let mut slots = Vec::new();
    let mut dead = false;
    let mut bad = false;
    for entry in entries {
        let entry = entry.map_err(|_| Refusal::Io)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(index) = name
            .strip_prefix("slot-")
            .and_then(|rest| rest.strip_suffix(".who"))
            .and_then(|index| index.parse::<u32>().ok())
        else {
            continue;
        };
        // A record removed meanwhile (a release) is skipped; a rename writes
        // a new record with the same id through a rename, so it never reads
        // half-written. Any other read error is an unreadable directory.
        let text = match fs::read_to_string(entry.path()) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return Err(Refusal::Io),
        };
        if raw(&text, "lease").as_deref() != Some(id) {
            continue;
        }
        // A record naming the lease that does not parse is skipped, as
        // `read_holders` skips it, so another live record of the same lease
        // still answers; with none, the refusal names it.
        let Some(holder) = Holder::from_json(&text) else {
            bad = true;
            continue;
        };
        if platform::alive(holder.pid) {
            slots.push(index);
        } else {
            dead = true;
        }
    }
    if slots.is_empty() {
        return Err(if bad {
            Refusal::BadRecord
        } else if dead {
            Refusal::DeadPid
        } else {
            Refusal::UnknownLease
        });
    }
    let admission = dir.join("admission");
    let _admission = if admission.exists() {
        match platform::try_lock(&admission) {
            Ok(Some(lock)) => Some(lock),
            // An admission in progress: the live record is the answer.
            Ok(None) => return Ok(()),
            Err(_) => return Err(Refusal::Io),
        }
    } else {
        None
    };
    let locked = slots
        .iter()
        .any(|index| platform::is_locked(&dir.join(format!("slot-{index}"))) == Some(true));
    if locked {
        Ok(())
    } else {
        Err(Refusal::SlotFree)
    }
}

/// Once per log, the journal row a marker leaves. One run keeps one log, on
/// its settings (greengate) or in a `static` (relais), and passes it to every
/// call, so a refusal seen by many checks or call sites is said and counted
/// once; a test builds its own.
#[derive(Debug, Default)]
pub struct MarkerLog {
    said: AtomicBool,
}

impl MarkerLog {
    /// An empty log, meant for a `static` or a field of the run's settings:
    /// the first refusal it records says its line, later ones say nothing.
    pub const fn new() -> MarkerLog {
        MarkerLog {
            said: AtomicBool::new(false),
        }
    }

    /// Append the row `marker` leaves in `dir`'s `waits.jsonl`, the first
    /// time only; `true` when this call wrote it, so the caller prints its
    /// line then. A refused marker writes `marker_refused` with its `reason`;
    /// a `Held { bare: true }`, which the reader no longer returns, writes
    /// `marker_bare` with none (6.0 to 6.1 wrote it for t15's phase-3 gate,
    /// and [`refused_line`] has no line for it); any other marker writes
    /// nothing. Best-effort, as every journal row.
    ///
    /// The row has no `waited_ms` (wait readers select `has("waited_ms")`,
    /// as with `released` rows), and carries `ppid`, beside the value, cut to
    /// 64 characters and JSON-escaped:
    /// `{"at_ms":…,"tool":…,"pid":…,"ppid":…,"session":…,"marker":…,"reason":…,"outcome":"marker_refused"}`.
    pub fn record(&self, dir: &Path, tool: &str, marker: &Marker) -> bool {
        let line = match marker {
            Marker::Refused { given, reason } => (given.as_str(), Some(*reason), "marker_refused"),
            // holds-until: the next major drops `Held::bare`, and this arm.
            Marker::Held { bare: true } => (BARE, None, "marker_bare"),
            Marker::Absent | Marker::Held { bare: false } => return false,
        };
        if self.said.swap(true, Ordering::SeqCst) {
            return false;
        }
        let (given, reason, outcome) = line;
        append_journal(dir, &row(tool, given, reason, outcome));
        true
    }
}

/// One marker row; see [`MarkerLog::record`].
fn row(tool: &str, given: &str, reason: Option<Refusal>, outcome: &str) -> String {
    let session = session_id();
    let session = if session.is_empty() {
        String::new()
    } else {
        format!(",\"session\":\"{}\"", escape(&session))
    };
    let ppid = parent_id().map_or(String::new(), |p| format!(",\"ppid\":{p}"));
    let reason = reason.map_or(String::new(), |r| format!(",\"reason\":\"{}\"", r.as_str()));
    let shown: String = given.chars().take(SHOWN_CHARS).collect();
    let repo = repo_field(&cwd_repo());
    format!(
        "{{\"at_ms\":{},\"tool\":\"{}\",\"pid\":{}{ppid}{session}{repo},\"marker\":\"{}\"{reason},\"outcome\":\"{outcome}\"}}\n",
        now_ms(),
        escape(tool),
        std::process::id(),
        escape(&shown),
    )
}

#[cfg(unix)]
fn parent_id() -> Option<u32> {
    Some(std::os::unix::process::parent_id())
}

#[cfg(not(unix))]
fn parent_id() -> Option<u32> {
    None
}

/// The two lines `bin` prints for a refused marker, or `None` for any other:
/// what was refused and why, then what to do.
///
/// ```text
/// greengate: GREENHARNESS_HOST_SLOT=1 names no live lease (malformed); queueing
///   unset it; only a slot holder sets it
/// ```
///
/// A hint that points at a survey names `{bin} slots`, so this is right only
/// for a `bin` that has a `slots` subcommand (greengate). Any other caller
/// uses [`refused_line_with`], which takes its own survey command, or none.
pub fn refused_line(bin: &str, marker: &Marker) -> Option<String> {
    refused_line_with(bin, Some(&format!("{bin} slots")), marker)
}

/// [`refused_line`] for a caller that names its own survey command: `survey`
/// ends the `bare`, `dead_pid`, `slot_free`, `io` and `bad_record` hints as
/// `; see: <survey>`, and with `None` (or a blank command) those hints are
/// the reason alone. A tool's messages name only its own commands (decisions
/// ADR-0073), so a caller with no survey of the slot holders passes `None`:
///
/// ```text
/// relais: GREENHARNESS_HOST_SLOT=held:9-0 names no live lease (dead_pid); queueing
///   its holder has ended
/// ```
///
/// The `bare` hint still names greengate and relais releases; that is a
/// version fact, not a command. `survey` is the caller's own text, normally a
/// fixed command, and is printed as given.
///
/// The control and invisible format characters of the value are escaped
/// first, then it is cut to 64 characters, so a hand-set value can neither
/// drive the terminal nor push the hint out of view.
pub fn refused_line_with(bin: &str, survey: Option<&str>, marker: &Marker) -> Option<String> {
    let Marker::Refused { given, reason } = marker else {
        return None;
    };
    let mut shown = String::new();
    let mut width = 0;
    for c in given.chars() {
        let escaped: Vec<char> = if needs_escape(c) {
            c.escape_default().collect()
        } else {
            vec![c]
        };
        if width + escaped.len() > SHOWN_CHARS {
            break;
        }
        width += escaped.len();
        shown.extend(escaped);
    }
    let survey = survey.filter(|command| !command.trim().is_empty());
    let see = |why: String| match survey {
        Some(command) => format!("{why}; see: {command}"),
        None => why,
    };
    let hint = match reason {
        Refusal::Bare => see(format!(
            "its holder predates greengate {LEASE_WRITER_SINCE} or relais \
             {RELAIS_LEASE_WRITER_SINCE}"
        )),
        Refusal::DeadPid | Refusal::SlotFree => see("its holder has ended".to_string()),
        Refusal::Io => see("cannot read the slot directory".to_string()),
        Refusal::BadRecord => see("its holder record is damaged".to_string()),
        Refusal::Malformed | Refusal::UnknownLease => {
            "unset it; only a slot holder sets it".to_string()
        }
    };
    Some(format!(
        "{bin}: {}={shown} names no live lease ({}); queueing\n  {hint}",
        crate::HELD_ENV,
        reason.as_str()
    ))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::{Sizing, Waiter};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "greenharness-marker-{name}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir); // best-effort: a leftover of an earlier run
        fs::create_dir_all(dir.join("holders")).unwrap();
        fs::create_dir_all(dir.join("queue")).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        dir
    }

    fn read(dir: &Path, given: &str) -> Marker {
        held_marker_in(dir, Some(OsStr::new(given)))
    }

    /// A real lease taken in `dir`: its records name its id.
    fn take(dir: &Path) -> crate::Lease {
        let mut waiter =
            Waiter::new_in(dir, Sizing::Fixed(2), 1, Holder::here("test", "marker")).unwrap();
        match waiter.poll().unwrap() {
            crate::Poll::Granted(lease) => lease,
            other => panic!("not granted: {other:?}"),
        }
    }

    fn refused(reason: Refusal) -> impl Fn(&Marker) -> bool {
        move |m| matches!(m, Marker::Refused { reason: r, .. } if *r == reason)
    }

    #[test]
    fn a_live_lease_is_held() {
        let dir = scratch("live");
        let lease = take(&dir);
        assert_eq!(read(&dir, &lease.marker()), Marker::Held { bare: false });
        assert!(lease.marker().starts_with("held:"));
        assert_eq!(lease.marker(), held_value(lease.id()));
        drop(lease);
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_released_lease_is_refused() {
        let dir = scratch("released");
        let lease = take(&dir);
        let marker = lease.marker();
        drop(lease);
        // The release removes the record: no record names it any more.
        assert!(refused(Refusal::UnknownLease)(&read(&dir, &marker)));
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_record_whose_writer_is_dead_is_refused() {
        let dir = scratch("dead");
        // pid 0x7fff_fff0 is never a live process.
        let holder = Holder {
            pid: 0x7fff_fff0,
            ..Holder::here("test", "x")
        };
        fs::write(
            dir.join("holders/slot-0.who"),
            holder.to_json_with(Some("7-0")),
        )
        .unwrap();
        assert!(refused(Refusal::DeadPid)(&read(&dir, "held:7-0")));
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_live_record_whose_slot_is_free_is_refused() {
        let dir = scratch("free");
        // A record this live process wrote, with no flock on slot-1.
        fs::write(
            dir.join("holders/slot-1.who"),
            Holder::here("test", "x").to_json_with(Some("8-0")),
        )
        .unwrap();
        fs::write(dir.join("slot-1"), "").unwrap();
        assert!(refused(Refusal::SlotFree)(&read(&dir, "held:8-0")));
        // An admission in progress: the live record suffices.
        fs::write(dir.join("admission"), "").unwrap();
        let busy = platform::try_lock(&dir.join("admission")).unwrap().unwrap();
        assert_eq!(read(&dir, "held:8-0"), Marker::Held { bare: false });
        drop(busy);
        assert!(refused(Refusal::SlotFree)(&read(&dir, "held:8-0")));
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn forged_and_odd_values_are_refused() {
        let dir = scratch("forged");
        let _lease = take(&dir);
        for given in [
            "1", "/tmp/x", "held:", "held:x y", "held:1-", "held:-1", "HELD",
        ] {
            assert!(refused(Refusal::Malformed)(&read(&dir, given)), "{given}");
        }
        assert!(refused(Refusal::UnknownLease)(&read(&dir, "held:1-999999")));
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn unset_and_empty_are_absent() {
        let dir = scratch("absent");
        assert_eq!(held_marker_in(&dir, None), Marker::Absent);
        assert_eq!(read(&dir, ""), Marker::Absent);
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn bare_held_is_refused() {
        let dir = scratch("bare");
        let bare = read(&dir, "held");
        assert!(refused(Refusal::Bare)(&bare));
        let line = refused_line("greengate", &bare).unwrap();
        assert!(
            line.contains("predates greengate 6.0 or relais 0.96; see: greengate slots"),
            "{line}"
        );
        let log = MarkerLog::new();
        assert!(log.record(&dir, "greengate", &bare));
        assert!(!log.record(&dir, "greengate", &bare));
        let journal = fs::read_to_string(dir.join("waits.jsonl")).unwrap();
        assert_eq!(journal.lines().count(), 1, "{journal}");
        assert!(journal.contains("\"reason\":\"bare\""), "{journal}");
        assert_eq!(
            raw(&journal, "repo").map(|r| crate::unescape(&r)),
            Some(crate::cwd_repo()),
            "{journal}"
        );
        assert!(
            journal.contains("\"outcome\":\"marker_refused\""),
            "{journal}"
        );
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_directory_that_is_not_private_is_refused() {
        let dir = scratch("open");
        let lease = take(&dir);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(refused(Refusal::Io)(&read(&dir, &lease.marker())));
        assert!(refused(Refusal::Io)(&read(
            &dir.join("missing"),
            "held:1-0"
        )));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        drop(lease);
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn the_reader_creates_nothing() {
        let dir = scratch("nothing");
        fs::write(
            dir.join("holders/slot-0.who"),
            Holder::here("test", "x").to_json_with(Some("9-0")),
        )
        .unwrap();
        let _ = read(&dir, "held:9-0");
        assert!(!dir.join("admission").exists());
        assert!(!dir.join("slot-0").exists());
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_refusal_is_journalled_once_per_log() {
        let dir = scratch("row");
        let marker = read(&dir, "1");
        let log = MarkerLog::new();
        assert!(log.record(&dir, "greengate", &marker));
        assert!(!log.record(&dir, "greengate", &marker));
        assert!(!MarkerLog::new().record(&dir, "greengate", &Marker::Absent));
        let journal = fs::read_to_string(dir.join("waits.jsonl")).unwrap();
        let rows: Vec<&str> = journal.lines().collect();
        assert_eq!(rows.len(), 1, "{journal}");
        let row = rows[0];
        assert!(row.starts_with("{\"at_ms\":"), "{row}");
        assert!(!row.contains("waited_ms"), "{row}");
        assert!(row.contains("\"ppid\":"), "{row}");
        assert!(row.contains("\"marker\":\"1\""), "{row}");
        assert!(row.contains("\"reason\":\"malformed\""), "{row}");
        assert!(row.ends_with("\"outcome\":\"marker_refused\"}"), "{row}");
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_held_bare_marker_is_journalled_once_per_log() {
        let dir = scratch("bare-row");
        let bare = Marker::Held { bare: true };
        let log = MarkerLog::new();
        assert!(log.record(&dir, "greengate", &bare));
        assert!(!log.record(&dir, "greengate", &bare));
        assert_eq!(refused_line("greengate", &bare), None, "no line for it");
        let live = Marker::Held { bare: false };
        assert!(!MarkerLog::new().record(&dir, "greengate", &live));
        let journal = fs::read_to_string(dir.join("waits.jsonl")).unwrap();
        let rows: Vec<&str> = journal.lines().collect();
        assert_eq!(rows.len(), 1, "{journal}");
        let row = rows[0];
        assert!(row.starts_with("{\"at_ms\":"), "{row}");
        assert!(!row.contains("waited_ms"), "{row}");
        assert!(!row.contains("\"reason\""), "{row}");
        assert!(row.contains("\"marker\":\"held\""), "{row}");
        assert!(row.ends_with("\"outcome\":\"marker_bare\"}"), "{row}");
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_hostile_value_is_escaped_and_cut() {
        let dir = scratch("hostile");
        let given = format!("x\u{1b}[2J\r\n{}", "é".repeat(80));
        let marker = read(&dir, &given);
        let line = refused_line("greengate", &marker).unwrap();
        let first = line.lines().next().unwrap();
        assert!(
            !first.contains('\u{1b}') && !first.contains('\r'),
            "{first:?}"
        );
        assert!(first.contains("x\\u{1b}[2J\\r\\n"), "{first}");
        assert_eq!(line.lines().count(), 2, "{line}");
        assert!(line.lines().nth(1).unwrap().chars().count() <= 80);
        MarkerLog::new().record(&dir, "greengate", &marker);
        let journal = fs::read_to_string(dir.join("waits.jsonl")).unwrap();
        assert!(!journal.trim_end().contains('\u{1b}'), "{journal:?}");
        assert!(journal.contains("\\u001b"), "{journal}");
        assert_eq!(journal.lines().count(), 1);
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_damaged_record_of_the_lease_is_refused_by_name() {
        let dir = scratch("damaged");
        fs::write(dir.join("holders/slot-0.who"), "{\"lease\":\"5-0\",").unwrap();
        assert!(refused(Refusal::BadRecord)(&read(&dir, "held:5-0")));
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn a_damaged_record_beside_a_live_one_still_answers() {
        let dir = scratch("damaged-live");
        let lease = take(&dir);
        fs::write(
            dir.join("holders/slot-1.who"),
            format!("{{\"lease\":\"{}\",", lease.id()),
        )
        .unwrap();
        assert_eq!(read(&dir, &lease.marker()), Marker::Held { bare: false });
        drop(lease);
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn bidirectional_and_zero_width_marks_are_escaped() {
        let dir = scratch("bidi");
        let marker = read(&dir, "a\u{202E}b\u{200B}c\u{FEFF}");
        let line = refused_line("greengate", &marker).unwrap();
        let first = line.lines().next().unwrap();
        for raw in ['\u{202E}', '\u{200B}', '\u{FEFF}'] {
            assert!(!first.contains(raw), "{first:?}");
        }
        assert!(first.contains("\\u{202e}"), "{first}");
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    /// f41: the marker escapes every range of the shared table.
    #[test]
    fn separators_and_tag_characters_are_escaped() {
        let dir = scratch("tags");
        let marker = read(&dir, "a\u{2028}b\u{202E}c\u{FEFF}d\u{E0041}");
        let line = refused_line("greengate", &marker).unwrap();
        let first = line.lines().next().unwrap();
        for raw in ['\u{2028}', '\u{202E}', '\u{FEFF}', '\u{E0041}'] {
            assert!(!line.contains(raw), "{line:?}");
        }
        for shown in ["\\u{2028}", "\\u{202e}", "\\u{feff}", "\\u{e0041}"] {
            assert!(first.contains(shown), "{first}");
        }
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    /// A long run of tag characters is cut at 64 shown characters, on a
    /// whole escape.
    #[test]
    fn a_run_of_tag_characters_is_cut_on_a_whole_escape() {
        let dir = scratch("tag-run");
        let marker = read(&dir, &"\u{E0041}".repeat(100));
        let line = refused_line("greengate", &marker).unwrap();
        let shown = line
            .split("GREENHARNESS_HOST_SLOT=")
            .nth(1)
            .and_then(|rest| rest.split(" names no live lease").next())
            .unwrap();
        assert!(shown.chars().count() <= 64, "{shown}");
        assert!(!shown.contains('\u{E0041}'), "{shown}");
        assert_eq!(shown, "\\u{e0041}".repeat(shown.len() / 9), "{shown}");
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn the_shown_value_never_passes_64_characters() {
        let dir = scratch("width");
        let marker = read(&dir, &"\u{1b}".repeat(40));
        let line = refused_line("greengate", &marker).unwrap();
        let shown = line
            .split("GREENHARNESS_HOST_SLOT=")
            .nth(1)
            .and_then(|rest| rest.split(" names no live lease").next())
            .unwrap();
        assert!(shown.chars().count() <= 64, "{shown}");
        assert!(shown.ends_with('}'), "an escape is never cut: {shown}");
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }

    #[test]
    fn every_hint_fits_80_columns() {
        for reason in [
            Refusal::Bare,
            Refusal::Malformed,
            Refusal::UnknownLease,
            Refusal::DeadPid,
            Refusal::SlotFree,
            Refusal::BadRecord,
            Refusal::Io,
        ] {
            let marker = Marker::Refused {
                given: "1".into(),
                reason,
            };
            let line = refused_line("greengate", &marker).unwrap();
            let hint = line.lines().nth(1).unwrap();
            assert!(hint.chars().count() <= 80, "{hint}");
            assert!(line.contains(reason.as_str()), "{line}");
            let line = refused_line_with("relais", None, &marker).unwrap();
            assert!(line.lines().nth(1).unwrap().chars().count() <= 80, "{line}");
        }
        assert_eq!(refused_line("greengate", &Marker::Absent), None);
    }

    const EVERY_REFUSAL: [Refusal; 7] = [
        Refusal::Bare,
        Refusal::Malformed,
        Refusal::UnknownLease,
        Refusal::DeadPid,
        Refusal::SlotFree,
        Refusal::BadRecord,
        Refusal::Io,
    ];

    fn refused_as(bin: &str, survey: Option<&str>, reason: Refusal) -> String {
        let marker = Marker::Refused {
            given: "x".into(),
            reason,
        };
        refused_line_with(bin, survey, &marker).unwrap()
    }

    #[test]
    fn a_caller_with_no_survey_names_no_command() {
        assert_eq!(
            refused_as("relais", None, Refusal::Bare),
            "relais: GREENHARNESS_HOST_SLOT=x names no live lease (bare); queueing\n  \
             its holder predates greengate 6.0 or relais 0.96"
        );
        for reason in EVERY_REFUSAL {
            let line = refused_as("relais", None, reason);
            assert!(line.starts_with("relais: "), "{line}");
            assert!(!line.contains("see:"), "{line}");
            let hint = line.lines().nth(1).unwrap();
            let expected = match reason {
                Refusal::Bare => "  its holder predates greengate 6.0 or relais 0.96",
                Refusal::DeadPid | Refusal::SlotFree => "  its holder has ended",
                Refusal::Io => "  cannot read the slot directory",
                Refusal::BadRecord => "  its holder record is damaged",
                Refusal::Malformed | Refusal::UnknownLease => {
                    "  unset it; only a slot holder sets it"
                }
            };
            assert_eq!(hint, expected);
        }
    }

    #[test]
    fn a_caller_names_its_own_survey() {
        for reason in EVERY_REFUSAL {
            let hint = refused_as("x", Some("x y"), reason);
            let hint = hint.lines().nth(1).unwrap();
            match reason {
                Refusal::Bare
                | Refusal::DeadPid
                | Refusal::SlotFree
                | Refusal::Io
                | Refusal::BadRecord => assert!(hint.ends_with("; see: x y"), "{hint}"),
                Refusal::Malformed | Refusal::UnknownLease => {
                    assert_eq!(hint, "  unset it; only a slot holder sets it")
                }
            }
        }
    }

    #[test]
    fn a_blank_survey_is_no_survey() {
        for reason in EVERY_REFUSAL {
            for blank in ["", "  "] {
                assert_eq!(
                    refused_as("relais", Some(blank), reason),
                    refused_as("relais", None, reason)
                );
            }
        }
    }

    #[test]
    fn refused_line_names_the_callers_slots() {
        for reason in EVERY_REFUSAL {
            let marker = Marker::Refused {
                given: "x".into(),
                reason,
            };
            assert_eq!(
                refused_line("greengate", &marker),
                refused_line_with("greengate", Some("greengate slots"), &marker)
            );
        }
    }

    #[test]
    fn the_check_is_cheap() {
        let dir = scratch("cheap");
        let lease = take(&dir);
        let marker = lease.marker();
        let mut times: Vec<_> = (0..100)
            .map(|_| {
                let start = std::time::Instant::now();
                assert!(read(&dir, &marker).is_held());
                start.elapsed()
            })
            .collect();
        times.sort();
        let median = times[50];
        eprintln!("held_marker_in median {median:?} over 100 calls");
        assert!(median < std::time::Duration::from_millis(5), "{median:?}");
        drop(lease);
        let _ = fs::remove_dir_all(&dir); // best-effort: scratch
    }
}
