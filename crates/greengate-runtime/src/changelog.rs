//! `amont changelog new|collect|check` — release notes as one file per PR.
//!
//! A pull request that edits `CHANGELOG.md` under `## Unreleased` conflicts
//! with every sibling and every release that does the same (relais drive-only
//! t16: 24 of 26 conflicts in one drive). A fragment is a NEW file under
//! `changes/`, which never conflicts; `collect` folds the fragments into the
//! `## v<version>` section when a release is cut, and `check` refuses the
//! direct edit that brings the conflict back.
//!
//! The text handling is pure functions over `&str`, tested below. Git and the
//! file system are touched only in the three `run_*` functions.

use crate::names::BIN;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

const DIR: &str = "changes";
const FILE: &str = "CHANGELOG.md";
const PLACEHOLDER: &str = "<!-- Release note for this change: one or two sentences on what an upgrader gets. Replace this line. -->\n";

/// Print to stdout and ignore a closed pipe: `println!` would panic on EPIPE,
/// and `collect` must never be interrupted between its writes and its
/// deletes by a reader that hung up.
fn out(line: &str) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{line}");
}

/// Text with every `<!-- … -->` span removed. An unterminated comment removes
/// the rest, which is what a markdown renderer shows too.
fn strip_comments(text: &str) -> String {
    let mut res = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("<!--") {
        res.push_str(&rest[..i]);
        match rest[i..].find("-->") {
            Some(j) => rest = &rest[i + j + 3..],
            None => return res,
        }
    }
    res.push_str(rest);
    res
}

/// A fragment with no words once comments are gone, e.g. an untouched
/// placeholder.
fn is_empty_fragment(text: &str) -> bool {
    strip_comments(text).trim().is_empty()
}

fn valid_slug(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && !s.eq_ignore_ascii_case("readme")
}

/// A branch name as a slug: characters outside `[A-Za-z0-9._-]` become `-`,
/// leading `-` and `.` are dropped.
fn slugify(branch: &str) -> String {
    let mapped: String = branch
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    mapped.trim_start_matches(['-', '.']).to_string()
}

/// `1.2.3`, `v1.2.3`, `1.2.3-rc.1` → the version without the `v`.
fn parse_version(s: &str) -> Option<String> {
    let v = s.strip_prefix('v').unwrap_or(s);
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let nums: Vec<&str> = core.split('.').collect();
    let numeric = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if nums.len() != 3 || !nums.iter().all(|p| numeric(p)) {
        return None;
    }
    if let Some(p) = pre {
        if p.is_empty()
            || !p
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        {
            return None;
        }
    }
    Some(v.to_string())
}

/// Byte ranges of the `## Unreleased` section: `(heading_end, section_end)`.
/// `heading_end` is just after the heading line's newline (or the text's end);
/// the section ends at the next `## ` line outside a code fence, or at EOF.
/// Shared by `collect` and `check`, so the two cannot disagree.
fn unreleased_section(text: &str) -> Option<(usize, usize)> {
    let mut fence = false;
    let mut pos = 0;
    let mut heading_end = None;
    for line in text.split_inclusive('\n') {
        let end = pos + line.len();
        let t = line.trim_end();
        let is_fence = t.trim_start().starts_with("```") || t.trim_start().starts_with("~~~");
        if is_fence {
            fence = !fence;
        } else if !fence {
            match heading_end {
                None if t == "## Unreleased" => heading_end = Some(end),
                Some(h) if t.starts_with("## ") => return Some((h, pos)),
                _ => {}
            }
        }
        pos = end;
    }
    heading_end.map(|h| (h, text.len()))
}

/// Is there already a `## v<version>` heading (outside a fence)?
fn has_version_heading(text: &str, version: &str) -> bool {
    let want = format!("## v{version}");
    let mut fence = false;
    for line in text.lines() {
        let t = line.trim_end();
        if t.trim_start().starts_with("```") || t.trim_start().starts_with("~~~") {
            fence = !fence;
        } else if !fence && t == want {
            return true;
        }
    }
    false
}

/// The `## Unreleased` body, trimmed and with `\n` endings.
fn unreleased_body(text: &str) -> Option<String> {
    let (a, b) = unreleased_section(text)?;
    Some(text[a..b].replace("\r\n", "\n").trim().to_string())
}

