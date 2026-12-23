//! Fast-forward the live checkout after a merge (merge-when-green step 6).
//!
//! Fetch `origin`, read the default branch from `origin/HEAD`, and merge
//! `origin/<default>` with `--ff-only`, but only when the checkout is plainly
//! behind: on the default branch, no tracked changes, no merge or rebase in
//! progress, and history that fast-forwards. A dirty, diverged or other-branch
//! checkout is left alone and never resolved here.
//!
//! One obstacle is cleared: an untracked `AGENTS.md` or `CLAUDE.md` that the
//! incoming commits track. It is renamed to `<name>.greengate-bak`, the
//! fast-forward retried, and the backup removed on success or renamed back on
//! failure. A backup name already taken is never overwritten.
//!
//! [`decide`] is the pure calculation; [`fast_forward_live`] is the shell that
//! observes the checkout, runs git through `bounded_child`, and acts.

use crate::bounded_child::{run, ChildRead, Limits, Stdin};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Files an untracked copy of which may block the fast-forward.
const GUARDED_FILES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];
const BACKUP_SUFFIX: &str = ".greengate-bak";
const FETCH_DEADLINE: Duration = Duration::from_secs(60);
const LOCAL_DEADLINE: Duration = Duration::from_secs(15);
const MAX_STREAM_BYTES: usize = 1 << 20;

/// What the shell saw of the checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observed {
    /// The checked-out branch; `None` on a detached HEAD.
    pub current_branch: Option<String>,
    pub default_branch: String,
    /// Tracked files differ from HEAD.
    pub tracked_dirty: bool,
    /// A merge, rebase, cherry-pick or revert is underway.
    pub operation_in_progress: bool,
    /// HEAD is an ancestor of `origin/<default>`.
    pub ff_possible: bool,
    /// Untracked guarded files that the incoming commits track.
    pub untracked_blockers: Vec<String>,
    /// A `<name>.greengate-bak` already exists for one of the blockers.
    pub stale_backup: bool,
}

/// The pure verdict on an [`Observed`] checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    FastForward,
    LeftAlone(String),
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    FastForwarded,
    LeftAlone(String),
}

pub fn decide(seen: &Observed) -> Decision {
    let leave_alone = |reason: String| Decision::LeftAlone(reason);
    if seen.operation_in_progress {
        return leave_alone("merge or rebase in progress".to_string());
    }
    match &seen.current_branch {
        None => return leave_alone("detached HEAD".to_string()),
        Some(branch) if *branch != seen.default_branch => {
            return leave_alone(format!(
                "on branch {branch}, not the default branch {}",
                seen.default_branch
            ));
        }
        Some(_) => {}
    }
    if seen.tracked_dirty {
        return leave_alone("tracked files have uncommitted changes".to_string());
    }
    if !seen.ff_possible {
        return leave_alone("history has diverged from origin".to_string());
    }
    if !seen.untracked_blockers.is_empty() && seen.stale_backup {
        return leave_alone("stale backup".to_string());
    }
    Decision::FastForward
}

/// Make a child that may run git unable to ask a person anything: no
/// terminal, askpass or ssh password prompt can hang it.
pub(crate) fn never_prompt(command: &mut Command) -> &mut Command {
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "true")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
}

/// Why the fast-forward could not be tried or finished. Its text is the
/// [`Outcome::LeftAlone`] reason.
#[derive(Debug)]
enum LiveFfError {
    TimedOut {
        subcommand: String,
    },
    Overflowed {
        subcommand: String,
    },
    NotRun {
        subcommand: String,
        source: std::io::Error,
    },
    GitPath {
        marker: &'static str,
    },
    Status,
    Merge {
        remote_ref: String,
        stderr: String,
    },
    Fetch {
        stderr: String,
    },
    OriginHeadUnset,
    OriginHeadElsewhere {
        head: String,
    },
    Backup {
        name: String,
        source: std::io::Error,
    },
    RemoveBackup {
        backup: PathBuf,
        source: std::io::Error,
    },
    Restore {
        original: PathBuf,
        backup: PathBuf,
        source: std::io::Error,
    },
}

