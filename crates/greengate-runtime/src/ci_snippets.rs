//! `greengate ci-snippets` — the marked parts of a repository's CI workflows
//! match the greengate that is installed.
//!
//! greengate's CI templates carry parts that are copied verbatim into a
//! consumer's workflows, between two marker lines:
//!
//! ```text
//! # >>> greengate <name> (keep every copy identical)
//! <body>
//! # <<< greengate <name>
//! ```
//!
//! The binary embeds each body (`templates/ci-snippets/<slug>.txt`, held equal
//! to the templates that mark it by a test) and compares it with the copy. The
//! body is compared after removing the common indentation of its non-blank
//! lines and the trailing whitespace of each line, `\r` included. The marker
//! syntax and the names in [`SNIPPETS`] are public: a consumer's files depend
//! on them.
//!
//! The comparison ([`inspect`]) is a calculation over text; reading and
//! writing the files is [`workflows`], [`write_atomically`] and [`run`].

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::names::BIN;

/// One snippet a consumer may copy: its marker name and its body, dedented.
/// The body of `sign evidence` holds `{forge_dir}`, the directory the
/// workflow file sits under (`.github` or `.forgejo`).
pub struct Snippet {
    pub name: &'static str,
    pub body: &'static str,
}

/// THE table: the one source of the known names, for the unknown-name
/// warning, `--help` and the tests. Alphabetical, as the warning prints it.
/// `red-main labels` is deprecated: no template marks it, and it stays here
/// so a copy that already carries it still matches (removed after
/// ticket-vision moves to `main-tests labels`).
pub const SNIPPETS: [Snippet; 13] = [
    Snippet {
        name: "failing tests go",
        body: include_str!("../templates/ci-snippets/failing-tests-go.txt"),
    },
    Snippet {
        name: "failing tests js",
        body: include_str!("../templates/ci-snippets/failing-tests-js.txt"),
    },
    Snippet {
        name: "failing tests python",
        body: include_str!("../templates/ci-snippets/failing-tests-python.txt"),
    },
    Snippet {
        name: "failing tests rust",
        body: include_str!("../templates/ci-snippets/failing-tests-rust.txt"),
    },
    Snippet {
        name: "main note",
        body: include_str!("../templates/ci-snippets/main-note.txt"),
    },
    Snippet {
        name: "main verified",
        body: include_str!("../templates/ci-snippets/main-verified.txt"),
    },
    Snippet {
        name: "main-tests labels",
        body: include_str!("../templates/ci-snippets/main-tests-labels.txt"),
    },
    Snippet {
        name: "project mode",
        body: include_str!("../templates/ci-snippets/project-mode.txt"),
    },
    Snippet {
        name: "pull-request mode",
        body: include_str!("../templates/ci-snippets/pull-request-mode.txt"),
    },
    Snippet {
        name: "red-main labels",
        body: include_str!("../templates/ci-snippets/red-main-labels.txt"),
    },
    Snippet {
        name: "release evidence",
        body: include_str!("../templates/ci-snippets/release-evidence.txt"),
    },
    Snippet {
        name: "sign evidence",
        body: include_str!("../templates/ci-snippets/sign-evidence.txt"),
    },
    Snippet {
        name: "verified gate",
        body: include_str!("../templates/ci-snippets/verified-gate.txt"),
    },
];

/// The placeholder in a snippet that names the forge's directory.
pub const FORGE_DIR_PLACEHOLDER: &str = "{forge_dir}";

/// The directories scanned, relative to the root. Only these two: a new forge
/// directory needs a placeholder value here before its workflows are read.
const DIRS: [(&str, &str); 2] = [
    (".github", ".github/workflows"),
    (".forgejo", ".forgejo/workflows"),
];

const OPEN_PREFIX: &str = "# >>> greengate ";
const OPEN_SUFFIX: &str = " (keep every copy identical)";
const CLOSE_PREFIX: &str = "# <<< greengate ";

/// The literal sentence the template's block used to carry, and the variable
/// that replaced it.
const OLD_SENTENCE: &str = "deferred to main:";
const SENTENCE_VARIABLE: &str = "DEFERRED_TO_MAIN";

