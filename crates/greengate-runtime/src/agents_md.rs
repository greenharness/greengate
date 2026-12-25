//! `greengate agents-md` — a self-verifying pointer for coding agents.
//!
//! Deliberately NOT a prose contract and NOT a list of check names: both
//! drift from what the registry actually enforces the moment a check is
//! added, removed, or its severity changes — see `amont-fleet`'s
//! `severities` module doc for the canonical shape of that failure. This
//! generates a short block that instead tells an agent to ask
//! `greengate list --json`, which cannot go stale because it IS the registry.
//!
//! Never touches anything outside its own markers. An `AGENTS.md` a
//! repository already wrote is the repository's, not this tool's, to
//! rewrite — matching `greengate.conf`'s "declared, never assumed" posture.

use std::ops::Range;
use std::path::Path;

pub const START: &str = crate::names::AGENTS_START;
pub const END: &str = crate::names::AGENTS_END;

/// The 3.x marker pair. A file still carrying it is read as if it held the
/// new one, and the next write replaces the whole old block with a new one:
/// the only fallback, removed at the census once the fleet sweep has run.
const OLD_START: &str = crate::names::old::AGENTS_START;
const OLD_END: &str = crate::names::old::AGENTS_END;

/// Does `text` carry a marker of either pair? The opt-in test, answered from
/// the text alone.
pub fn has_markers(text: &str) -> bool {
    text.contains(START) || text.contains(OLD_START)
}

/// The block, START and END inclusive, always ending in exactly one newline.
///
/// The branch paragraph is rendered from `vocabulary::BRANCH_PREFIXES` — the
/// table `pre-push-branch-pattern` enforces — precisely so this file cannot
/// become a second, driftable copy of the rule. What the block says and what
/// the hook rejects are the same constant.
pub fn generate_block(settings: &crate::config::Settings) -> String {
    generate_block_for(settings, None)
}

/// The project-mode paragraph (ADR-0094), only for a manifest that declares
/// a mode: every repository without the key keeps its block byte for byte.
/// It describes what the file declares, trusted or not, so the block does
/// not differ between a machine that trusts the file and one that does not.
fn mode_paragraph(mode: Option<crate::project_mode::ProjectMode>) -> &'static str {
    use crate::project_mode::ProjectMode;
    match mode {
        None => "",
        Some(ProjectMode::Rnd) => {
            "This repository runs in project mode `rnd` (decisions ADR-0094): the\n\
test gates (cargo-test, run-tests-js, go-test, pytest, test-selected) run\n\
at neither commit nor push, so the test suite named above does not run\n\
before the push unless it is declared under another name; every other\n\
gate runs as declared, clippy, go-vet and pyright included. Each stage\n\
names the gates it drops once, in a `skipped by mode rnd` line. A pull\n\
request's CI only verifies the push gate's signed attestation of its\n\
head and posts the status `greensummit/push-gate`, which is its green;\n\
the full suite runs on each merge to main, and a red main is fixed\n\
forward. Run the tests your change needs yourself before pushing.\n\
\n"
        }
        Some(ProjectMode::Maintenance) => {
            "This repository runs in project mode `maintenance` (decisions ADR-0094):\n\
each gate runs at the stage this repository declares it, which\n\
`greengate list --json` reports. A gate declared at both commit and push,\n\
blocking at commit, is not repeated at push when every pushed commit, or\n\
the pushed tip, passed it at commit; it runs when any did not, and a\n\
commit-time run a busy host deferred to CI is deferred to CI again. CI\n\
runs the full suite on every pull request.\n\
\n"
        }
    }
}

/// The selector paragraph (ADR-0094, t12), only for a manifest that declares
/// a `test-selected` gate outside `rnd` (where the mode drops it). Like the
/// mode paragraph it describes what the file declares, trusted or not.
fn selector_paragraph(
    mode: Option<crate::project_mode::ProjectMode>,
    declared: Option<crate::policy::Stack>,
) -> &'static str {
    if declared.is_none() || mode == Some(crate::project_mode::ProjectMode::Rnd) {
        return "";
    }
    "Tests run through `greengate test-selected`, which picks the tests a\n\
change covers. When it cannot map a change, the commit or push is refused\n\
(exit 3) with a request in `.greengate/test-selection-request.md`. Answer\n\
in `.greengate/test-selection.md`: first line `tree <sha>` as the request\n\
gives it, then one test id per line, or `none`. Your answer only adds\n\
tests. To run the whole suite instead, set `GREENGATE_SELECTION=full`.\n\
\n"
}

