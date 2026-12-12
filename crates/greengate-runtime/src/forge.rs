//! The pure half of the `ship` forge client: remote parsing, argument
//! vectors, JSON-to-status parsing and the netrc mode check.
//!
//! Nothing here spawns a process, reads a file, the environment or git
//! config: the caller passes every such value in, and runs the argv through
//! `bounded_child`. No argv built here ever carries a token; Forgejo
//! credentials travel through `--netrc-file`, the merge body through stdin.

use crate::json_read::{self, Value};

/// Which forge a remote lives on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgeKind {
    Github,
    Forgejo,
}

impl ForgeKind {
    /// The spelling a git config override uses: `github` or `forgejo`.
    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "github" => Some(Self::Github),
            "forgejo" => Some(Self::Forgejo),
            _ => None,
        }
    }
}

/// A parsed git remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub host: String,
    pub kind: ForgeKind,
    /// `owner/repo`, without a `.git` suffix.
    pub repo: String,
}

/// Why a forge step could not be decided. Every one fails closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeError {
    UnparseableRemote(String),
    MalformedJson(&'static str),
    MissingField {
        what: &'static str,
        field: &'static str,
    },
    NetrcTooOpen {
        mode: u32,
    },
}

impl std::fmt::Display for ForgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnparseableRemote(url) => write!(f, "cannot parse git remote `{url}`"),
            Self::MalformedJson(what) => write!(f, "{what}: response is not valid JSON"),
            Self::MissingField { what, field } => {
                write!(f, "{what}: response has no usable `{field}`")
            }
            Self::NetrcTooOpen { mode } => write!(
                f,
                "netrc file mode {mode:04o} is readable by group or others; chmod 600 it"
            ),
        }
    }
}

impl std::error::Error for ForgeError {}

/// Parse `https://host/o/r(.git)`, `ssh://[user@]host[:port]/o/r` and
/// scp-style `[user@]host:o/r(.git)`. `github.com` is GitHub and any other
/// host is Forgejo, unless `kind_override` (the value of a git config key the
/// caller read) says otherwise.
pub fn parse_remote(url: &str, kind_override: Option<ForgeKind>) -> Result<Remote, ForgeError> {
    let bad = || ForgeError::UnparseableRemote(url.to_string());
    let trimmed = url.trim();
    let (authority, path) = if let Some((_, rest)) = trimmed.split_once("://") {
        rest.split_once('/').ok_or_else(bad)?
    } else {
        let (authority, path) = trimmed.split_once(':').ok_or_else(bad)?;
        if authority.contains('/') {
            return Err(bad());
        }
        (authority, path)
    };
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if trimmed.contains("://") {
        host_port.split(':').next().unwrap_or(host_port)
    } else {
        host_port
    };
    let path = path.trim_matches('/');
    let repo = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = repo.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(bad());
    };
    if host.is_empty() || owner.is_empty() || name.is_empty() {
        return Err(bad());
    }
    let host = host.to_ascii_lowercase();
    let kind = kind_override.unwrap_or(if host == "github.com" {
        ForgeKind::Github
    } else {
        ForgeKind::Forgejo
    });
    Ok(Remote {
        host,
        kind,
        repo: format!("{owner}/{name}"),
    })
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_string()).collect()
}

/// `gh pr checks <n> --repo <repo> --json ...`
pub fn gh_checks_argv(repo: &str, pr: u64) -> Vec<String> {
    let mut v = strings(&["pr", "checks"]);
    v.push(pr.to_string());
    v.extend(strings(&["--repo", repo, "--json", "name,bucket"]));
    v
}

/// `gh pr view <n> --repo <repo> --json ...`
pub fn gh_pr_view_argv(repo: &str, pr: u64) -> Vec<String> {
    let mut v = strings(&["pr", "view"]);
    v.push(pr.to_string());
    v.extend(strings(&[
        "--repo",
        repo,
        "--json",
        "state,headRefOid,mergeable",
    ]));
    v
}

/// `gh api --method PUT repos/<repo>/pulls/<n>/merge -f sha=<sha> -f merge_method=merge`
pub fn gh_merge_argv(repo: &str, pr: u64, head_sha: &str) -> Vec<String> {
    let mut v = strings(&["api", "--method", "PUT"]);
    v.push(format!("repos/{repo}/pulls/{pr}/merge"));
    v.extend(strings(&["-f"]));
    v.push(format!("sha={head_sha}"));
    v.extend(strings(&["-f", "merge_method=merge"]));
    v
}

fn curl_base(netrc_file: &str) -> Vec<String> {
    let mut v = strings(&[
        "--silent",
        "--show-error",
        "--fail-with-body",
        "--max-time",
        "30",
        "--netrc-file",
    ]);
    v.push(netrc_file.to_string());
    v
}

fn api_url(host: &str, repo: &str, tail: &str) -> String {
    format!("https://{host}/api/v1/repos/{repo}/{tail}")
}

/// Combined commit status of `sha` on Forgejo.
pub fn forgejo_status_argv(host: &str, repo: &str, sha: &str, netrc_file: &str) -> Vec<String> {
    let mut v = curl_base(netrc_file);
    v.push(api_url(host, repo, &format!("commits/{sha}/status")));
    v
}

