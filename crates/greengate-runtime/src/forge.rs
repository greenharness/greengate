//! The pure half of the `ship` forge client: remote parsing, argument
//! vectors, JSON-to-status parsing and the netrc mode check.
//!
//! Check records come back raw (context, status, conclusion, timestamp);
//! turning them into outcomes is `ship::github_outcome` and
//! `ship::forgejo_outcome`'s job, never this module's.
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
    pub fn from_config(setting: &str) -> Option<Self> {
        match setting.trim().to_ascii_lowercase().as_str() {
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
    /// A check carries no timestamp that can be read, so its order against
    /// other reports for the same context cannot be known.
    NoTimestamp {
        what: &'static str,
        context: String,
    },
    /// A `curl --include` response that does not start with a status line.
    NoHeaderBlock,
    /// The final answer was not HTTP 200.
    UnexpectedStatus(u16),
}

impl std::fmt::Display for ForgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnparseableRemote(url) => write!(formatter, "cannot parse git remote `{url}`"),
            Self::MalformedJson(what) => write!(formatter, "{what}: response is not valid JSON"),
            Self::MissingField { what, field } => {
                write!(formatter, "{what}: response has no usable `{field}`")
            }
            Self::NoTimestamp { what, context } => {
                write!(
                    formatter,
                    "{what}: check `{context}` has no readable timestamp"
                )
            }
            Self::NoHeaderBlock => {
                write!(formatter, "response has no HTTP header block")
            }
            Self::UnexpectedStatus(status) => {
                write!(formatter, "the forge answered HTTP {status}, not 200")
            }
            Self::NetrcTooOpen { mode } => write!(
                formatter,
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

/// `gh api repos/<repo>/commits/<sha>/check-runs?per_page=100`: the check runs
/// of the judged head, each with `status`, `conclusion` and timestamps.
pub fn gh_checks_argv(repo: &str, head_sha: &str) -> Vec<String> {
    let mut argv = strings(&["api"]);
    argv.push(format!(
        "repos/{repo}/commits/{head_sha}/check-runs?per_page={CHECK_RUNS_PER_PAGE}"
    ));
    argv
}

/// One page is read; more runs than this on a head are refused, not guessed.
const CHECK_RUNS_PER_PAGE: usize = 100;

/// `gh pr view <n> --repo <repo> --json ...`
pub fn gh_pr_view_argv(repo: &str, pr: u64) -> Vec<String> {
    let mut argv = strings(&["pr", "view"]);
    argv.push(pr.to_string());
    argv.extend(strings(&[
        "--repo",
        repo,
        "--json",
        "state,headRefOid,baseRefName,mergeable,mergeStateStatus",
    ]));
    argv
}

/// `gh api --method PUT repos/<repo>/pulls/<n>/merge -f sha=<sha> -f merge_method=merge`
pub fn gh_merge_argv(repo: &str, pr: u64, head_sha: &str) -> Vec<String> {
    let mut argv = strings(&["api", "--method", "PUT"]);
    argv.push(format!("repos/{repo}/pulls/{pr}/merge"));
    argv.extend(strings(&["-f"]));
    argv.push(format!("sha={head_sha}"));
    argv.extend(strings(&["-f", "merge_method=merge"]));
    argv
}

/// curl's `--max-time`, in seconds, for every Forgejo call but the merge.
const FORGEJO_MAX_TIME_SECONDS: u64 = 30;

/// curl's `--max-time`, in seconds, for the Forgejo merge: Forgejo aborts a
/// merge whose client hangs up, and the pull request can then answer 405.
pub(crate) const FORGEJO_MERGE_MAX_TIME_SECONDS: u64 = 300;

fn curl_base(netrc_file: &str) -> Vec<String> {
    curl_base_within(netrc_file, FORGEJO_MAX_TIME_SECONDS)
}

fn curl_base_within(netrc_file: &str, max_time_seconds: u64) -> Vec<String> {
    let mut argv = strings(&["--silent", "--show-error", "--fail-with-body", "--max-time"]);
    argv.push(max_time_seconds.to_string());
    argv.push("--netrc-file".to_string());
    argv.push(netrc_file.to_string());
    argv
}

fn api_url(host: &str, repo: &str, tail: &str) -> String {
    format!("https://{host}/api/v1/repos/{repo}/{tail}")
}

/// Statuses per page asked of Forgejo's combined status; Forgejo caps a page
/// at its own maximum and answers a default of 30 when no page is named.
pub const FORGEJO_STATUS_PAGE_SIZE: usize = 50;

/// One page (from 1) of the combined commit status of `sha` on Forgejo. The
/// endpoint pages its statuses and ignores `limit` without `page`, so a head
/// with more contexts than one page needs every page read.
pub fn forgejo_status_argv(
    host: &str,
    repo: &str,
    sha: &str,
    page: usize,
    netrc_file: &str,
) -> Vec<String> {
    let mut argv = curl_base(netrc_file);
    argv.push(api_url(
        host,
        repo,
        &format!("commits/{sha}/status?page={page}&limit={FORGEJO_STATUS_PAGE_SIZE}"),
    ));
    argv
}

/// One pull request on Forgejo.
pub fn forgejo_pr_view_argv(host: &str, repo: &str, pr: u64, netrc_file: &str) -> Vec<String> {
    let mut argv = curl_base(netrc_file);
    argv.push(api_url(host, repo, &format!("pulls/{pr}")));
    argv
}

/// Pull requests per page asked of Forgejo, which may cap a page lower.
const FORGEJO_PULL_PAGE_SIZE: usize = 100;

/// One page (from 1) of the open pull requests on Forgejo, the response headers
/// included: see [`parse_list_response`]. `--suppress-connect-headers` keeps a
/// proxy's CONNECT answer from being read as the forge's.
pub fn forgejo_pr_list_argv(host: &str, repo: &str, page: usize, netrc_file: &str) -> Vec<String> {
    let mut argv = curl_base(netrc_file);
    argv.extend(strings(&["--include", "--suppress-connect-headers"]));
    argv.push(api_url(
        host,
        repo,
        &format!("pulls?state=open&limit={FORGEJO_PULL_PAGE_SIZE}&page={page}"),
    ));
    argv
}

/// One page of a paged list, from a `curl --include` response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListPage<'a> {
    pub body: &'a str,
    /// Whether `Link` names a next page. Its URL is never read: the netrc and
    /// the client certificate go only to the configured host.
    pub has_next: bool,
}

/// Split a `curl --include` response: interim (1xx) header blocks are skipped,
/// and the final one must answer 200.
pub fn parse_list_response(response: &str) -> Result<ListPage<'_>, ForgeError> {
    let mut rest = response;
    loop {
        let (status_line, mut after) = split_line(rest);
        let status = status_line
            .strip_prefix("HTTP/")
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse::<u16>().ok())
            .ok_or(ForgeError::NoHeaderBlock)?;
        let mut has_next = false;
        while !after.is_empty() {
            let (header, remainder) = split_line(after);
            after = remainder;
            if header.is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':') {
                has_next |= name.eq_ignore_ascii_case("link") && links_to_next(value);
            }
        }
        match status {
            100..=199 => rest = after,
            200 => {
                return Ok(ListPage {
                    body: after,
                    has_next,
                })
            }
            _ => return Err(ForgeError::UnexpectedStatus(status)),
        }
    }
}