/// [`generate_block`] for a repository whose manifest declares `mode`.
pub fn generate_block_for(
    settings: &crate::config::Settings,
    mode: Option<crate::project_mode::ProjectMode>,
) -> String {
    generate_block_with(settings, mode, None)
}

/// [`generate_block_for`], also saying which stack the manifest's
/// `test-selected` gate serves, when it declares one.
pub fn generate_block_with(
    settings: &crate::config::Settings,
    mode: Option<crate::project_mode::ProjectMode>,
    selector: Option<crate::policy::Stack>,
) -> String {
    let mode_paragraph = format!(
        "{}{}",
        mode_paragraph(mode),
        selector_paragraph(mode, selector)
    );
    let clocks = |secs: u64| match secs {
        0 => "no limit".to_string(),
        s => crate::hooks::common::human_secs(s),
    };
    let idle = clocks(crate::hooks::common::idle_timeout(settings));
    let ceiling = clocks(crate::hooks::common::check_timeout(settings));
    // A nested prefix (`prog/<slug>/<id>`) is the programme skill's own shape,
    // not one an agent picks for ordinary work: leaving it out keeps this block
    // the same in every repository until a repository's own text changes.
    let prefixes = crate::vocabulary::BRANCH_PREFIXES
        .iter()
        .filter(|p| !p.nested)
        .map(|p| p.name)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{START}\n\
\n\
## Git hooks (greengate)\n\
\n\
This repository enforces pre-commit / pre-push checks. Ask the registry\n\
rather than guessing before assuming a change is safe:\n\
\n\
```sh\n\
greengate list --json\n\
greengate list --json --stage pre-push --pushed  # exactly what pushing next gates\n\
```\n\
\n\
Each check reports its _effective_ severity (`block`/`warn`, including any\n\
`greengate.severity.*` override) and whether it fires here. The same output\n\
carries `commit_style`: the subject and description limits `commit-msg`\n\
enforces, and where the type's gitmoji is placed. It also carries\n\
`branch_style`: name a branch `<prefix>/<name>` BEFORE creating it —\n\
prefixes are {prefixes} — because `pre-push` refuses a\n\
new branch that breaks the pattern, at the end of the work instead of the\n\
start.\n\
\n\
`git commit` and `git push` both run their checks first, and neither is\n\
instant: pre-commit can invoke formatters, linters or clippy (a workspace\n\
build), and pre-push gates include the test suite. Push with `greengate land`:\n\
it runs every push gate the push owes on a snapshot of the exact commit,\n\
with no connection open, then pushes, and the push itself skips them (git\n\
connects before pre-push runs, and a remote may drop the idle session while a\n\
suite runs). A bare `git push` whose push gates have not run on its tree is\n\
refused at once (`greengate.pushGates refuse`, the default): run `greengate land`, or\n\
`greengate rehearse --wait` (or `greengate run --stamp`) first and push again. Push a\n\
release tag with `greengate land --tag <name>`: it runs the release audits on the\n\
tagged commit first, which a branch rehearsal never does, and refuses a `v*`\n\
tag off the default branch's first-parent line (tag the merge commit; override:\n\
`greengate.releaseBranch`). Where\n\
`greengate.rehearseOnCommit` is on, every commit already starts that rehearsal in\n\
the background and `--wait` only follows it. Give these commands the\n\
longest timeout your tooling allows, never its default: here a check is\n\
killed only after {idle} of silence or {ceiling} in total\n\
(`greengate.idleTimeout` / `greengate.timeout`) — and on Linux and macOS a silent\n\
check whose processes are busy on CPU is not \"silent\": it can run to the\n\
{ceiling} ceiling. A check waiting on a cargo or uv lock answers to\n\
`greengate.lockWait` instead, the silence budget stretches with the machine's\n\
load (`greengate.idleLoadScale`), and a heavy check (clippy, a test suite) may\n\
first queue for a host slot (`greengate.hostSlots`) while other worktrees run\n\
theirs. A test suite may legitimately run for most of that. If your tooling caps a foreground command below it,\n\
land with `greengate land --detach` in the foreground: it exits at once and\n\
prints the `greengate land --wait <receipt>` command, which follows the\n\
land and exits with its code; a `--wait` cut short by the cap exits 75 and is run again,\n\
and the land goes on meanwhile. A land run in the background instead is\n\
refused by agent guards: its result is unknown when the call returns. Run\n\
any other such command in the background and read its result when it exits —\n\
while it runs, a line a minute on stderr says which check is alive and\n\
when it last printed. A push killed mid-suite pushed nothing; a commit\n\
killed mid-check committed nothing, and your unstaged work stays parked\n\
until the next run says how to recover it. Neither is the checks failing —\n\
it is the timeout. Run both bare and check the effect (`git log --oneline\n\
-1`, `git ls-remote origin <branch>`): trimming their output with `| tail`\n\
reports the pipe's exit status, so a killed or rejected run reads as\n\
success.\n\
\n\
{mode_paragraph}\
Never bypass with `--no-verify`. To change enforcement, downgrade it\n\
intentionally instead:\n\
\n\
```sh\n\
git config greengate.severity.<check-id> warn\n\
```\n\
\n\
`commit-msg` takes neither `hook.skip` nor a severity override. Write the\n\
message it asks for, or change what it asks for — `greengate setup`, or\n\
`greengate.commit.*` directly.\n\
\n\
{END}\n"
    )
}