/// The known names, one per line and indented, as the warning and `--help`
/// print them, so that none of them wraps at 80 columns.
pub fn known_names() -> String {
    SNIPPETS
        .iter()
        .map(|s| format!("  {}", s.name))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What `greengate ci-snippets --help` prints.
pub fn help() -> String {
    format!(
        "usage: {BIN} ci-snippets [--check] [--root <dir>]\n\
         \n\
         Compare the marked blocks of this repository's CI workflows\n\
         (*.yaml and *.yml under .github/workflows and .forgejo/workflows)\n\
         with the copies this {BIN} {version} embeds, and rewrite the ones\n\
         that differ. A block is the lines between\n\
         \x20 {OPEN_PREFIX}<name>{OPEN_SUFFIX}\n\
         \x20 {CLOSE_PREFIX}<name>\n\
         compared after removing common indentation and trailing whitespace.\n\
         \n\
         options:\n\
         \x20 --check        write nothing; report each differing block on stderr\n\
         \x20 --root <dir>   the repository root (default: the current repository)\n\
         \x20 -h, --help     this text\n\
         \n\
         known names:\n{names}\n\
         \n\
         exit codes:\n\
         \x20 0  every block matches, or was rewritten\n\
         \x20 1  a block differs (--check)\n\
         \x20 2  usage error\n\
         \x20 3  an unpaired marker, a file that could not be read or written, or no git\n\
         \x20    repository to take the root from; wins over 1\n",
        version = env!("CARGO_PKG_VERSION"),
        names = known_names(),
    )
}

/// How one marked block stands against this binary's snippet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Matches,
    /// `drops_deferred_sentence`: the replaced body held a literal
    /// `deferred to main:` sentence and no `DEFERRED_TO_MAIN`, so the sentence
    /// is gone from the rewritten block.
    Differs {
        drops_deferred_sentence: bool,
    },
    /// A name this binary does not know: not a difference, a newer template
    /// may carry a name this binary predates.
    Unknown,
}

impl Status {
    pub fn is_differs(self) -> bool {
        matches!(self, Status::Differs { .. })
    }
}

/// One marked block of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    /// The opening marker's line, counted from 1.
    pub line: usize,
    pub status: Status,
}

/// A marker with no partner, named by the line of the one that has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpaired {
    pub name: String,
    pub line: usize,
}

/// What [`inspect`] found in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub found: Vec<Found>,
    /// The file's text with every differing block replaced; equal to the
    /// input when nothing differs.
    pub rewritten: String,
}

enum Marker<'a> {
    Open(&'a str),
    Close(&'a str),
}

fn marker(line: &str) -> Option<Marker<'_>> {
    let text = line.trim();
    if let Some(rest) = text.strip_prefix(OPEN_PREFIX) {
        return rest.strip_suffix(OPEN_SUFFIX).map(Marker::Open);
    }
    text.strip_prefix(CLOSE_PREFIX)
        .map(|name| Marker::Close(name.trim()))
}

/// Whether any line of `text` is a marker, opening or closing. The cheap test
/// that comes before any comparison.
pub fn has_marker(text: &str) -> bool {
    text.lines().any(|l| marker(l).is_some())
}

fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

fn common_prefix<'a>(a: &'a str, b: &str) -> &'a str {
    let same = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    &a[..same]
}

/// The body's lines with the common indentation of the non-blank ones removed
/// and each line's trailing whitespace trimmed.
fn normalise<'a>(lines: impl Iterator<Item = &'a str> + Clone) -> Vec<String> {
    let common = lines
        .clone()
        .filter(|l| !l.trim().is_empty())
        .map(indent_of)
        .reduce(common_prefix)
        .unwrap_or("");
    lines
        .map(|l| {
            let stripped = l
                .strip_prefix(common)
                .unwrap_or_else(|| l.trim_start_matches([' ', '\t']));
            stripped.trim_end().to_string()
        })
        .collect()
}

fn snippet_for(name: &str) -> Option<&'static Snippet> {
    SNIPPETS.iter().find(|s| s.name == name)
}