/// `CHANGELOG.md` after folding `fragments` (already trimmed, in order) into a
/// new `## v<version>` section right below `## Unreleased`. Text that was under
/// Unreleased goes first (a repository mid-transition loses nothing).
fn fold(changelog: &str, version: &str, fragments: &[String]) -> Result<String, String> {
    let crlf = changelog.contains("\r\n");
    let text = changelog.replace("\r\n", "\n");
    if has_version_heading(&text, version) {
        return Err(format!("{FILE} already has a `## v{version}` section"));
    }
    let Some((head, end)) = unreleased_section(&text) else {
        return Err(format!("{FILE} has no `## Unreleased` heading"));
    };
    let mut parts: Vec<String> = Vec::new();
    let old = text[head..end].trim();
    if !old.is_empty() {
        parts.push(old.to_string());
    }
    parts.extend(fragments.iter().cloned());
    let mut res = text[..head].to_string();
    if !res.ends_with('\n') {
        res.push('\n');
    }
    res.push_str(&format!("\n## v{version}\n\n{}\n", parts.join("\n\n")));
    let rest = &text[end..];
    if !rest.is_empty() {
        res.push('\n');
        res.push_str(rest);
    }
    Ok(if crlf { res.replace('\n', "\r\n") } else { res })
}

/// Fragment names (`x.md`) in a git-log stream, earliest first. The stream is
/// `git log --first-parent -m --diff-filter=A --name-only -z --format= --reverse`:
/// NUL-separated paths, a path repeated if re-added (the first sighting wins).
fn order_from_log(log: &[u8]) -> Vec<String> {
    let prefix = format!("{DIR}/");
    let mut seen: Vec<String> = Vec::new();
    for tok in log.split(|b| *b == 0) {
        let Ok(p) = std::str::from_utf8(tok) else {
            continue;
        };
        let p = p.trim_matches('\n');
        if let Some(name) = p.strip_prefix(&prefix) {
            if !name.contains('/') && !seen.iter().any(|s| s == name) {
                seen.push(name.to_string());
            }
        }
    }
    seen
}

fn repo_root() -> Result<PathBuf, String> {
    crate::git::stdout(&["rev-parse", "--show-toplevel"])
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| "not inside a git repository".to_string())
}

/// The fragments: regular `*.md` files directly in `changes/`, other than
/// README, as `(name, text)` in name order. A symlink is ignored.
fn read_fragments(root: &Path) -> Result<Vec<(String, String)>, String> {
    let dir = root.join(DIR);
    let mut names = Vec::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read {DIR}/: {e}")),
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if ft.is_file() && name.ends_with(".md") && !name.eq_ignore_ascii_case("README.md") {
            names.push(name);
        }
    }
    names.sort();
    let mut res = Vec::new();
    for n in names {
        let text = std::fs::read_to_string(dir.join(&n))
            .map_err(|e| format!("cannot read {DIR}/{n}: {e}"))?;
        res.push((n, text));
    }
    Ok(res)
}

/// What is wrong with the fragments themselves, one line each.
fn fragment_problems(fragments: &[(String, String)]) -> Vec<String> {
    let mut v = Vec::new();
    for (n, t) in fragments {
        if t.trim_start().starts_with("---") {
            v.push(format!(
                "{DIR}/{n}: starts with `---`, which is reserved for front matter; start with the note's text"
            ));
        } else if is_empty_fragment(t) {
            v.push(format!("{DIR}/{n}: holds no note (only the placeholder or blank); write it or delete the file"));
        }
    }
    v
}

fn usage() -> i32 {
    eprintln!("usage: {BIN} changelog new [<slug>]");
    eprintln!("       {BIN} changelog collect <version> [--dry-run]");
    eprintln!("       {BIN} changelog check [--base <ref>]");
    eprintln!("(`{BIN} changelog --help` says more)");
    2
}

fn help() -> i32 {
    out(&format!(
        "{BIN} changelog — release notes as one file per pull request"
    ));
    out("");
    out("  new [<slug>]            write changes/<slug>.md (slug: the branch name) to fill in");
    out("  collect <version>       fold changes/*.md into `## v<version>` below `## Unreleased`,");
    out("                          in merge order, and delete them; stages and commits nothing");
    out("                          [--dry-run: print what would happen, write nothing]");
    out("  check [--base <ref>]    refuse a direct edit under `## Unreleased` (base: the");
    out("                          merge-base with origin/main) and any empty fragment");
    0
}