/// The `CLAUDE.md` pointer, START and END inclusive.
///
/// Claude Code loads `CLAUDE.md`; the tool-neutral convention is
/// `AGENTS.md`. Writing the whole block into both would be two copies to
/// drift apart, so the guidance keeps ONE home and this is a generated
/// signpost to it — inside the same markers, so `--check` reports a stale
/// pointer exactly as it reports a stale block. A hand-written "see
/// AGENTS.md" line is the one part that could rot silently; this cannot.
pub fn generate_pointer() -> String {
    format!(
        "{START}\n\
\n\
## Git hooks (greengate)\n\
\n\
This repository enforces pre-commit / pre-push checks that can REJECT a\n\
commit or a push. What runs, the branch-name rule, and why `git commit`\n\
and `git push` both need a long timeout — or a background run — are in\n\
[AGENTS.md](AGENTS.md) — read it before committing. Both files are\n\
generated: run `greengate agents-md` after changing either.\n\
\n\
{END}\n"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerState {
    /// Exactly one marker present, or `END` appears before `START` — a state
    /// this tool refuses to guess its way out of.
    Malformed,
}

/// The byte range to replace (markers inclusive, one trailing newline
/// consumed), or `None` when neither marker is present at all.
///
/// `start`/`end` are searched INDEPENDENTLY — not `end` searched only within
/// the text after a found `start` — so a file holding `END` with no `START`
/// at all (searching from `start`'s position finds nothing, because there is
/// no `start`) still surfaces as `(None, Some(_))` rather than silently
/// reading as "no markers, nothing to guard against."
///
/// The [`Pair`] says whether the range was found under the 3.x pair: the block
/// that replaces it, or is compared with it, keeps that pair, so a file is
/// never respelled except by `greengate migrate --tracked`, and an unswept
/// one does not read as drifted for its markers alone.
fn marker_range(text: &str) -> Result<Option<(Range<usize>, Pair)>, MarkerState> {
    if let Some(range) = pair_range(text, START, END)? {
        return Ok(Some((range, Pair::New)));
    }
    Ok(pair_range(text, OLD_START, OLD_END)?.map(|range| (range, Pair::Old)))
}

/// Which marker pair a block was found under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pair {
    /// greengate 4.0's.
    New,
    /// greengate 3.x's, until `migrate --tracked` respells it.
    Old,
}

/// `block` as it reads under the pair the file already uses.
fn in_pair(block: &str, pair: Pair) -> std::borrow::Cow<'_, str> {
    if pair == Pair::Old {
        block
            .replacen(START, OLD_START, 1)
            .replacen(END, OLD_END, 1)
            .into()
    } else {
        block.into()
    }
}