/// The lines of `wanted` at `indent`, each ended by `eol`, with blank lines
/// written empty.
fn replacement(wanted: &str, indent: &str, eol: &str) -> String {
    let mut text = String::new();
    for line in wanted.lines() {
        if !line.trim().is_empty() {
            text.push_str(indent);
            text.push_str(line.trim_end());
        }
        text.push_str(eol);
    }
    text
}

/// Compare every marked block of `text` with the snippet of its name, and
/// build the text with the differing ones replaced. `forge_dir` is the first
/// path component of the workflow file.
///
/// A replaced body sits at the opening marker's indentation, with blank lines
/// written empty, and every line ends as the opening marker's line does.
pub fn inspect(text: &str, forge_dir: &str) -> Result<Inspection, Unpaired> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut found = Vec::new();
    let mut rewritten = String::with_capacity(text.len());
    let mut at = 0;
    while at < lines.len() {
        let open = at;
        match marker(lines[open]) {
            None => {
                rewritten.push_str(lines[open]);
                at += 1;
            }
            Some(Marker::Close(name)) => {
                return Err(Unpaired {
                    name: name.to_string(),
                    line: open + 1,
                });
            }
            Some(Marker::Open(name)) => {
                let unpaired = || Unpaired {
                    name: name.to_string(),
                    line: open + 1,
                };
                let close = (open + 1..lines.len())
                    .find_map(|i| match marker(lines[i]) {
                        Some(Marker::Close(n)) if n == name => Some(Ok(i)),
                        Some(_) => Some(Err(unpaired())),
                        None => None,
                    })
                    .ok_or_else(unpaired)??;
                let body = &lines[open + 1..close];
                rewritten.push_str(lines[open]);
                let mut entry = Found {
                    name: name.to_string(),
                    line: open + 1,
                    status: Status::Unknown,
                };
                match snippet_for(name) {
                    None => body.iter().for_each(|l| rewritten.push_str(l)),
                    Some(snippet) => {
                        let wanted = snippet.body.replace(FORGE_DIR_PLACEHOLDER, forge_dir);
                        let expected = normalise(wanted.lines());
                        if normalise(body.iter().copied()) == expected {
                            entry.status = Status::Matches;
                            body.iter().for_each(|l| rewritten.push_str(l));
                        } else {
                            let old = body.concat();
                            entry.status = Status::Differs {
                                drops_deferred_sentence: old.contains(OLD_SENTENCE)
                                    && !old.contains(SENTENCE_VARIABLE),
                            };
                            let indent = indent_of(lines[open]);
                            let eol = if lines[open].ends_with("\r\n") {
                                "\r\n"
                            } else {
                                "\n"
                            };
                            rewritten.push_str(&replacement(&wanted, indent, eol));
                        }
                    }
                }
                rewritten.push_str(lines[close]);
                found.push(entry);
                at = close + 1;
            }
        }
    }
    Ok(Inspection { found, rewritten })
}

/// One workflow file under the root.
pub struct Workflow {
    /// Relative to the root, with `/`.
    pub relative: String,
    pub path: PathBuf,
    /// `.github` or `.forgejo`.
    pub forge_dir: &'static str,
    /// `None` when the file is not UTF-8.
    pub text: Option<String>,
}

/// Why the workflow files could not be listed or read.
#[derive(Debug)]
pub enum WorkflowError {
    /// The workflow directory could not be opened.
    Directory {
        dir: &'static str,
        source: std::io::Error,
    },
    /// An entry of the workflow directory could not be read.
    Entry {
        dir: &'static str,
        source: std::io::Error,
    },
    /// A workflow file could not be read.
    File {
        relative: String,
        source: std::io::Error,
    },
}

impl std::fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkflowError::Directory { dir, source } | WorkflowError::Entry { dir, source } => {
                write!(f, "{dir}: {source}")
            }
            WorkflowError::File { relative, source } => write!(f, "{relative}: {source}"),
        }
    }
}

impl std::error::Error for WorkflowError {}