/// `amont changelog …`; `args` is what follows the verb.
pub fn command(args: &[OsString]) -> i32 {
    let words: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let Some(verb) = words.first() else {
        eprintln!("{BIN}: changelog: no subcommand (new, collect or check)");
        return usage();
    };
    let rest = &words[1..];
    match verb.as_str() {
        "new" => {
            if rest.len() > 1 || rest.iter().any(|a| a.starts_with('-')) {
                eprintln!("{BIN}: changelog new: takes at most one slug");
                return usage();
            }
            run_new(rest.first().map(String::as_str))
        }
        "collect" => {
            let dry = rest.iter().any(|a| a == "--dry-run");
            let pos: Vec<&String> = rest.iter().filter(|a| *a != "--dry-run").collect();
            if pos.len() != 1 || pos[0].starts_with('-') {
                eprintln!("{BIN}: changelog collect: needs exactly one version (1.2.3 or v1.2.3)");
                return usage();
            }
            let Some(version) = parse_version(pos[0]) else {
                eprintln!(
                    "{BIN}: changelog collect: {:?} is not a version (1.2.3, v1.2.3 or 1.2.3-rc.1)",
                    pos[0]
                );
                return usage();
            };
            run_collect(&version, dry)
        }
        "check" => {
            let mut base = None;
            let mut it = rest.iter();
            while let Some(a) = it.next() {
                if a == "--base" {
                    match it.next() {
                        Some(v) => base = Some(v.clone()),
                        None => {
                            eprintln!("{BIN}: changelog check: --base needs a ref");
                            return usage();
                        }
                    }
                } else if let Some(v) = a.strip_prefix("--base=") {
                    base = Some(v.to_string());
                } else {
                    eprintln!("{BIN}: changelog check: unexpected {a:?}");
                    return usage();
                }
            }
            run_check(base.as_deref())
        }
        "--help" | "-h" | "help" => help(),
        other => {
            eprintln!("{BIN}: changelog: unknown subcommand {other:?}");
            usage()
        }
    }
}

fn run_new(slug: Option<&str>) -> i32 {
    let root = match repo_root() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{BIN}: changelog new: {e}");
            return 1;
        }
    };
    let slug = match slug {
        Some(s) => {
            if !valid_slug(s) {
                eprintln!(
                    "{BIN}: changelog new: {s:?} is not a slug: letters, digits, `.`, `_`, `-`, starting with a letter or digit, and not README"
                );
                return usage();
            }
            s.to_string()
        }
        None => {
            let branch = crate::git::stdout(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
            let derived = branch
                .filter(|b| b != "main" && b != "master")
                .map(|b| slugify(&b))
                .filter(|s| valid_slug(s));
            match derived {
                Some(s) => s,
                None => {
                    eprintln!(
                        "{BIN}: changelog new: no slug to take from the branch (detached, main or empty); run `{BIN} changelog new <slug>`"
                    );
                    return usage();
                }
            }
        }
    };
    let dir = root.join(DIR);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("{BIN}: changelog new: cannot create {DIR}/: {e}");
        return 1;
    }
    let path = dir.join(format!("{slug}.md"));
    let made = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| f.write_all(PLACEHOLDER.as_bytes()));
    match made {
        Ok(()) => {
            out(&format!("{DIR}/{slug}.md"));
            eprintln!("{BIN}: edit {DIR}/{slug}.md: replace the placeholder with the release note");
            0
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            eprintln!(
                "{BIN}: changelog new: {DIR}/{slug}.md exists; edit it, or run `{BIN} changelog new <other-slug>`"
            );
            1
        }
        Err(e) => {
            eprintln!("{BIN}: changelog new: cannot write {DIR}/{slug}.md: {e}");
            1
        }
    }
}

