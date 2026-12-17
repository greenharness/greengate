//! `greengate commit <path>… -m <msg> [-m <body>]… [--trailer <line>] [--json]`:
//! stage the named paths, commit exactly them, and prove HEAD moved.
//!
//! The agent names the paths and writes the message; this verb picks neither.
//! It refuses what a hand `git add` would silently sweep in, checks the
//! subject the commit-msg hook would check (so a bad one fails before the
//! suite runs), and reports the new sha and `--stat`.
//!
//! Exit codes: 0 committed, 1 environment, 2 usage, 10 refused before
//! staging, 11 git (a hook) rejected the commit, 12 git reported success and
//! HEAD did not advance.

use crate::hooks::commit_msg::{parse_subject, split_leading_emoji};
use crate::json::escape;
use crate::names::BIN;
use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

pub const SWITCHES: &[&str] = &["--json", "--help", "-h", "--"];
pub const VALUED: &[&str] = &["-m", "--trailer"];

pub const EXIT_COMMITTED: i32 = 0;
pub const EXIT_ENVIRONMENT: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_REFUSED: i32 = 10;
pub const EXIT_REJECTED: i32 = 11;
pub const EXIT_NO_ADVANCE: i32 = 12;

/// The house subject limit; `greengate.commit.subjectMax` may only lower it.
pub const SUBJECT_LIMIT: usize = 50;
/// Multi-valued git config: origin owners whose repositories are the person's.
pub const OWN_OWNERS_KEY: &str = "greengate.commit.ownOwners";

const USAGE: &str =
    "greengate commit <path>… -m <subject> [-m <body>]… [--trailer <line>] [--json]";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub paths: Vec<String>,
    pub messages: Vec<String>,
    pub trailer: Option<String>,
    pub json: bool,
    pub help: bool,
}

pub fn parse_options(args: &[OsString]) -> Result<Options, String> {
    let mut o = Options::default();
    let mut words = args.iter().map(|a| a.to_string_lossy().into_owned());
    let mut operands_only = false;
    while let Some(word) = words.next() {
        if !operands_only && word.starts_with('-') && word != "-" {
            match word.as_str() {
                "--" => operands_only = true,
                "--help" | "-h" => o.help = true,
                "--json" => o.json = true,
                "-m" => o.messages.push(words.next().ok_or("-m needs a message")?),
                "--trailer" => {
                    o.trailer = Some(words.next().ok_or("--trailer needs a trailer line")?)
                }
                _ => return Err(format!("unknown argument `{word}`; takes {USAGE}")),
            }
        } else {
            o.paths.push(word);
        }
    }
    Ok(o)
}

/// Why a subject is refused, or `None` when it passes.
pub fn subject_problem(subject: &str, limit: usize) -> Option<String> {
    if subject.trim().is_empty() {
        return Some("the subject is empty".into());
    }
    if subject.contains('\n') {
        return Some("the subject must be one line; put the rest in a second -m".into());
    }
    if split_leading_emoji(subject).len() != subject.len()
        || subject.chars().any(|c| !c.is_ascii() && is_emoji_like(c))
    {
        return Some("no emoji in the subject: a hook adds it".into());
    }
    let Some(parsed) = parse_subject(subject) else {
        return Some(
            "the subject needs a conventional prefix, like `fix(scope): what changed`".into(),
        );
    };
    if parsed.description.trim().is_empty() {
        return Some("the subject has a prefix and no description".into());
    }
    let length = subject.chars().count();
    if length > limit {
        return Some(format!(
            "the subject is {length} characters; the limit is {limit}"
        ));
    }
    None
}

fn is_emoji_like(c: char) -> bool {
    let n = c as u32;
    (0x1F000..=0x1FFFF).contains(&n) || (0x2600..=0x27BF).contains(&n) || n == 0xFE0F
}

/// The owner segment of a remote URL (`git@host:owner/repo.git`,
/// `https://host/owner/repo`).
pub fn remote_owner(url: &str) -> Option<String> {
    let trimmed = url.trim().trim_end_matches('/');
    let path = match trimmed.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?.1,
        None => trimmed.split_once(':')?.1,
    };
    let mut parts = path.split('/').filter(|p| !p.is_empty());
    let owner = parts.next()?;
    parts.next()?;
    Some(owner.to_string())
}

fn git(args: &[&str]) -> Option<(bool, String)> {
    let out = Command::new("git")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    Some((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
    ))
}