/// Every `*.yaml` and `*.yml` directly under the two workflow directories of
/// `root`, in a fixed order. A directory that does not exist has none.
pub fn workflows(root: &Path) -> Result<Vec<Workflow>, WorkflowError> {
    let mut all = Vec::new();
    for (forge_dir, dir) in DIRS {
        let entries = match std::fs::read_dir(root.join(dir)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => return Err(WorkflowError::Directory { dir, source }),
        };
        // The lossy name only sorts and is shown; the file is read by the
        // path the directory entry gave.
        let mut found: Vec<(String, PathBuf)> = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| WorkflowError::Entry { dir, source })?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_yaml = name.ends_with(".yaml") || name.ends_with(".yml");
            if is_yaml && entry.path().is_file() {
                found.push((name, entry.path()));
            }
        }
        found.sort();
        for (name, path) in found {
            let relative = format!("{dir}/{name}");
            let bytes = std::fs::read(&path).map_err(|source| WorkflowError::File {
                relative: relative.clone(),
                source,
            })?;
            all.push(Workflow {
                relative,
                path,
                forge_dir,
                text: String::from_utf8(bytes).ok(),
            });
        }
    }
    Ok(all)
}

/// Write `text` over `path` so an interrupt leaves the old bytes or the new:
/// to a temporary file in the same directory, with the original's mode, then
/// renamed over it. A symlink is followed, so the link stays a link and its
/// target is rewritten. A stale temporary file of the same name (an earlier
/// interrupted run of this process id) is removed and the write retried once.
///
/// Each file is replaced atomically; a rewrite of several files is atomic per
/// file, not as a set.
pub fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    let target = std::fs::canonicalize(path)?;
    let dir = target.parent().unwrap_or_else(|| Path::new("."));
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temporary = dir.join(format!(".{name}.{BIN}-{}.tmp", std::process::id()));
    let write_once = || {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::set_permissions(&temporary, std::fs::metadata(&target)?.permissions())?;
        std::fs::rename(&temporary, &target)
    };
    let mut write_outcome = write_once();
    if matches!(&write_outcome, Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists) {
        write_outcome = std::fs::remove_file(&temporary).and_then(|()| write_once());
    }
    if write_outcome.is_err() {
        let _ = std::fs::remove_file(&temporary); // the write's own error is the one reported
    }
    write_outcome
}

/// `ci-snippets` without or with `--check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Check,
    Rewrite,
}

/// The `differs` line, as `--check` prints it.
fn differs_line(file: &str, found: &Found) -> String {
    format!(
        "{file}:{}: {} differs from {BIN} {}: run {BIN} ci-snippets",
        found.line,
        found.name,
        env!("CARGO_PKG_VERSION")
    )
}

/// How `ci-snippets` ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Every block matches, or was rewritten.
    Match,
    /// A block differs (`--check`).
    Differs,
    /// An unpaired marker, a file that could not be read or written, or no
    /// git repository to take the root from.
    UnpairedOrIo,
}

impl Exit {
    /// The process exit status.
    pub fn code(self) -> i32 {
        match self {
            Exit::Match => 0,
            Exit::Differs => 1,
            Exit::UnpairedOrIo => 3,
        }
    }
}

/// Write one line to `to`.
fn emit(to: &mut impl Write, line: std::fmt::Arguments<'_>) {
    let _ = writeln!(to, "{line}"); // EPIPE: the reader is gone; the exit status carries the result
}

/// What the comparison found in one file.
struct Compared<'a> {
    file: &'a Workflow,
    inspection: Inspection,
}

impl Compared<'_> {
    fn differs(&self) -> bool {
        self.inspection.found.iter().any(|f| f.status.is_differs())
    }
}

fn summary(known: usize, files: usize, unknown: usize, skipped: usize) -> String {
    let mut line = if known + unknown == 0 {
        "ci-snippets: no marked block".to_string()
    } else {
        format!(
            "ci-snippets: {known} block(s) in {files} file(s) match {BIN} {}",
            env!("CARGO_PKG_VERSION")
        )
    };
    if unknown > 0 {
        line.push_str(&format!(", {unknown} unknown, not compared"));
    }
    if skipped > 0 {
        line.push_str(&format!(", {skipped} skipped (not UTF-8)"));
    }
    line
}