/// The first line without its ending, and what follows it.
fn split_line(text: &str) -> (&str, &str) {
    let (line, rest) = text.split_once('\n').unwrap_or((text, ""));
    (line.strip_suffix('\r').unwrap_or(line), rest)
}

/// Whether a `Link` value (`<url>; rel="next", <url>; rel="last"`) has a
/// relation `next`.
fn links_to_next(value: &str) -> bool {
    value
        .split('<')
        .filter_map(|link| link.split_once('>'))
        .any(|(_, parameters)| {
            parameters
                .trim()
                .trim_end_matches(',')
                .split(';')
                .filter_map(|parameter| parameter.split_once('='))
                .any(|(name, relations)| {
                    name.trim().eq_ignore_ascii_case("rel")
                        && relations
                            .trim()
                            .trim_matches('"')
                            .split_whitespace()
                            .any(|relation| relation.eq_ignore_ascii_case("next"))
                })
        })
}

/// Merge on Forgejo; the body comes from stdin, see [`forgejo_merge_body`].
pub fn forgejo_merge_argv(host: &str, repo: &str, pr: u64, netrc_file: &str) -> Vec<String> {
    let mut argv = curl_base_within(netrc_file, FORGEJO_MERGE_MAX_TIME_SECONDS);
    argv.extend(strings(&[
        "--request",
        "POST",
        "--header",
        "Content-Type: application/json",
        "--data",
        "@-",
    ]));
    argv.push(api_url(host, repo, &format!("pulls/{pr}/merge")));
    argv
}

/// The JSON for curl's stdin: merge exactly `head_sha`, with a merge commit.
pub fn forgejo_merge_body(head_sha: &str) -> String {
    format!(
        "{{\"Do\":\"merge\",\"head_commit_id\":\"{}\"}}",
        crate::json::escape(head_sha)
    )
}