/// One pull request on Forgejo.
pub fn forgejo_pr_view_argv(host: &str, repo: &str, pr: u64, netrc_file: &str) -> Vec<String> {
    let mut v = curl_base(netrc_file);
    v.push(api_url(host, repo, &format!("pulls/{pr}")));
    v
}

/// Merge on Forgejo; the body comes from stdin, see [`forgejo_merge_body`].
pub fn forgejo_merge_argv(host: &str, repo: &str, pr: u64, netrc_file: &str) -> Vec<String> {
    let mut v = curl_base(netrc_file);
    v.extend(strings(&[
        "--request",
        "POST",
        "--header",
        "Content-Type: application/json",
        "--data",
        "@-",
    ]));
    v.push(api_url(host, repo, &format!("pulls/{pr}/merge")));
    v
}

/// The JSON for curl's stdin: merge exactly `head_sha`, with a merge commit.
pub fn forgejo_merge_body(head_sha: &str) -> String {
    format!(
        "{{\"Do\":\"merge\",\"head_commit_id\":\"{}\"}}",
        crate::json::escape(head_sha)
    )
}

/// What one check or commit status concluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Pass,
    Fail,
    Pending,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckStatus {
    pub name: String,
    pub state: CheckState,
}

fn field<'a>(v: &'a Value, what: &'static str, name: &'static str) -> Result<&'a str, ForgeError> {
    v.get(name)
        .and_then(Value::as_str)
        .ok_or(ForgeError::MissingField { what, field: name })
}

/// `gh pr checks --json name,bucket`: a JSON array. An unknown bucket is
/// `Pending`, never a pass.
pub fn parse_gh_checks(text: &str) -> Result<Vec<CheckStatus>, ForgeError> {
    const WHAT: &str = "gh pr checks";
    let value = json_read::parse(text).ok_or(ForgeError::MalformedJson(WHAT))?;
    let Value::Arr(items) = &value else {
        return Err(ForgeError::MissingField {
            what: WHAT,
            field: "[]",
        });
    };
    items
        .iter()
        .map(|item| {
            let state = match field(item, WHAT, "bucket")? {
                "pass" => CheckState::Pass,
                "fail" | "cancel" => CheckState::Fail,
                "skipping" => CheckState::Skipped,
                _ => CheckState::Pending,
            };
            Ok(CheckStatus {
                name: field(item, WHAT, "name")?.to_string(),
                state,
            })
        })
        .collect()
}

/// Forgejo's combined status: `{"statuses":[{"context","status"},...]}`. An
/// unknown status is `Pending`, never a pass.
pub fn parse_forgejo_status(text: &str) -> Result<Vec<CheckStatus>, ForgeError> {
    const WHAT: &str = "forgejo commit status";
    let value = json_read::parse(text).ok_or(ForgeError::MalformedJson(WHAT))?;
    let Some(Value::Arr(items)) = value.get("statuses") else {
        return Err(ForgeError::MissingField {
            what: WHAT,
            field: "statuses",
        });
    };
    items
        .iter()
        .map(|item| {
            let state = match field(item, WHAT, "status")? {
                "success" => CheckState::Pass,
                "failure" | "error" => CheckState::Fail,
                _ => CheckState::Pending,
            };
            Ok(CheckStatus {
                name: field(item, WHAT, "context")?.to_string(),
                state,
            })
        })
        .collect()
}