/// Run `ci-snippets` over `root` and say how it ended: every block matches (or
/// was rewritten), a block differs under `--check`, or an unpaired marker or a
/// file that could not be read or written (which wins over a difference).
/// Standard output carries the result lines; standard error the findings.
pub fn run(root: &Path, mode: Mode, out: &mut impl Write, err: &mut impl Write) -> Exit {
    let files = match workflows(root) {
        Ok(files) => files,
        Err(why) => {
            emit(
                err,
                format_args!("{BIN}: ci-snippets: {why}; no file was changed"),
            );
            return Exit::UnpairedOrIo;
        }
    };
    let mut compared: Vec<Compared> = Vec::new();
    let mut unpaired = 0;
    let mut unknown = 0;
    let mut skipped = 0;
    for file in &files {
        let Some(text) = &file.text else {
            skipped += 1;
            emit(
                err,
                format_args!("warning: {}: not UTF-8, not compared", file.relative),
            );
            continue;
        };
        match inspect(text, file.forge_dir) {
            Err(marker_error) => {
                unpaired += 1;
                emit(
                    err,
                    format_args!(
                        "{}:{}: unpaired marker {}: add the matching marker or remove this line; no file was changed",
                        file.relative, marker_error.line, marker_error.name
                    ),
                );
            }
            Ok(inspection) => {
                for found in inspection
                    .found
                    .iter()
                    .filter(|f| f.status == Status::Unknown)
                {
                    unknown += 1;
                    emit(
                        err,
                        format_args!(
                            "warning: {}:{}: unknown snippet {}",
                            file.relative, found.line, found.name
                        ),
                    );
                }
                compared.push(Compared { file, inspection });
            }
        }
    }
    if unknown > 0 {
        emit(
            err,
            format_args!(
                "warning: this {BIN} knows:\n{}\na typo is the usual cause",
                known_names()
            ),
        );
    }
    let known: usize = compared
        .iter()
        .map(|c| {
            c.inspection
                .found
                .iter()
                .filter(|f| f.status != Status::Unknown)
                .count()
        })
        .sum();
    let with_known = compared
        .iter()
        .filter(|c| {
            c.inspection
                .found
                .iter()
                .any(|f| f.status != Status::Unknown)
        })
        .count();
    let tally = summary(known, with_known, unknown, skipped);

    match mode {
        Mode::Check => {
            let mut differing = false;
            for compared_file in &compared {
                for found in compared_file
                    .inspection
                    .found
                    .iter()
                    .filter(|f| f.status.is_differs())
                {
                    differing = true;
                    emit(
                        err,
                        format_args!("{}", differs_line(&compared_file.file.relative, found)),
                    );
                }
            }
            if unpaired > 0 {
                return Exit::UnpairedOrIo;
            }
            if differing {
                return Exit::Differs;
            }
            emit(out, format_args!("{tally}"));
            Exit::Match
        }
        Mode::Rewrite => {
            if unpaired > 0 {
                return Exit::UnpairedOrIo;
            }
            let mut written: Vec<&str> = Vec::new();
            for compared_file in compared.iter().filter(|file| file.differs()) {
                if let Err(e) = write_atomically(
                    &compared_file.file.path,
                    &compared_file.inspection.rewritten,
                ) {
                    let done = if written.is_empty() {
                        "none".to_string()
                    } else {
                        written.join(", ")
                    };
                    emit(
                        err,
                        format_args!(
                            "{BIN}: ci-snippets: {}: could not be written: {e}; already written: {done}",
                            compared_file.file.relative
                        ),
                    );
                    return Exit::UnpairedOrIo;
                }
                written.push(&compared_file.file.relative);
                for found in compared_file
                    .inspection
                    .found
                    .iter()
                    .filter(|f| f.status.is_differs())
                {
                    emit(
                        out,
                        format_args!("{}: rewrote {}", compared_file.file.relative, found.name),
                    );
                    if let Status::Differs {
                        drops_deferred_sentence: true,
                    } = found.status
                    {
                        emit(
                            err,
                            format_args!(
                                "note: {}:{}: the replaced {} held a literal \"{OLD_SENTENCE}\" sentence; \
                                 the block now reads {SENTENCE_VARIABLE} from the step's env: set it there to keep the sentence",
                                compared_file.file.relative, found.line, found.name
                            ),
                        );
                    }
                }
            }
            emit(out, format_args!("{tally}"));
            Exit::Match
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(name: &str, body: &str) -> String {
        format!("{OPEN_PREFIX}{name}{OPEN_SUFFIX}\n{body}{CLOSE_PREFIX}{name}\n")
    }

    #[test]
    fn a_file_without_a_marker_has_none() {
        assert!(!has_marker("name: ci\n"));
        assert!(has_marker(&block("x", "")));
    }

    #[test]
    fn an_unpaired_opening_marker_is_named_by_its_own_line() {
        let text = format!("a\n  {OPEN_PREFIX}verified gate{OPEN_SUFFIX}\nb\n");
        let got = inspect(&text, ".github").unwrap_err();
        assert_eq!(
            got,
            Unpaired {
                name: "verified gate".into(),
                line: 2
            }
        );
    }

    #[test]
    fn a_closing_marker_alone_is_unpaired() {
        let text = format!("{CLOSE_PREFIX}project mode\n");
        assert_eq!(inspect(&text, ".github").unwrap_err().line, 1);
    }

    #[test]
    fn a_closing_marker_of_another_name_leaves_the_opening_unpaired() {
        let text = format!("{OPEN_PREFIX}project mode{OPEN_SUFFIX}\n{CLOSE_PREFIX}verified gate\n");
        let got = inspect(&text, ".github").unwrap_err();
        assert_eq!((got.name.as_str(), got.line), ("project mode", 1));
    }

    #[test]
    fn every_embedded_snippet_matches_itself_at_any_indent() {
        for snippet in &SNIPPETS {
            let wanted = snippet.body.replace(FORGE_DIR_PLACEHOLDER, ".github");
            let indented: String = wanted
                .lines()
                .map(|l| {
                    if l.is_empty() {
                        "\n".to_string()
                    } else {
                        format!("        {l}\n")
                    }
                })
                .collect();
            let text = block(snippet.name, &indented);
            let got = inspect(&text, ".github").unwrap();
            assert_eq!(got.found[0].status, Status::Matches, "{}", snippet.name);
            assert_eq!(got.rewritten, text);
        }
    }

    #[test]
    fn a_differing_block_is_rewritten_at_the_marker_indent_and_line_ending() {
        let text = format!(
            "\t{OPEN_PREFIX}verified gate{OPEN_SUFFIX}\r\n\told\r\n\t{CLOSE_PREFIX}verified gate\r\n"
        );
        let got = inspect(&text, ".github").unwrap();
        assert!(got.found[0].status.is_differs());
        assert!(got.rewritten.lines().all(|l| !l.ends_with(' ')));
        assert!(got.rewritten.contains("\r\n\tgg_verified_gate() {"));
        assert!(
            !got.rewritten.contains("\r\n\r\n"),
            "the snippet has no blank line, so none is written"
        );
        let again = inspect(&got.rewritten, ".github").unwrap();
        assert_eq!(again.found[0].status, Status::Matches);
        assert_eq!(again.rewritten, got.rewritten);
    }

    #[test]
    fn a_dropped_deferred_sentence_is_flagged_unless_the_variable_is_read() {
        let drops = |text: &str| {
            inspect(text, ".github").unwrap().found[0].status
                == Status::Differs {
                    drops_deferred_sentence: true,
                }
        };
        let old = "echo \"deferred to main: lint\"\n";
        let text = block("pull-request mode", old);
        assert!(drops(&text));
        let kept = block(
            "pull-request mode",
            "echo \"deferred to main: ${DEFERRED_TO_MAIN}\"\n",
        );
        assert!(!drops(&kept));
    }

    #[test]
    fn a_replacement_indents_every_line_but_the_blank_ones() {
        assert_eq!(
            replacement("a\n\n  b  \n \nc\n", "\t", "\r\n"),
            "\ta\r\n\r\n\t  b\r\n\r\n\tc\r\n"
        );
    }

    #[test]
    fn the_summary_counts_unknown_and_skipped() {
        assert_eq!(summary(0, 0, 0, 0), "ci-snippets: no marked block");
        let line = summary(7, 2, 1, 3);
        assert!(line.starts_with("ci-snippets: 7 block(s) in 2 file(s) match greengate "));
        assert!(line.ends_with(", 1 unknown, not compared, 3 skipped (not UTF-8)"));
    }
}