fn run_collect(version: &str, dry: bool) -> i32 {
    let root = match repo_root() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{BIN}: changelog collect: {e}");
            return 1;
        }
    };
    let root_s = root.to_string_lossy().into_owned();
    let fragments = match read_fragments(&root) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{BIN}: changelog collect: {e}");
            return 1;
        }
    };
    if fragments.is_empty() {
        eprintln!("{BIN}: changelog collect: {DIR}/ has no fragment to collect; write one with `{BIN} changelog new`");
        return 1;
    }
    let problems = fragment_problems(&fragments);
    if !problems.is_empty() {
        for p in &problems {
            eprintln!("{BIN}: changelog collect: {p}");
        }
        return 1;
    }
    let shallow = crate::git::stdout(&["-C", &root_s, "rev-parse", "--is-shallow-repository"])
        .is_some_and(|s| s == "true");
    let log = crate::git::stdout_raw(&[
        "-C",
        &root_s,
        "-c",
        "core.quotepath=off",
        "log",
        "--first-parent",
        "-m",
        "--diff-filter=A",
        "--name-only",
        "-z",
        "--format=",
        "--reverse",
        "--",
        DIR,
    ])
    .unwrap_or_default();
    if shallow {
        eprintln!("{BIN}: changelog collect: shallow clone: the merge order may be incomplete; unknown fragments go by name");
    }
    let order = order_from_log(&log);
    let rank = |n: &str| order.iter().position(|o| o == n).unwrap_or(usize::MAX);
    let mut sorted: Vec<&(String, String)> = fragments.iter().collect();
    sorted.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then_with(|| a.0.cmp(&b.0)));
    let bodies: Vec<String> = sorted
        .iter()
        .map(|(_, t)| t.replace("\r\n", "\n").trim().to_string())
        .collect();

    let path = root.join(FILE);
    let changelog = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{BIN}: changelog collect: cannot read {FILE}: {e}");
            return 1;
        }
    };
    let new_text = match fold(&changelog, version, &bodies) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{BIN}: changelog collect: {e}");
            return 1;
        }
    };
    let tag = if dry { "dry run: " } else { "" };
    if !dry {
        if let Err(e) = write_atomic(&path, &new_text) {
            eprintln!("{BIN}: changelog collect: cannot write {FILE}: {e}");
            return 1;
        }
        let mut left = Vec::new();
        for (n, _) in &sorted {
            if let Err(e) = std::fs::remove_file(root.join(DIR).join(n)) {
                left.push((n.clone(), e));
            }
        }
        let _ = std::fs::remove_dir(root.join(DIR));
        if !left.is_empty() {
            eprintln!("{BIN}: changelog collect: {FILE} is updated, but these fragments stayed:");
            for (n, e) in &left {
                eprintln!("  {DIR}/{n}: {e}");
                eprintln!("  rm {DIR}/{n}");
            }
            eprintln!("then `git add -A -- {FILE} {DIR}`");
            return 1;
        }
    }
    for (n, _) in &sorted {
        out(&format!("{tag}collected {DIR}/{n} into ## v{version}"));
    }
    if dry {
        out("dry run: nothing written");
    } else {
        out(&format!("next: git add -A -- {FILE} {DIR}"));
    }
    0
}

/// Write `text` over `path` through a temp file in the same directory.
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("md.amont-tmp");
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        if let Ok(meta) = std::fs::metadata(path) {
            let _ = std::fs::set_permissions(&tmp, meta.permissions());
        }
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