/// [`marker_range`] for one marker pair.
fn pair_range(
    text: &str,
    start_marker: &str,
    end_marker: &str,
) -> Result<Option<Range<usize>>, MarkerState> {
    let start = text.find(start_marker);
    let end = text.find(end_marker);

    match (start, end) {
        (None, None) => Ok(None),
        (Some(s), Some(e)) if e >= s + start_marker.len() => {
            let mut range_end = e + end_marker.len();
            if text[range_end..].starts_with('\n') {
                range_end += 1; // swallow exactly one trailing newline
            }
            Ok(Some(s..range_end))
        }
        // Exactly one present, or END appears before START.
        _ => Err(MarkerState::Malformed),
    }
}

/// What writing would produce, given what is on disk today.
///
/// - no file / empty file → the block alone.
/// - file, no markers → block appended, separated by exactly one blank line.
/// - file, markers found → everything outside the markers is byte-for-byte
///   untouched; the marked span is replaced.
/// - markers malformed (exactly one present, or out of order) → refused.
pub fn desired_file_content(
    settings: &crate::config::Settings,
    existing: &str,
) -> Result<String, MarkerState> {
    desired_with(existing, &generate_block(settings))
}

/// The same splice, for the pointer.
pub fn desired_pointer_content(existing: &str) -> Result<String, MarkerState> {
    desired_with(existing, &generate_pointer())
}

/// The splice itself, with the text to splice as a parameter — block and
/// pointer differ only in what goes between the markers, and two copies of
/// this logic would be two places for the "append vs replace" rules to
/// disagree.
fn desired_with(existing: &str, block: &str) -> Result<String, MarkerState> {
    match marker_range(existing)? {
        Some((range, pair)) => Ok(format!(
            "{}{}{}",
            &existing[..range.start],
            in_pair(block, pair),
            &existing[range.end..]
        )),
        None if existing.is_empty() => Ok(block.to_string()),
        None => {
            let sep = if existing.ends_with("\n\n") {
                ""
            } else if existing.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            };
            Ok(format!("{existing}{sep}{block}"))
        }
    }
}

pub fn write(settings: &crate::config::Settings, path: &Path) -> Result<(), String> {
    write_with(
        path,
        &generate_block_with(settings, declared_mode_beside(path), selector_beside(path)),
    )
}

/// The stack of the `test-selected` gate the manifest beside `path`
/// declares, trusted or not (the block must not differ between machines).
fn selector_beside(path: &Path) -> Option<crate::policy::Stack> {
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    crate::manifest::read_lines(root)
        .iter()
        .find_map(|l| match l {
            crate::manifest::Line::Usable(d) if d.name == crate::project_mode::SELECTOR => {
                crate::policy::Stack::of_command(&d.args)
            }
            _ => None,
        })
}

/// The mode the manifest beside `path` (the repository root holding
/// AGENTS.md) declares.
fn declared_mode_beside(path: &Path) -> Option<crate::project_mode::ProjectMode> {
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    crate::manifest::declared_mode_in(root)
}

/// Write the CLAUDE.md signpost.
pub fn write_pointer(path: &Path) -> Result<(), String> {
    write_with(path, &generate_pointer())
}