/// The caller reads the netrc file's permission bits (`mode & 0o777`) and
/// passes them in; group or world access refuses.
pub fn check_netrc_mode(mode: u32) -> Result<(), ForgeError> {
    if mode & 0o077 == 0 {
        Ok(())
    } else {
        Err(ForgeError::NetrcTooOpen { mode: mode & 0o777 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(url: &str) -> Remote {
        parse_remote(url, None).unwrap()
    }

    #[test]
    fn https_remote_parses() {
        let r = remote("https://github.com/acme/widget");
        assert_eq!(r.host, "github.com");
        assert_eq!(r.repo, "acme/widget");
        assert_eq!(r.kind, ForgeKind::Github);
    }

    #[test]
    fn git_suffix_is_stripped() {
        assert_eq!(
            remote("https://github.com/acme/widget.git").repo,
            "acme/widget"
        );
        assert_eq!(
            remote("git@git.example.org:acme/widget.git").repo,
            "acme/widget"
        );
    }

    #[test]
    fn scp_style_ssh_parses() {
        let r = remote("git@github.com:acme/widget.git");
        assert_eq!((r.host.as_str(), r.kind), ("github.com", ForgeKind::Github));
        let r = remote("git@git.example.org:acme/widget");
        assert_eq!(r.host, "git.example.org");
        assert_eq!(r.repo, "acme/widget");
    }

    #[test]
    fn ssh_scheme_with_port_drops_the_port() {
        let r = remote("ssh://git@git.example.org:2222/acme/widget.git");
        assert_eq!(r.host, "git.example.org");
        assert_eq!(r.repo, "acme/widget");
    }

    #[test]
    fn github_is_github_and_any_other_host_is_forgejo() {
        assert_eq!(remote("https://github.com/a/b").kind, ForgeKind::Github);
        assert_eq!(
            remote("https://git.example.org/a/b").kind,
            ForgeKind::Forgejo
        );
        assert_eq!(remote("https://notgithub.com/a/b").kind, ForgeKind::Forgejo);
    }

    #[test]
    fn a_config_override_wins() {
        let r = parse_remote("https://github.com/a/b", Some(ForgeKind::Forgejo)).unwrap();
        assert_eq!(r.kind, ForgeKind::Forgejo);
        assert_eq!(ForgeKind::from_config(" GitHub "), Some(ForgeKind::Github));
        assert_eq!(ForgeKind::from_config("gitlab"), None);
    }

    #[test]
    fn unparseable_remotes_are_errors() {
        for url in [
            "",
            "nonsense",
            "https://github.com/onlyone",
            "https://host",
            "/a/b",
        ] {
            assert!(parse_remote(url, None).is_err(), "{url}");
        }
    }

    #[test]
    fn no_argv_carries_a_token() {
        let token = "s3cr3t-t0ken-value";
        let netrc = "/home/u/.netrc";
        let all = [
            gh_checks_argv("a/b", 7),
            gh_pr_view_argv("a/b", 7),
            gh_merge_argv("a/b", 7, "abc123"),
            forgejo_status_argv("git.example.org", "a/b", "abc123", netrc),
            forgejo_pr_view_argv("git.example.org", "a/b", 7, netrc),
            forgejo_merge_argv("git.example.org", "a/b", 7, netrc),
        ];
        for argv in &all {
            for arg in argv {
                assert!(!arg.contains(token), "{arg}");
                for word in ["password", "token", "Authorization", "machine"] {
                    assert!(!arg.to_lowercase().contains(&word.to_lowercase()), "{arg}");
                }
            }
        }
        let merge = forgejo_merge_argv("h", "a/b", 7, netrc);
        assert!(merge.windows(2).any(|w| w == ["--netrc-file", netrc]));
        assert!(merge.windows(2).any(|w| w == ["--data", "@-"]));
        let gh = gh_merge_argv("a/b", 7, "abc123");
        assert!(gh.windows(2).any(|w| w == ["-f", "sha=abc123"]));
        assert!(gh.windows(2).any(|w| w == ["-f", "merge_method=merge"]));
        assert!(gh.contains(&"PUT".to_string()));
    }

    #[test]
    fn merge_body_names_the_head() {
        assert_eq!(
            forgejo_merge_body("abc"),
            "{\"Do\":\"merge\",\"head_commit_id\":\"abc\"}"
        );
    }

    #[test]
    fn malformed_json_is_an_error_never_an_empty_list() {
        for text in ["", "{", "[{\"name\":", "not json"] {
            assert_eq!(
                parse_gh_checks(text),
                Err(ForgeError::MalformedJson("gh pr checks")),
                "{text:?}"
            );
            assert!(matches!(
                parse_forgejo_status(text),
                Err(ForgeError::MalformedJson(_))
            ));
        }
        assert!(parse_gh_checks("{}").is_err());
        assert!(parse_forgejo_status("[]").is_err());
        assert!(parse_forgejo_status("{}").is_err());
    }

    #[test]
    fn gh_checks_map_buckets() {
        let got = parse_gh_checks(
            r#"[{"name":"a","bucket":"pass"},{"name":"b","bucket":"fail"},
                {"name":"c","bucket":"pending"},{"name":"d","bucket":"skipping"},
                {"name":"e","bucket":"weird"}]"#,
        )
        .unwrap();
        let states: Vec<_> = got.iter().map(|c| c.state).collect();
        assert_eq!(
            states,
            [
                CheckState::Pass,
                CheckState::Fail,
                CheckState::Pending,
                CheckState::Skipped,
                CheckState::Pending
            ]
        );
        assert!(parse_gh_checks(r#"[{"name":"a"}]"#).is_err());
    }

    #[test]
    fn forgejo_statuses_map() {
        let got = parse_forgejo_status(
            r#"{"state":"success","statuses":[{"context":"ci","status":"success"},
                {"context":"lint","status":"error"},{"context":"x","status":"pending"}]}"#,
        )
        .unwrap();
        assert_eq!(
            got[0],
            CheckStatus {
                name: "ci".into(),
                state: CheckState::Pass
            }
        );
        assert_eq!(got[1].state, CheckState::Fail);
        assert_eq!(got[2].state, CheckState::Pending);
    }

    #[test]
    fn netrc_must_not_be_group_or_world_accessible() {
        assert!(check_netrc_mode(0o600).is_ok());
        assert!(check_netrc_mode(0o400).is_ok());
        for mode in [0o640, 0o604, 0o644, 0o660, 0o777] {
            assert!(check_netrc_mode(mode).is_err(), "{mode:o}");
        }
        assert!(check_netrc_mode(0o100600).is_ok());
    }
}
