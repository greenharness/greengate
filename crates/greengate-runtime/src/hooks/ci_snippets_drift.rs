//! pre-commit-ci-snippets — a marked block of a CI workflow is behind the
//! binary.
//!
//! A repository that copies greengate's marked CI snippets into its own
//! workflows (see [`crate::ci_snippets`]) learns here, at commit time, that a
//! copy differs from what the installed greengate embeds. The check is
//! declared `warn`, never blocking by default: two machines on two greengate
//! versions would otherwise block each other. A drifted copy it does not
//! rewrite is reported as `Failed`, so a repository that raises the severity
//! with a `severity` line blocks on it; at `warn` the runner downgrades it.
//!
//! With `greengate.fix true` it rewrites, re-stages and reports `Fixed`, as
//! `pre-commit-agents-md` does — except for a file that is untracked or has
//! unstaged changes, which it warns about and leaves alone, so that `git add`
//! stages nothing else of the user's. A file left alone is still drifted, so
//! it reports `Failed` too.
//!
//! ## Cost
//!
//! Reading the workflow files. The marker test comes first and spawns no git:
//! a repository whose workflows carry no marker adds nothing to the commit.

use std::path::{Path, PathBuf};

use crate::check::Outcome;
use crate::ci_snippets::{self, Found};
use crate::git;
use crate::hooks::common::{fail, fixing_enabled, hl, ok, repo_root, restage, warn, Restaged};

pub fn run(settings: &crate::config::Settings) -> Outcome {
    let root = PathBuf::from(repo_root());
    run_in(settings, &root)
}

/// A file with at least one differing block.
struct Drifted {
    relative: String,
    path: PathBuf,
    blocks: Vec<Found>,
    rewritten: String,
}

pub fn run_in(settings: &crate::config::Settings, root: &Path) -> Outcome {
    let files = match ci_snippets::workflows(root) {
        Ok(files) => files,
        Err(why) => {
            warn(&format!("CI snippets not compared: {why}"));
            return Outcome::Warned;
        }
    };
    let mut drifted: Vec<Drifted> = Vec::new();
    let mut compared = false;
    let mut unpaired = false;
    for file in &files {
        let Some(text) = &file.text else { continue };
        if !ci_snippets::has_marker(text) {
            continue;
        }
        compared = true;
        match ci_snippets::inspect(text, file.forge_dir) {
            // A hand-edit gone wrong; say so once and let the commit through.
            Err(marker_error) => {
                unpaired = true;
                warn(&format!(
                    "{}:{}: unpaired marker {}: add the matching marker or remove this line",
                    file.relative, marker_error.line, marker_error.name
                ));
            }
            Ok(inspection) => {
                let blocks: Vec<Found> = inspection
                    .found
                    .into_iter()
                    .filter(|f| f.status.is_differs())
                    .collect();
                if !blocks.is_empty() {
                    drifted.push(Drifted {
                        relative: file.relative.clone(),
                        path: file.path.clone(),
                        blocks,
                        rewritten: inspection.rewritten,
                    });
                }
            }
        }
    }
    if !compared {
        return Outcome::Passed;
    }
    if drifted.is_empty() {
        if unpaired {
            return Outcome::Warned;
        }
        ok(
            settings,
            &format!(
                "CI snippets match {} {}",
                crate::names::BIN,
                env!("CARGO_PKG_VERSION")
            ),
        );
        return Outcome::Passed;
    }
    if !fixing_enabled(settings) {
        for file in &drifted {
            for block in &file.blocks {
                warn(&format!(
                    "{}:{}: {} differs from {} {}: set {} or run {}",
                    file.relative,
                    block.line,
                    block.name,
                    crate::names::BIN,
                    env!("CARGO_PKG_VERSION"),
                    hl("greengate.fix true"),
                    hl(concat!(crate::bin!(), " ci-snippets"))
                ));
            }
        }
        return Outcome::Failed;
    }
    let mut written: Vec<String> = Vec::new();
    let mut left_alone = false;
    for file in &drifted {
        // Untracked, or with unstaged changes: `git add` would stage the whole
        // file, the user's own lines with the rewrite.
        let tracked =
            git::succeeds_in(root, &["ls-files", "--error-unmatch", "--", &file.relative]);
        if !tracked || !git::succeeds_in(root, &["diff", "--quiet", "--", &file.relative]) {
            left_alone = true;
            let (why, next) = if tracked {
                ("has unstaged changes", "stage or stash them")
            } else {
                ("is not tracked by git", "add it")
            };
            warn(&format!(
                "{} differs from {} {} but {why}, so it is left alone: \
                 {next}, then run {}",
                file.relative,
                crate::names::BIN,
                env!("CARGO_PKG_VERSION"),
                hl(concat!(crate::bin!(), " ci-snippets"))
            ));
            continue;
        }
        if let Err(why) = ci_snippets::write_atomically(&file.path, &file.rewritten) {
            fail(&format!("{} could not be rewritten: {why}", file.relative));
            return Outcome::Failed;
        }
        written.push(file.relative.clone());
    }
    // A copy left alone is still drifted.
    if written.is_empty() {
        return Outcome::Failed;
    }
    match restage(&written) {
        Restaged::Staged | Restaged::Nothing => {
            ok(
                settings,
                &format!(
                    "{} rewritten for {} {} and re-staged",
                    written.join(", "),
                    crate::names::BIN,
                    env!("CARGO_PKG_VERSION")
                ),
            );
            if left_alone {
                Outcome::Failed
            } else {
                Outcome::Fixed
            }
        }
        Restaged::Failed(stuck) => {
            fail(&format!(
                "{} rewritten but {} failed — the index still holds the stale block: {}",
                written.join(", "),
                hl("git add"),
                stuck.join(", ")
            ));
            Outcome::Failed
        }
    }
}