impl std::fmt::Display for LiveFfError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TimedOut { subcommand } => {
                write!(formatter, "git {subcommand} did not finish in time")
            }
            Self::Overflowed { subcommand } => {
                write!(formatter, "git {subcommand} printed too much")
            }
            Self::NotRun { subcommand, source } => {
                write!(formatter, "git {subcommand} did not run: {source}")
            }
            Self::GitPath { marker } => {
                write!(formatter, "git rev-parse --git-path {marker} failed")
            }
            Self::Status => formatter.write_str("git status failed"),
            Self::Merge { remote_ref, stderr } => {
                write!(
                    formatter,
                    "git merge --ff-only {remote_ref} failed: {stderr}"
                )
            }
            Self::Fetch { stderr } => write!(formatter, "git fetch origin failed: {stderr}"),
            Self::OriginHeadUnset => formatter.write_str("origin/HEAD is not set"),
            Self::OriginHeadElsewhere { head } => write!(formatter, "origin/HEAD names {head}"),
            Self::Backup { name, source } => {
                write!(formatter, "could not back up {name}: {source}")
            }
            Self::RemoveBackup { backup, source } => write!(
                formatter,
                "fast-forwarded, but could not remove {}: {source}",
                backup.display()
            ),
            Self::Restore {
                original,
                backup,
                source,
            } => write!(
                formatter,
                "could not restore {} from {}: {source}",
                original.display(),
                backup.display()
            ),
        }
    }
}

impl std::error::Error for LiveFfError {}

struct GitOutput {
    success: bool,
    stdout: String,
    stderr: String,
}

fn git(dir: &Path, args: &[&str], deadline: Duration) -> Result<GitOutput, LiveFfError> {
    let mut command = Command::new("git");
    command.arg("-C").arg(dir).args(args);
    never_prompt(&mut command);
    let limits = Limits {
        deadline,
        max_stream_bytes: MAX_STREAM_BYTES,
    };
    let subcommand = args.first().copied().unwrap_or("").to_string();
    match run(&mut command, Stdin::Null, limits) {
        Ok(ChildRead::Exited { status, captured }) => Ok(GitOutput {
            success: status.success(),
            stdout: String::from_utf8_lossy(&captured.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&captured.stderr).trim().to_string(),
        }),
        Ok(ChildRead::TimedOut(_)) => Err(LiveFfError::TimedOut { subcommand }),
        Ok(ChildRead::Overflowed(_)) => Err(LiveFfError::Overflowed { subcommand }),
        Err(source) => Err(LiveFfError::NotRun { subcommand, source }),
    }
}

fn git_stdout(dir: &Path, args: &[&str]) -> Result<Option<String>, LiveFfError> {
    let output = git(dir, args, LOCAL_DEADLINE)?;
    Ok(output.success.then_some(output.stdout))
}