/// `gh api repos/<repo>/actions/runs/<id>`: one Actions run.
pub fn gh_run_argv(repo: &str, run_id: &str) -> Vec<String> {
    let mut argv = strings(&["api"]);
    argv.push(format!("repos/{repo}/actions/runs/{run_id}"));
    argv
}

/// `gh api repos/<repo>/actions/runs/<id>/jobs`: the jobs of one run.
pub fn gh_run_jobs_argv(repo: &str, run_id: &str) -> Vec<String> {
    let mut argv = strings(&["api"]);
    argv.push(format!(
        "repos/{repo}/actions/runs/{run_id}/jobs?per_page={CHECK_RUNS_PER_PAGE}"
    ));
    argv
}

/// One Actions run on Forgejo (15 has no per-run jobs endpoint).
pub fn forgejo_run_argv(host: &str, repo: &str, run_id: &str, netrc_file: &str) -> Vec<String> {
    let mut argv = curl_base(netrc_file);
    argv.push(api_url(host, repo, &format!("actions/runs/{run_id}")));
    argv
}

/// One check or commit status exactly as the forge reported it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRecord {
    pub context: String,
    /// GitHub's run `status`, or Forgejo's commit status state.
    pub status: String,
    /// GitHub's run `conclusion`; absent while running and on Forgejo.
    pub conclusion: Option<String>,
    /// Seconds since the epoch of the report; only the ordering matters.
    /// Absent when the forge sent none that can be read.
    pub at: Option<u64>,
}

fn field<'a>(
    report_json: &'a Value,
    what: &'static str,
    name: &'static str,
) -> Result<&'a str, ForgeError> {
    report_json
        .get(name)
        .and_then(Value::as_str)
        .ok_or(ForgeError::MissingField { what, field: name })
}

/// The first of `names` that holds a readable timestamp.
fn timestamp(
    report_json: &Value,
    what: &'static str,
    context: &str,
    names: &[&str],
) -> Result<u64, ForgeError> {
    names
        .iter()
        .find_map(|name| {
            report_json
                .get(name)
                .and_then(Value::as_str)
                .and_then(parse_timestamp)
        })
        .ok_or_else(|| ForgeError::NoTimestamp {
            what,
            context: context.to_string(),
        })
}

/// An RFC 3339 timestamp (`2026-12-12T10:00:00Z`, `...+01:00`, optional
/// fraction) as seconds since the epoch.
pub fn parse_timestamp(text: &str) -> Option<u64> {
    let (date, time) = text.split_once(['T', 't', ' '])?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (clock, offset_seconds) = if let Some(clock) = time.strip_suffix(['Z', 'z']) {
        (clock, 0)
    } else {
        let zone_start = time.rfind(['+', '-'])?;
        let (clock, zone) = time.split_at(zone_start);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let (hours, minutes) = zone[1..].split_once(':')?;
        let hours: i64 = hours.parse().ok()?;
        let minutes: i64 = minutes.parse().ok()?;
        (clock, sign * (hours * 3600 + minutes * 60))
    };
    let clock = clock.split('.').next()?;
    let mut clock_parts = clock.split(':');
    let hour: i64 = clock_parts.next()?.parse().ok()?;
    let minute: i64 = clock_parts.next()?.parse().ok()?;
    let second: i64 = clock_parts.next()?.parse().ok()?;
    if clock_parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let shifted = year - i64::from(month <= 2);
    let era = shifted.div_euclid(400);
    let year_of_era = shifted - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let seconds = days * 86_400 + hour * 3600 + minute * 60 + second - offset_seconds;
    u64::try_from(seconds).ok()
}

/// `gh api .../check-runs`: `{"total_count":N,"check_runs":[...]}`. Each run is
/// reported at `completed_at`, else `started_at`.
pub fn parse_gh_checks(text: &str) -> Result<Vec<CheckRecord>, ForgeError> {
    const WHAT: &str = "gh check runs";
    let document = json_read::parse(text).ok_or(ForgeError::MalformedJson(WHAT))?;
    let runs = match document.get("check_runs") {
        Some(Value::Arr(runs)) => runs,
        Some(Value::Null | Value::Bool(_) | Value::Num(_) | Value::Str(_) | Value::Obj(_))
        | None => {
            return Err(ForgeError::MissingField {
                what: WHAT,
                field: "check_runs",
            });
        }
    };
    let total = document
        .get("total_count")
        .and_then(|count| match count {
            Value::Num(digits) => digits.parse::<usize>().ok(),
            Value::Null | Value::Bool(_) | Value::Str(_) | Value::Arr(_) | Value::Obj(_) => None,
        })
        .unwrap_or(runs.len());
    if total > runs.len() {
        return Err(ForgeError::MissingField {
            what: WHAT,
            field: "check_runs (more than one page)",
        });
    }
    runs.iter()
        .map(|run| {
            let context = field(run, WHAT, "name")?.to_string();
            let at = timestamp(run, WHAT, &context, &["completed_at", "started_at"])?;
            Ok(CheckRecord {
                status: field(run, WHAT, "status")?.to_string(),
                conclusion: run
                    .get("conclusion")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                context,
                at: Some(at),
            })
        })
        .collect()
}