fn write_with(path: &Path, block: &str) -> Result<(), String> {
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let content = desired_with(&existing, block).map_err(|_| {
        format!(
            "{}: has an unpaired greengate marker — fix or remove it by hand, \
             then re-run `greengate agents-md`",
            path.display()
        )
    })?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckResult {
    /// No file, or a file with no markers at all — opt-in tooling, so this
    /// is not drift.
    NotPresent,
    MatchesGenerated,
    Drifted,
}

pub fn check(settings: &crate::config::Settings, path: &Path) -> Result<CheckResult, String> {
    check_with(
        path,
        &generate_block_with(settings, declared_mode_beside(path), selector_beside(path)),
    )
}

/// Is the CLAUDE.md signpost the one this binary generates?
pub fn check_pointer(path: &Path) -> Result<CheckResult, String> {
    check_with(path, &generate_pointer())
}

fn check_with(path: &Path, block: &str) -> Result<CheckResult, String> {
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    match marker_range(&existing) {
        Err(_) => Err(format!(
            "{}: has an unpaired greengate marker — fix or remove it by hand",
            path.display()
        )),
        Ok(None) => Ok(CheckResult::NotPresent),
        Ok(Some((range, pair))) => {
            if existing[range] == *in_pair(block, pair) {
                Ok(CheckResult::MatchesGenerated)
            } else {
                Ok(CheckResult::Drifted)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The block documents the CONFIGURED budgets; with no policy and no git
    /// config in these tests that means the shipped defaults.
    fn test_settings() -> crate::config::Settings {
        crate::config::Settings::default()
    }

    #[test]
    fn no_file_produces_just_the_block() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        assert_eq!(
            desired_file_content(&test_settings(), "").unwrap(),
            generate_block(&test_settings())
        );
    }

    /// Both generated files must satisfy Prettier's markdown defaults,
    /// because greengate ALSO ships `pre-commit-prettier`: when the two
    /// disagree, every JS repository is left choosing between two greengate
    /// checks, and `prettier --write` on a generated file is what
    /// `agents-md --check` then reports as drift. Encoding the three rules
    /// that bit us — blank line after an HTML comment, `_emphasis_` not
    /// `*emphasis*`, blank line before a trailing HTML comment — keeps the
    /// unit suite honest without making it shell out to node.
    #[test]
    fn the_generated_markdown_satisfies_prettier() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        for (what, text) in [
            ("block", generate_block(&test_settings())),
            ("pointer", generate_pointer()),
        ] {
            assert!(
                text.starts_with(&format!("{START}\n\n")),
                "{what}: prettier wants a blank line after the opening comment"
            );
            assert!(
                text.ends_with(&format!("\n\n{END}\n")),
                "{what}: prettier wants a blank line before the closing comment"
            );
            // A `*` OPENING emphasis is what prettier rewrites. A trailing
            // one inside a code span (`greengate.severity.*`) is untouched, so
            // the rule is "no `*` immediately followed by a letter" rather
            // than "no `*`".
            let opener = text
                .as_bytes()
                .windows(2)
                .any(|w| w[0] == b'*' && w[1].is_ascii_alphanumeric());
            assert!(
                !opener,
                "{what}: prettier rewrites *emphasis* into _emphasis_, and a \
                 formatted file then reads as drift — emit underscores"
            );
        }
    }

    /// The signpost is generated and self-checking — the whole reason it is
    /// a marked block rather than a hand-written "see AGENTS.md" line, which
    /// would be the one part of the pair able to rot in silence.
    #[test]
    fn the_pointer_is_generated_and_therefore_checkable() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let p = generate_pointer();
        assert!(p.starts_with(START) && p.ends_with(&format!("{END}\n")));
        assert!(p.contains("AGENTS.md"), "it has to name where to look");
        assert_ne!(
            p,
            generate_block(&test_settings()),
            "a signpost, not a second copy"
        );
        assert!(
            !p.contains("greengate list --json"),
            "the registry command lives in ONE place; duplicating it here is \
             the drift this design avoids"
        );
        // Round-trips through the same splice as the block: appended to a
        // repo's existing CLAUDE.md, then replaced in place next time.
        let existing = "# Notes\n\nsomething the repo wrote\n";
        let once = desired_pointer_content(existing).unwrap();
        assert!(once.starts_with(existing), "never touches what was there");
        assert!(once.ends_with(&p));
        assert_eq!(
            desired_pointer_content(&once).unwrap(),
            once,
            "re-running is a no-op, so `--check` can be trusted"
        );
    }

    #[test]
    fn no_markers_appends_with_one_blank_line() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let got = desired_file_content(&test_settings(), "# My Project\n\nSome docs.\n").unwrap();
        assert!(got.starts_with("# My Project\n\nSome docs.\n\n"));
        assert!(got.ends_with(&generate_block(&test_settings())));
    }

    #[test]
    fn no_markers_and_no_trailing_newline_still_gets_a_blank_line() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let got = desired_file_content(&test_settings(), "# My Project").unwrap();
        assert!(got.starts_with("# My Project\n\n"));
    }

    #[test]
    fn existing_markers_are_replaced_and_everything_else_survives() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let before = format!("before\n\n{START}\nstale\n{END}\n\nafter\n");
        let got = desired_file_content(&test_settings(), &before).unwrap();
        assert!(got.starts_with("before\n\n"));
        assert!(got.ends_with("\n\nafter\n"));
        assert!(got.contains(&generate_block(&test_settings())));
        assert!(!got.contains("stale"));
    }

    /// A 3.x block, under the old pair, is regenerated under that same pair:
    /// only `migrate --tracked` respells a file's markers. What surrounds it
    /// is untouched, and the result reads as current, not drifted.
    #[test]
    fn an_old_marker_block_is_regenerated_under_its_own_pair() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let before = format!("before\n\n{OLD_START}\nstale\n{OLD_END}\n\nafter\n");
        let got = desired_file_content(&test_settings(), &before).unwrap();
        let block = generate_block(&test_settings());
        assert_eq!(
            got,
            format!("before\n\n{}\nafter\n", in_pair(&block, Pair::Old))
        );
        assert!(!got.contains(START), "{got}");
        assert!(has_markers(&before) && has_markers(&got));
        assert!(!has_markers("no block here\n"));
        let dir = std::env::temp_dir().join(format!("agents-md-old-pair-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("AGENTS.md");
        std::fs::write(&file, &got).unwrap();
        assert_eq!(
            check(&test_settings(), &file).unwrap(),
            CheckResult::MatchesGenerated,
            "an unswept file is not drifted for its markers"
        );
        let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup of a scratch dir
    }

    /// One old marker alone is as unpaired as one new marker alone.
    #[test]
    fn an_unpaired_old_marker_is_refused() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        assert_eq!(
            desired_file_content(&test_settings(), &format!("{OLD_START}\nno end\n")),
            Err(MarkerState::Malformed)
        );
    }

    #[test]
    fn applying_twice_is_idempotent() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let once = desired_file_content(&test_settings(), "preamble\n").unwrap();
        let twice = desired_file_content(&test_settings(), &once).unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn an_unpaired_marker_is_refused_not_guessed_at() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        assert_eq!(
            desired_file_content(&test_settings(), &format!("{START}\nno end here\n")),
            Err(MarkerState::Malformed)
        );
        assert_eq!(
            desired_file_content(&test_settings(), &format!("no start\n{END}\n")),
            Err(MarkerState::Malformed)
        );
    }

    /// The bug the fix above was for: searching for `END` only within the
    /// text AFTER a found `START` meant an `END`-with-no-`START` file
    /// searched from a `start` that did not exist — finding nothing, and
    /// reading as "no markers at all" rather than "unpaired."
    #[test]
    fn end_appearing_before_start_is_malformed_not_reordered() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        assert_eq!(
            desired_file_content(&test_settings(), &format!("{END}\n...\n{START}\n...\n")),
            Err(MarkerState::Malformed)
        );
    }

    #[test]
    fn check_reports_not_present_for_a_missing_file() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let missing_file = std::env::temp_dir().join("greengate-agents-md-test-nonexistent-xyz");
        let _ = std::fs::remove_file(&missing_file); // best-effort: a scratch path; absent or left behind is harmless
        assert_eq!(
            check(&test_settings(), &missing_file).unwrap(),
            CheckResult::NotPresent
        );
    }

    #[test]
    fn check_reports_matches_generated_after_a_write() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let scratch_file = std::env::temp_dir().join(format!(
            "greengate-agents-md-test-{}-match",
            std::process::id()
        ));
        std::fs::write(&scratch_file, generate_block(&test_settings())).unwrap();
        assert_eq!(
            check(&test_settings(), &scratch_file).unwrap(),
            CheckResult::MatchesGenerated
        );
        let _ = std::fs::remove_file(&scratch_file); // best-effort: a scratch path; absent or left behind is harmless
    }

    #[test]
    fn check_reports_drifted_for_a_stale_block() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let scratch_file = std::env::temp_dir().join(format!(
            "greengate-agents-md-test-{}-drift",
            std::process::id()
        ));
        std::fs::write(&scratch_file, format!("{START}\nstale\n{END}\n")).unwrap();
        assert_eq!(
            check(&test_settings(), &scratch_file).unwrap(),
            CheckResult::Drifted
        );
        let _ = std::fs::remove_file(&scratch_file); // best-effort: a scratch path; absent or left behind is harmless
    }

    /// No declared mode, no paragraph: every repository without the key
    /// keeps its block byte for byte. A declared mode adds one paragraph,
    /// before the bypass rule, and changes nothing else.
    #[test]
    fn the_mode_paragraph_appears_only_for_a_declared_mode() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        use crate::project_mode::ProjectMode;
        let plain = generate_block(&test_settings());
        assert_eq!(generate_block_for(&test_settings(), None), plain);
        assert!(!plain.contains("project mode"));
        let rnd = generate_block_for(&test_settings(), Some(ProjectMode::Rnd));
        assert!(rnd.contains("project mode `rnd`"));
        assert!(rnd.contains("`greensummit/push-gate`"));
        let para = rnd.find("project mode `rnd`").unwrap();
        assert!(para < rnd.find("Never bypass").unwrap());
        assert_eq!(
            rnd.replace(mode_paragraph(Some(ProjectMode::Rnd)), ""),
            plain
        );
        // What each mode runs, said once and correctly (t17): rnd names the
        // test gates it drops, maintenance no longer claims every gate runs
        // at both commit and push.
        // Read with its line breaks folded, so a re-wrap does not fail it;
        // the gate list is the mode's own, so a new test gate must be named.
        let folded = |mode| {
            mode_paragraph(Some(mode))
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let rnd_para = folded(ProjectMode::Rnd);
        for gate in ProjectMode::Rnd.drops() {
            assert!(rnd_para.contains(gate), "rnd paragraph misses {gate}");
        }
        assert!(rnd_para
            .contains("does not run before the push unless it is declared under another name"));
        assert!(rnd_para.contains("skipped by mode rnd"));
        let maint_para = folded(ProjectMode::Maintenance);
        assert!(!maint_para.contains("every gate runs at commit and push"));
        assert!(maint_para.contains("is not repeated at push when every pushed commit"));
        assert!(maint_para.contains("it runs when any did not"));
        assert!(maint_para.contains("full suite on every pull request"));
        let maint = generate_block_for(&test_settings(), Some(ProjectMode::Maintenance));
        assert_eq!(
            maint.replace(mode_paragraph(Some(ProjectMode::Maintenance)), ""),
            plain
        );
        for line in ProjectMode::ALL.into_iter().flat_map(|m| {
            mode_paragraph(Some(m))
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        }) {
            assert!(line.chars().count() <= 80, "{line:?} is wider than 80");
        }
    }

    /// A declared selector adds one paragraph after the mode's, except in
    /// `rnd`, which drops the selector; nothing else in the block moves.
    #[test]
    fn the_selector_paragraph_appears_only_for_a_declared_selector() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        use crate::project_mode::ProjectMode;
        let settings = test_settings();
        let rust = Some(crate::policy::Stack::Rust);
        let para = selector_paragraph(None, rust);
        assert!(para.contains("test-selection.md"));
        assert_eq!(
            generate_block_with(&settings, None, None),
            generate_block(&settings)
        );
        assert_eq!(
            generate_block_with(&settings, None, rust).replace(para, ""),
            generate_block(&settings)
        );
        let maint = generate_block_with(&settings, Some(ProjectMode::Maintenance), rust);
        assert!(maint.find("project mode `maintenance`").unwrap() < maint.find(para).unwrap());
        assert!(!generate_block_with(&settings, Some(ProjectMode::Rnd), rust).contains(para));
        for line in para.lines() {
            assert!(line.chars().count() <= 80, "{line:?} is wider than 80");
        }
    }

    /// `check` reads the mode from the manifest beside AGENTS.md, so a
    /// repository that declares `rnd` is in step only with the paragraph.
    #[test]
    fn check_reads_the_mode_beside_the_file() {
        let _cwd = crate::lock_cwd(); // spawns git in the process cwd
        let dir = std::env::temp_dir().join(format!("gg-agents-mode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); // best-effort: a stale scratch dir
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("greengate.conf"), "set mode rnd\n").unwrap();
        let path = dir.join("AGENTS.md");
        std::fs::write(&path, generate_block(&test_settings())).unwrap();
        assert_eq!(
            check(&test_settings(), &path).unwrap(),
            CheckResult::Drifted
        );
        write(&test_settings(), &path).unwrap();
        assert_eq!(
            check(&test_settings(), &path).unwrap(),
            CheckResult::MatchesGenerated
        );
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("project mode `rnd`"));
        let _ = std::fs::remove_dir_all(&dir); // best-effort cleanup of the scratch dir
    }
}