fn operation_in_progress(dir: &Path) -> Result<bool, LiveFfError> {
    for marker in [
        "MERGE_HEAD",
        "rebase-merge",
        "rebase-apply",
        "CHERRY_PICK_HEAD",
        "REVERT_HEAD",
    ] {
        let Some(path) = git_stdout(dir, &["rev-parse", "--git-path", marker])? else {
            return Err(LiveFfError::GitPath { marker });
        };
        let path = PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            dir.join(path)
        };
        if path.exists() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn observe(dir: &Path, default_branch: &str) -> Result<Observed, LiveFfError> {
    let remote_ref = format!("origin/{default_branch}");
    let current_branch = git_stdout(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    let tracked_dirty = git_stdout(dir, &["status", "--porcelain", "--untracked-files=no"])?
        .ok_or(LiveFfError::Status)?
        .lines()
        .next()
        .is_some();
    let ff_possible = git(
        dir,
        &["merge-base", "--is-ancestor", "HEAD", &remote_ref],
        LOCAL_DEADLINE,
    )?
    .success;
    let mut untracked_blockers = Vec::new();
    for name in GUARDED_FILES {
        if dir.join(name).symlink_metadata().is_err() {
            continue;
        }
        let tracked_here =
            git(dir, &["ls-files", "--error-unmatch", name], LOCAL_DEADLINE)?.success;
        let tracked_there = git(
            dir,
            &["cat-file", "-e", &format!("{remote_ref}:{name}")],
            LOCAL_DEADLINE,
        )?
        .success;
        if !tracked_here && tracked_there {
            untracked_blockers.push(name.to_string());
        }
    }
    let stale_backup = untracked_blockers.iter().any(|name| {
        dir.join(format!("{name}{BACKUP_SUFFIX}"))
            .symlink_metadata()
            .is_ok()
    });
    Ok(Observed {
        current_branch,
        default_branch: default_branch.to_string(),
        tracked_dirty,
        operation_in_progress: operation_in_progress(dir)?,
        ff_possible,
        untracked_blockers,
        stale_backup,
    })
}

fn merge_ff_only(dir: &Path, remote_ref: &str) -> Result<(), LiveFfError> {
    let output = git(dir, &["merge", "--ff-only", remote_ref], LOCAL_DEADLINE)?;
    if output.success {
        Ok(())
    } else {
        Err(LiveFfError::Merge {
            remote_ref: remote_ref.to_string(),
            stderr: output.stderr,
        })
    }
}

/// Fetch, decide, and fast-forward the checkout at `dir`. Anything that stops
/// the fast-forward, including a git failure, is `LeftAlone` with its reason.
pub fn fast_forward_live(dir: &Path) -> Outcome {
    match try_fast_forward(dir) {
        Ok(outcome) => outcome,
        Err(error) => Outcome::LeftAlone(error.to_string()),
    }
}

fn try_fast_forward(dir: &Path) -> Result<Outcome, LiveFfError> {
    let fetch = git(dir, &["fetch", "--quiet", "origin"], FETCH_DEADLINE)?;
    if !fetch.success {
        return Err(LiveFfError::Fetch {
            stderr: fetch.stderr,
        });
    }
    let head = git_stdout(
        dir,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    )?
    .ok_or(LiveFfError::OriginHeadUnset)?;
    let default_branch = head
        .strip_prefix("origin/")
        .ok_or_else(|| LiveFfError::OriginHeadElsewhere { head: head.clone() })?
        .to_string();
    let seen = observe(dir, &default_branch)?;
    match decide(&seen) {
        Decision::LeftAlone(reason) => return Ok(Outcome::LeftAlone(reason)),
        Decision::FastForward => {}
    }
    let remote_ref = format!("origin/{default_branch}");
    if seen.untracked_blockers.is_empty() {
        merge_ff_only(dir, &remote_ref)?;
        return Ok(Outcome::FastForwarded);
    }

    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for name in &seen.untracked_blockers {
        let from = dir.join(name);
        let to = dir.join(format!("{name}{BACKUP_SUFFIX}"));
        if let Err(source) = std::fs::rename(&from, &to) {
            restore(&moved)?;
            return Err(LiveFfError::Backup {
                name: name.clone(),
                source,
            });
        }
        moved.push((from, to));
    }
    if let Err(error) = merge_ff_only(dir, &remote_ref) {
        restore(&moved)?;
        return Err(error);
    }
    for (_, backup) in &moved {
        if let Err(source) = std::fs::remove_file(backup) {
            return Err(LiveFfError::RemoveBackup {
                backup: backup.clone(),
                source,
            });
        }
    }
    Ok(Outcome::FastForwarded)
}

fn restore(moved: &[(PathBuf, PathBuf)]) -> Result<(), LiveFfError> {
    for (original, backup) in moved {
        std::fs::rename(backup, original).map_err(|source| LiveFfError::Restore {
            original: original.clone(),
            backup: backup.clone(),
            source,
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean() -> Observed {
        Observed {
            current_branch: Some("main".into()),
            default_branch: "main".into(),
            tracked_dirty: false,
            operation_in_progress: false,
            ff_possible: true,
            untracked_blockers: Vec::new(),
            stale_backup: false,
        }
    }

    fn reason(seen: &Observed) -> String {
        match decide(seen) {
            Decision::LeftAlone(reason) => reason,
            Decision::FastForward => panic!("expected LeftAlone"),
        }
    }

    #[test]
    fn each_error_prints_the_reason_the_checkout_was_left_alone() {
        let denied = || std::io::Error::other("denied");
        let git = || "fetch".to_string();
        for (error, text) in [
            (
                LiveFfError::TimedOut { subcommand: git() },
                "git fetch did not finish in time",
            ),
            (
                LiveFfError::Overflowed { subcommand: git() },
                "git fetch printed too much",
            ),
            (
                LiveFfError::NotRun {
                    subcommand: git(),
                    source: denied(),
                },
                "git fetch did not run: denied",
            ),
            (
                LiveFfError::GitPath {
                    marker: "MERGE_HEAD",
                },
                "git rev-parse --git-path MERGE_HEAD failed",
            ),
            (LiveFfError::Status, "git status failed"),
            (
                LiveFfError::Merge {
                    remote_ref: "origin/main".into(),
                    stderr: "no".into(),
                },
                "git merge --ff-only origin/main failed: no",
            ),
            (
                LiveFfError::Fetch {
                    stderr: "no".into(),
                },
                "git fetch origin failed: no",
            ),
            (LiveFfError::OriginHeadUnset, "origin/HEAD is not set"),
            (
                LiveFfError::OriginHeadElsewhere {
                    head: "up/main".into(),
                },
                "origin/HEAD names up/main",
            ),
            (
                LiveFfError::Backup {
                    name: "AGENTS.md".into(),
                    source: denied(),
                },
                "could not back up AGENTS.md: denied",
            ),
            (
                LiveFfError::RemoveBackup {
                    backup: "/r/b".into(),
                    source: denied(),
                },
                "fast-forwarded, but could not remove /r/b: denied",
            ),
            (
                LiveFfError::Restore {
                    original: "/r/a".into(),
                    backup: "/r/b".into(),
                    source: denied(),
                },
                "could not restore /r/a from /r/b: denied",
            ),
        ] {
            assert_eq!(error.to_string(), text);
        }
    }

    #[test]
    fn a_git_child_cannot_prompt() {
        let mut command = Command::new("git");
        never_prompt(&mut command);
        let envs: std::collections::HashMap<_, _> = command
            .get_envs()
            .map(|(name, setting)| {
                (
                    name.to_string_lossy().into_owned(),
                    setting.map(|text| text.to_string_lossy().into_owned()),
                )
            })
            .collect();
        for (variable, expected) in [
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GIT_ASKPASS", "true"),
            ("SSH_ASKPASS_REQUIRE", "never"),
            ("GIT_SSH_COMMAND", "ssh -o BatchMode=yes"),
        ] {
            assert_eq!(
                envs.get(variable),
                Some(&Some(expected.to_string())),
                "{variable}"
            );
        }
    }

    #[test]
    fn a_clean_default_branch_fast_forwards() {
        assert_eq!(decide(&clean()), Decision::FastForward);
    }

    #[test]
    fn a_blocking_untracked_file_still_fast_forwards() {
        let mut seen = clean();
        seen.untracked_blockers = vec!["AGENTS.md".into()];
        assert_eq!(decide(&seen), Decision::FastForward);
    }

    #[test]
    fn another_branch_is_left_alone() {
        let mut seen = clean();
        seen.current_branch = Some("feature".into());
        assert!(reason(&seen).contains("feature"));
    }

    #[test]
    fn tracked_changes_are_left_alone() {
        let mut seen = clean();
        seen.tracked_dirty = true;
        assert!(reason(&seen).contains("uncommitted"));
    }

    #[test]
    fn a_merge_or_rebase_in_progress_is_left_alone() {
        let mut seen = clean();
        seen.operation_in_progress = true;
        assert!(reason(&seen).contains("in progress"));
    }

    #[test]
    fn a_diverged_history_is_left_alone() {
        let mut seen = clean();
        seen.ff_possible = false;
        assert!(reason(&seen).contains("diverged"));
    }

    #[test]
    fn an_existing_backup_is_left_alone() {
        let mut seen = clean();
        seen.untracked_blockers = vec!["AGENTS.md".into()];
        seen.stale_backup = true;
        assert_eq!(reason(&seen), "stale backup");
    }

    fn run_git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.email=t@e", "-c", "user.name=t"])
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    /// An origin with one commit, a clone of it, and a second commit in
    /// origin that adds a tracked AGENTS.md.
    fn fixture(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("greengate-live-ff-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root); // best-effort: a stale scratch dir may not exist
        let origin = root.join("origin");
        let live = root.join("live");
        std::fs::create_dir_all(&origin).unwrap();
        run_git(&origin, &["init", "-q", "--initial-branch=main"]);
        std::fs::write(origin.join("a.txt"), "a").unwrap();
        run_git(&origin, &["add", "a.txt"]);
        run_git(&origin, &["commit", "-q", "-m", "one"]);
        let status = Command::new("git")
            .args(["clone", "-q"])
            .arg(&origin)
            .arg(&live)
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::write(origin.join("AGENTS.md"), "from origin").unwrap();
        run_git(&origin, &["add", "AGENTS.md"]);
        run_git(&origin, &["commit", "-q", "-m", "two"]);
        (origin, live)
    }

    #[test]
    fn a_blocking_untracked_agents_file_is_renamed_and_the_backup_removed() {
        let (origin, live) = fixture("block");
        std::fs::write(live.join("AGENTS.md"), "local").unwrap();
        assert_eq!(fast_forward_live(&live), Outcome::FastForwarded);
        assert_eq!(
            std::fs::read_to_string(live.join("AGENTS.md")).unwrap(),
            "from origin"
        );
        assert!(!live.join("AGENTS.md.greengate-bak").exists());
        assert_eq!(
            run_git(&live, &["rev-parse", "HEAD"]),
            run_git(&origin, &["rev-parse", "HEAD"])
        );
        let _ = std::fs::remove_dir_all(live.parent().unwrap()); // best-effort cleanup of a scratch dir
    }

    #[test]
    fn an_existing_backup_file_is_never_overwritten() {
        let (_origin, live) = fixture("stale");
        std::fs::write(live.join("AGENTS.md"), "local").unwrap();
        std::fs::write(live.join("AGENTS.md.greengate-bak"), "old").unwrap();
        assert_eq!(
            fast_forward_live(&live),
            Outcome::LeftAlone("stale backup".into())
        );
        assert_eq!(
            std::fs::read_to_string(live.join("AGENTS.md")).unwrap(),
            "local"
        );
        assert_eq!(
            std::fs::read_to_string(live.join("AGENTS.md.greengate-bak")).unwrap(),
            "old"
        );
        let _ = std::fs::remove_dir_all(live.parent().unwrap()); // best-effort cleanup of a scratch dir
    }

    #[test]
    fn a_clean_checkout_fast_forwards() {
        let (origin, live) = fixture("clean");
        assert_eq!(fast_forward_live(&live), Outcome::FastForwarded);
        assert_eq!(
            run_git(&live, &["rev-parse", "HEAD"]),
            run_git(&origin, &["rev-parse", "HEAD"])
        );
        let _ = std::fs::remove_dir_all(live.parent().unwrap()); // best-effort cleanup of a scratch dir
    }
}