fn git_ok(args: &[&str]) -> Option<String> {
    git(args).and_then(|(ok, s)| ok.then_some(s))
}

fn head() -> Option<String> {
    git_ok(&["rev-parse", "--verify", "-q", "HEAD"])
}

struct Outcome {
    code: i32,
    status: &'static str,
    fields: Vec<(&'static str, String)>,
    text: String,
}

fn emit(o: &Options, out: &Outcome) -> i32 {
    if o.json {
        let mut s = format!("{{\"status\":\"{}\",\"exit\":{}", out.status, out.code);
        for (k, v) in &out.fields {
            s.push_str(&format!(",\"{k}\":\"{}\"", escape(v)));
        }
        s.push('}');
        println!("{s}");
    } else if out.code == EXIT_COMMITTED {
        println!("{}", out.text);
    } else {
        eprintln!("{BIN}: commit: {}: {}", out.status, out.text);
    }
    out.code
}

fn refuse(o: &Options, kind: &'static str, why: String) -> i32 {
    emit(
        o,
        &Outcome {
            code: EXIT_REFUSED,
            status: "refused",
            fields: vec![("kind", kind.into()), ("why", why.clone())],
            text: why,
        },
    )
}

pub fn command(args: &[OsString]) -> i32 {
    let o = match parse_options(args) {
        Ok(o) => o,
        Err(why) => {
            let json = args.iter().any(|a| a == "--json");
            eprintln!("{BIN}: commit: usage: {why}");
            return if json {
                println!(
                    "{{\"status\":\"usage\",\"exit\":{EXIT_USAGE},\"why\":\"{}\"}}",
                    escape(&why)
                );
                EXIT_USAGE
            } else {
                EXIT_USAGE
            };
        }
    };
    if o.help {
        println!("{USAGE}");
        return 0;
    }
    if o.paths.is_empty() {
        return usage(&o, "name the paths to commit; the verb never picks them");
    }
    if o.messages.is_empty() {
        return usage(&o, "-m <subject> is required");
    }
    run(&o)
}

fn usage(o: &Options, why: &str) -> i32 {
    emit(
        o,
        &Outcome {
            code: EXIT_USAGE,
            status: "usage",
            fields: vec![("why", why.into()), ("usage", USAGE.into())],
            text: format!("{why}\n{USAGE}"),
        },
    )
}

fn run(o: &Options) -> i32 {
    let Some(top) = git_ok(&["rev-parse", "--show-toplevel"]) else {
        return env_fail(o, "not inside a git repository");
    };
    if std::env::set_current_dir(&top).is_err() {
        return env_fail(o, "cannot enter the repository root");
    }
    // Paths are relative to where the agent stood; resolve before moving.
    let paths: Vec<String> = o.paths.clone();

    let subject = &o.messages[0];
    let limit = git_ok(&["config", "--get", crate::commit_style::KEY_SUBJECT_MAX])
        .and_then(|v| v.parse::<usize>().ok())
        .map_or(SUBJECT_LIMIT, |m| m.min(SUBJECT_LIMIT));
    if let Some(why) = subject_problem(subject, limit) {
        return refuse(o, "subject", why);
    }

    for p in &paths {
        if let Some(why) = path_problem(p) {
            return refuse(o, "path", why);
        }
    }

    let mut status_args = vec!["status", "--short", "--"];
    status_args.extend(paths.iter().map(String::as_str));
    let status = git_ok(&status_args).unwrap_or_default();
    if status.is_empty() {
        return refuse(
            o,
            "nothing",
            "the named paths have no change to commit".into(),
        );
    }
    if !o.json {
        println!("{status}");
    }

    let (trailer, trailer_note) = trailer_decision(o);
    let before = head();

    let mut add = vec!["add", "--"];
    add.extend(paths.iter().map(String::as_str));
    if !git(&add).is_some_and(|(ok, _)| ok) {
        return env_fail(o, "git add failed");
    }

    let mut commit = Command::new("git");
    commit.arg("commit").arg("-q");
    for (i, m) in o.messages.iter().enumerate() {
        let _ = i;
        commit.arg("-m").arg(m);
    }
    if let Some(t) = &trailer {
        commit.arg("-m").arg(t);
    }
    commit.arg("--").args(&paths);
    let rejected = match commit.status() {
        Ok(s) => !s.success(),
        Err(_) => return env_fail(o, "cannot run git commit"),
    };
    if rejected {
        return emit(
            o,
            &Outcome {
                code: EXIT_REJECTED,
                status: "rejected",
                fields: vec![("why", "git commit failed; its output is above".into())],
                text: "git commit failed (a hook or git refused); its output is above; nothing was committed"
                    .into(),
            },
        );
    }
    let after = head();
    if after.is_none() || after == before {
        return emit(
            o,
            &Outcome {
                code: EXIT_NO_ADVANCE,
                status: "no_advance",
                fields: vec![("why", "HEAD did not move".into())],
                text: "git commit reported success but HEAD did not advance".into(),
            },
        );
    }
    let sha = after.unwrap_or_default();
    let stat = git_ok(&["show", "--stat", "--format=", "HEAD"]).unwrap_or_default();
    let short = &sha[..sha.len().min(9)];
    emit(
        o,
        &Outcome {
            code: EXIT_COMMITTED,
            status: "committed",
            fields: vec![
                ("sha", sha.clone()),
                ("subject", subject.clone()),
                ("paths", paths.join(" ")),
                ("trailer", trailer_note.clone()),
                ("stat", stat.clone()),
            ],
            text: format!("{short} {subject}\ntrailer: {trailer_note}\n{stat}"),
        },
    )
}

fn env_fail(o: &Options, why: &str) -> i32 {
    emit(
        o,
        &Outcome {
            code: EXIT_ENVIRONMENT,
            status: "environment",
            fields: vec![("why", why.into())],
            text: why.into(),
        },
    )
}

/// The trailer to add, and one line saying what was decided and why.
fn trailer_decision(o: &Options) -> (Option<String>, String) {
    let Some(line) = &o.trailer else {
        return (None, "none requested".into());
    };
    let owners: Vec<String> = git_ok(&["config", "--get-all", OWN_OWNERS_KEY])
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default();
    let owner = git_ok(&["remote", "get-url", "origin"]).and_then(|u| remote_owner(&u));
    match owner {
        Some(ow) if owners.iter().any(|x| x == &ow) => {
            (Some(line.clone()), format!("added (owner {ow} is yours)"))
        }
        Some(ow) => (
            None,
            format!("not added: owner {ow} is not in {OWN_OWNERS_KEY}"),
        ),
        None => (None, "not added: no origin owner could be read".into()),
    }
}

/// Why a named path cannot be committed by name, or `None`.
fn path_problem(p: &str) -> Option<String> {
    if p.chars().any(|c| matches!(c, '*' | '?' | '[')) {
        return Some(format!("`{p}` is a pattern; name each path"));
    }
    let on_disk = Path::new(p).exists();
    let tracked = git_ok(&["ls-files", "--error-unmatch", "--", p]).is_some();
    if !on_disk && !tracked {
        return Some(format!("`{p}` is not a file here and not tracked"));
    }
    if Path::new(p).is_dir() {
        let untracked =
            git_ok(&["ls-files", "--others", "--exclude-standard", "--", p]).unwrap_or_default();
        if !untracked.is_empty() {
            let n = untracked.lines().count();
            let first = untracked.lines().next().unwrap_or("");
            return Some(format!(
                "`{p}` is a directory with {n} untracked file(s) (first: {first}); name the files"
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subject_rules() {
        assert!(subject_problem("fix(x): a thing", 50).is_none());
        assert!(subject_problem("a thing", 50).is_some());
        assert!(subject_problem("✨ feat: a thing", 50).is_some());
        assert!(subject_problem(&format!("fix: {}", "a".repeat(50)), 50).is_some());
        assert!(subject_problem("fix:", 50).is_some());
    }

    #[test]
    fn owners() {
        assert_eq!(
            remote_owner("git@github.com:me/r.git").as_deref(),
            Some("me")
        );
        assert_eq!(remote_owner("https://git.x.fr/me/r").as_deref(), Some("me"));
        assert_eq!(remote_owner("nowhere"), None);
    }

    #[test]
    fn options() {
        let a: Vec<OsString> = ["a", "b", "-m", "fix: x", "--json"]
            .iter()
            .map(Into::into)
            .collect();
        let o = parse_options(&a).unwrap();
        assert_eq!(o.paths, ["a", "b"]);
        assert!(o.json);
        assert!(parse_options(&["-x".into()]).is_err());
    }
}