fn run_check(base: Option<&str>) -> i32 {
    let root = match repo_root() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{BIN}: changelog check: {e}");
            return 1;
        }
    };
    let root_s = root.to_string_lossy().into_owned();
    let mut bad = false;
    match read_fragments(&root) {
        Ok(f) => {
            for p in fragment_problems(&f) {
                eprintln!("{BIN}: changelog check: {p}");
                bad = true;
            }
        }
        Err(e) => {
            eprintln!("{BIN}: changelog check: {e}");
            return 1;
        }
    }
    let current = match std::fs::read_to_string(root.join(FILE)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return i32::from(bad),
        Err(e) => {
            eprintln!("{BIN}: changelog check: cannot read {FILE}: {e}");
            return 1;
        }
    };
    let base_ref = match base {
        Some(b) => {
            let spec = format!("{b}^{{commit}}");
            if crate::git::stdout(&["-C", &root_s, "rev-parse", "--verify", "--quiet", &spec])
                .is_none()
            {
                eprintln!(
                    "{BIN}: changelog check: cannot resolve --base {b:?}; pass a ref that exists"
                );
                return 1;
            }
            b.to_string()
        }
        None => {
            let found = ["origin/main", "main"]
                .iter()
                .find_map(|r| crate::git::stdout(&["-C", &root_s, "merge-base", "HEAD", r]));
            match found {
                Some(s) => s,
                None => {
                    eprintln!("{BIN}: changelog check: no merge-base with origin/main or main; pass `--base <ref>`");
                    return 1;
                }
            }
        }
    };
    let spec = format!("{base_ref}:{FILE}");
    let base_text = if crate::git::succeeds(&["-C", &root_s, "cat-file", "-e", &spec]) {
        match crate::git::stdout_raw(&["-C", &root_s, "show", &spec]) {
            Some(b) => String::from_utf8_lossy(&b).into_owned(),
            None => {
                eprintln!("{BIN}: changelog check: git could not read {spec}; pass `--base <ref>`");
                return 1;
            }
        }
    } else {
        String::new()
    };
    let now = unreleased_body(&current).unwrap_or_default();
    let then = unreleased_body(&base_text).unwrap_or_default();
    if !now.is_empty() && now != then {
        eprintln!(
            "{BIN}: changelog check: {FILE} changed under `## Unreleased`; release notes go in a fragment now: `{BIN} changelog new`, and undo the edit in {FILE}"
        );
        bad = true;
    }
    i32::from(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_alone_is_empty() {
        assert!(is_empty_fragment(PLACEHOLDER));
        assert!(is_empty_fragment("<!-- a -->\n\n<!-- b -->"));
        assert!(!is_empty_fragment("<!-- a -->\nSomething."));
        assert!(is_empty_fragment("<!-- never closed"));
    }

    #[test]
    fn slugs() {
        assert!(valid_slug("t18-x_1.2"));
        for bad in ["", "-x", ".x", "a/b", "README", "readme", "a b", ".."] {
            assert!(!valid_slug(bad), "{bad}");
        }
        assert_eq!(slugify("prog/drive-only/t18"), "prog-drive-only-t18");
        assert_eq!(slugify("-.x"), "x");
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("v1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(parse_version("1.2.3-rc.1").as_deref(), Some("1.2.3-rc.1"));
        for bad in ["1.2", "v1.2.x", "1.2.3\n# x", "", "1.2.3-", "a.b.c", "1..3"] {
            assert!(parse_version(bad).is_none(), "{bad:?}");
        }
    }

    const BASE: &str = "# Changelog\n\nintro\n\n## Unreleased\n\n## v1.0.0\n\nold\n";

    #[test]
    fn folds_in_order_below_unreleased() {
        let got = fold(BASE, "1.1.0", &["first".into(), "second".into()]).unwrap();
        assert_eq!(
            got,
            "# Changelog\n\nintro\n\n## Unreleased\n\n## v1.1.0\n\nfirst\n\nsecond\n\n## v1.0.0\n\nold\n"
        );
    }

    #[test]
    fn folds_old_unreleased_text_first() {
        let t = "## Unreleased\n\nlegacy\n\n## v1.0.0\n\nold\n";
        let got = fold(t, "1.1.0", &["new".into()]).unwrap();
        assert_eq!(
            got,
            "## Unreleased\n\n## v1.1.0\n\nlegacy\n\nnew\n\n## v1.0.0\n\nold\n"
        );
    }

    #[test]
    fn unreleased_at_the_end_of_the_file() {
        let got = fold("## Unreleased\n", "1.0.0", &["n".into()]).unwrap();
        assert_eq!(got, "## Unreleased\n\n## v1.0.0\n\nn\n");
        let got = fold("## Unreleased", "1.0.0", &["n".into()]).unwrap();
        assert_eq!(got, "## Unreleased\n\n## v1.0.0\n\nn\n");
    }

    #[test]
    fn crlf_is_kept() {
        let t = BASE.replace('\n', "\r\n");
        let got = fold(&t, "1.1.0", &["a".into()]).unwrap();
        assert!(got.contains("## v1.1.0\r\n\r\na\r\n"));
        assert!(!got.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn a_fence_hides_headings() {
        let t = "## Unreleased\n\n```\n## v9.9.9\n## Unreleased\n```\n\n## v1.0.0\n";
        let (a, b) = unreleased_section(t).unwrap();
        assert!(t[a..b].contains("## Unreleased"));
        assert!(t[b..].starts_with("## v1.0.0"));
        assert!(!has_version_heading(t, "9.9.9"));
        assert!(has_version_heading(t, "1.0.0"));
    }

    #[test]
    fn refusals() {
        assert!(fold(BASE, "1.0.0", &["x".into()])
            .unwrap_err()
            .contains("already"));
        assert!(fold("# x\n", "1.0.0", &["x".into()])
            .unwrap_err()
            .contains("Unreleased"));
    }

    #[test]
    fn the_log_gives_first_sightings_in_order() {
        let log = b"changes/b.md\0changes/a.md\0\0changes/b.md\0changes/sub/x.md\0other.md\0";
        assert_eq!(order_from_log(log), vec!["b.md", "a.md"]);
    }

    #[test]
    fn body_of_unreleased() {
        assert_eq!(unreleased_body(BASE).as_deref(), Some(""));
        assert_eq!(
            unreleased_body("## Unreleased\r\n\r\nx\r\n\r\n## v1\r\n").as_deref(),
            Some("x")
        );
        assert_eq!(unreleased_body("# none\n"), None);
    }

    #[test]
    fn reserved_front_matter_and_empties_are_named() {
        let f = vec![
            ("a.md".to_string(), "---\ntitle: x\n---\nbody".to_string()),
            ("b.md".to_string(), PLACEHOLDER.to_string()),
            ("c.md".to_string(), "fine".to_string()),
        ];
        let p = fragment_problems(&f);
        assert_eq!(p.len(), 2);
        assert!(p[0].contains("a.md") && p[1].contains("b.md"));
    }
}