/// Forgejo's combined status: `{"statuses":[{"context","status",...},...]}`,
/// each reported at `updated_at`, else `created_at`; a status with neither
/// comes back with no timestamp, for the caller to block on. A page past the
/// last one says `"statuses":null`, never `[]`: that is an empty list.
pub fn parse_forgejo_status(text: &str) -> Result<Vec<CheckRecord>, ForgeError> {
    const WHAT: &str = "forgejo commit status";
    let document = json_read::parse(text).ok_or(ForgeError::MalformedJson(WHAT))?;
    let statuses = match document.get("statuses") {
        Some(Value::Arr(statuses)) => statuses,
        Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Bool(_) | Value::Num(_) | Value::Str(_) | Value::Obj(_)) | None => {
            return Err(ForgeError::MissingField {
                what: WHAT,
                field: "statuses",
            });
        }
    };
    statuses
        .iter()
        .map(|status| {
            let context = field(status, WHAT, "context")?.to_string();
            let at = timestamp(status, WHAT, &context, &["updated_at", "created_at"]).ok();
            Ok(CheckRecord {
                status: field(status, WHAT, "status")?.to_string(),
                conclusion: None,
                context,
                at,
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
        let parsed = remote("https://github.com/acme/widget");
        assert_eq!(parsed.host, "github.com");
        assert_eq!(parsed.repo, "acme/widget");
        assert_eq!(parsed.kind, ForgeKind::Github);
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
        let parsed = remote("git@github.com:acme/widget.git");
        assert_eq!(
            (parsed.host.as_str(), parsed.kind),
            ("github.com", ForgeKind::Github)
        );
        let parsed = remote("git@git.example.org:acme/widget");
        assert_eq!(parsed.host, "git.example.org");
        assert_eq!(parsed.repo, "acme/widget");
    }

    #[test]
    fn ssh_scheme_with_port_drops_the_port() {
        let parsed = remote("ssh://git@git.example.org:2222/acme/widget.git");
        assert_eq!(parsed.host, "git.example.org");
        assert_eq!(parsed.repo, "acme/widget");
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
        let parsed = parse_remote("https://github.com/a/b", Some(ForgeKind::Forgejo)).unwrap();
        assert_eq!(parsed.kind, ForgeKind::Forgejo);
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
            gh_checks_argv("a/b", "abc123"),
            gh_pr_view_argv("a/b", 7),
            gh_merge_argv("a/b", 7, "abc123"),
            forgejo_status_argv("git.example.org", "a/b", "abc123", 1, netrc),
            forgejo_pr_view_argv("git.example.org", "a/b", 7, netrc),
            forgejo_pr_list_argv("git.example.org", "a/b", 1, netrc),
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
    fn only_the_forgejo_merge_gets_the_longer_max_time() {
        let (host, repo, netrc) = ("git.example.org", "a/b", "/home/u/.netrc");
        let max_times = |argv: &[String]| -> Vec<String> {
            argv.windows(2)
                .filter(|pair| pair[0] == "--max-time")
                .map(|pair| pair[1].clone())
                .collect()
        };
        assert_eq!(
            max_times(&forgejo_merge_argv(host, repo, 7, netrc)),
            ["300"]
        );
        for argv in [
            forgejo_status_argv(host, repo, "abc123", 1, netrc),
            forgejo_pr_view_argv(host, repo, 7, netrc),
            forgejo_pr_list_argv(host, repo, 1, netrc),
            forgejo_run_argv(host, repo, "12", netrc),
        ] {
            assert_eq!(max_times(&argv), ["30"], "{argv:?}");
        }
    }

    /// The `link` line is the shape Forgejo sends.
    #[test]
    fn a_link_header_names_the_next_page_in_any_case_among_other_relations() {
        let has_next = |header: &str| {
            let response = format!("HTTP/2 200 \r\n{header}\r\n\r\n[]");
            parse_list_response(&response).unwrap().has_next
        };
        let url = "https://git.example.org/api/v1/repos/a/b/pulls?limit=1&page=2&state=open";
        for header in [
            format!("link: <{url}>; rel=\"next\",<{url}>; rel=\"last\""),
            format!("Link: <{url}>; rel=\"first\", <{url}>; rel=\"next\""),
            format!("LINK: <{url}>; title=\"x\"; REL=next"),
        ] {
            assert!(has_next(&header), "{header}");
        }
        for header in [
            format!("link: <{url}>; rel=\"prev\",<{url}>; rel=\"last\""),
            "link: <https://h/next?rel=next>; rel=\"last\"".to_string(),
            format!("x-link: <{url}>; rel=\"next\""),
        ] {
            assert!(!has_next(&header), "{header}");
        }
    }

    #[test]
    fn interim_blocks_are_skipped_and_only_a_final_200_is_a_page() {
        let interim = "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\n\r\n[1]";
        assert_eq!(
            parse_list_response(interim),
            Ok(ListPage {
                body: "[1]",
                has_next: false
            })
        );
        assert_eq!(
            parse_list_response("HTTP/2 302 \r\nlocation: /x\r\n\r\n[]"),
            Err(ForgeError::UnexpectedStatus(302))
        );
        for response in ["", "[]", "HTTP/1.1 100 Continue\r\n\r\n"] {
            assert_eq!(
                parse_list_response(response),
                Err(ForgeError::NoHeaderBlock),
                "{response:?}"
            );
        }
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
                Err(ForgeError::MalformedJson("gh check runs")),
                "{text:?}"
            );
            assert!(matches!(
                parse_forgejo_status(text),
                Err(ForgeError::MalformedJson(_))
            ));
        }
        assert!(parse_gh_checks("{}").is_err());
        assert!(parse_gh_checks("[]").is_err());
        assert!(parse_forgejo_status("[]").is_err());
        assert!(parse_forgejo_status("{}").is_err());
    }

    #[test]
    fn timestamps_parse_to_epoch_seconds() {
        assert_eq!(parse_timestamp("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_timestamp("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(
            parse_timestamp("2026-12-12T10:00:05.123+01:00"),
            Some(1_797_066_005)
        );
        assert_eq!(parse_timestamp("yesterday"), None);
        assert_eq!(parse_timestamp("2026-13-01T00:00:00Z"), None);
    }

    #[test]
    fn gh_check_runs_are_kept_raw_with_their_timestamps() {
        let got = parse_gh_checks(
            r#"{"total_count":2,"check_runs":[
                {"name":"a","status":"completed","conclusion":"success",
                 "started_at":"2026-12-12T10:00:00Z","completed_at":"2026-12-12T10:01:00Z"},
                {"name":"b","status":"in_progress","conclusion":null,
                 "started_at":"2026-12-12T10:00:30Z","completed_at":null}]}"#,
        )
        .unwrap();
        assert_eq!(got[0].status, "completed");
        assert_eq!(got[0].conclusion.as_deref(), Some("success"));
        assert_eq!(got[1].conclusion, None);
        assert_eq!(got[0].at, got[1].at.map(|at| at + 30));
        assert!(parse_gh_checks(r#"{"check_runs":[{"name":"a","status":"queued"}]}"#).is_err());
        assert!(
            parse_gh_checks(r#"{"total_count":101,"check_runs":[]}"#).is_err(),
            "a truncated page is refused"
        );
    }

    #[test]
    fn forgejo_statuses_are_kept_raw() {
        let got = parse_forgejo_status(
            r#"{"state":"success","statuses":[
                {"context":"ci","status":"success","updated_at":"2026-12-12T10:00:00Z"},
                {"context":"lint","status":"weird","created_at":"2026-12-12T10:00:01Z"}]}"#,
        )
        .unwrap();
        assert_eq!(got[0].context, "ci");
        assert_eq!(got[0].status, "success");
        assert_eq!(got[1].status, "weird");
        assert_eq!(got[1].at, got[0].at.map(|at| at + 1));
        let undated =
            parse_forgejo_status(r#"{"statuses":[{"context":"x","status":"success"}]}"#).unwrap();
        assert_eq!(undated[0].at, None);
    }

    #[test]
    fn forgejo_null_statuses_are_an_empty_page() {
        assert_eq!(
            parse_forgejo_status(r#"{"state":"success","statuses":null}"#),
            Ok(Vec::new())
        );
        for text in [
            "{}",
            r#"{"statuses":{}}"#,
            r#"{"statuses":"null"}"#,
            r#"{"statuses":false}"#,
            r#"{"statuses":0}"#,
        ] {
            assert!(
                matches!(
                    parse_forgejo_status(text),
                    Err(ForgeError::MissingField { .. })
                ),
                "{text}"
            );
        }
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
