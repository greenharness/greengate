//! pre-commit-tree-parity — a CI step skipped on `tree-<name>` must run exactly
//! that gate's command (ADR-0024, `ci.skip-needs-the-same-command`).
//!
//! An attestation names a gate, and a gate is worth only the command behind
//! it. If a workflow's gated `run:` drifts from the `tree` line in
//! `amont.conf`, CI keeps skipping a step whose command nobody proved. This
//! check compares the two on every commit that touches either, and CI runs it
//! too (`amont tree-parity`, never skipped), so a `--no-verify` drift still
//! fails.
//!
//! amont has no dependencies, so this is not a YAML parser. It reads the one
//! shape workflow files take — `jobs:` → a job → `steps:` → `- ` items — line
//! by line, and **fails closed**: anything it cannot read with certainty on a
//! gated step is a problem, never a guess. That covers:
//!
//! - a block scalar;
//! - an anchor or alias;
//! - a quoted form with escapes;
//! - `${{ }}` interpolation;
//! - a step-level `env:` or `shell:`, or a `working-directory:` the gate does
//!   not declare as `cwd=`;
//! - any `env:` or `defaults:` a gated step would inherit from its job or its
//!   workflow — with one exception: an inherited `defaults: run: shell: bash`
//!   is accepted when the gated command has no pipe, list, redirection or
//!   substitution, because bash's `-e` and `pipefail` cannot change the verdict
//!   of a simple command (a decision of the person, 2026-09-30: the fleet sets
//!   it workflow-wide on purpose).
//!
//! A gate that needs one of these does not attest.

use std::path::Path;

use crate::check::Outcome;
use crate::hooks::common::{fail, hl, ok, repo_root, warn};
use crate::manifest::{normalize_command, tree_gates, TreeGate};

/// Where workflows live, per forge.
pub const WORKFLOW_DIRS: &[&str] = &[".github/workflows", ".forgejo/workflows"];

/// One thing wrong, where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub line: usize,
    pub what: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line == 0 {
            write!(f, "{}: {}", self.file, self.what)
        } else {
            write!(f, "{}:{}: {}", self.file, self.line, self.what)
        }
    }
}

/// A step, as far as parity needs to see one.
#[derive(Debug, Default)]
struct Step {
    line: usize,
    /// `(key, raw value after the colon, line)` for keys at the step's own
    /// indentation — never nested ones.
    keys: Vec<(String, String, usize)>,
    /// Every line of the step, for finding `tree-` references wherever the
    /// `if:` puts them (a block scalar included).
    text: String,
}

/// What a job or a workflow hands down to its steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Inherited {
    /// `defaults:` holding exactly `run:` → `shell: bash`.
    ShellBash,
    /// Any `env:`, or any other `defaults:`, by its key.
    Other(InheritKey),
}

/// The key a job or a workflow hands down through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InheritKey {
    Env,
    Defaults,
}

impl InheritKey {
    fn as_str(self) -> &'static str {
        match self {
            InheritKey::Env => "env",
            InheritKey::Defaults => "defaults",
        }
    }
}

#[derive(Debug, Default)]
struct Job {
    /// `env:` or `defaults:` at the job's own level, with their lines.
    inherits: Vec<(usize, Inherited)>,
    steps: Vec<Step>,
}

#[derive(Debug, Default)]
struct Workflow {
    /// `env:` or `defaults:` at the top level.
    inherits: Vec<(usize, Inherited)>,
    jobs: Vec<Job>,
    /// `tree-` references on lines that belong to no step.
    stray: Vec<usize>,
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `key: value` → `(key, value)`; `None` when the line is not a mapping key.
fn key_of(s: &str) -> Option<(&str, &str)> {
    let (k, v) = s.split_once(':')?;
    let ok = !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (ok && (v.is_empty() || v.starts_with(' '))).then(|| (k, v.trim()))
}

fn mentions_tree(line: &str) -> bool {
    line.contains("'tree-") || line.contains("\"tree-")
}

/// What the `env:`/`defaults:` key on line `idx` (0-based) hands down.
/// `defaults:` whose body is exactly `run:` → `shell: bash` is the one shape
/// that may be accepted; everything else is `Other`.
fn classify(lines: &[&str], idx: usize) -> Inherited {
    let key_line = lines[idx];
    if key_of(key_line.trim()).map(|(k, _)| k) != Some("defaults") {
        return Inherited::Other(InheritKey::Env);
    }
    let level = indent_of(key_line);
    let body: Vec<&str> = lines[idx + 1..]
        .iter()
        .map(|l| (indent_of(l), l.trim()))
        .filter(|(_, t)| !t.is_empty() && !t.starts_with('#'))
        .take_while(|(ind, _)| *ind > level)
        .map(|(_, t)| t)
        .collect();
    let bash = ["shell: bash", "shell: 'bash'", "shell: \"bash\""];
    match body.as_slice() {
        ["run:", shell] if bash.contains(shell) => Inherited::ShellBash,
        _ => Inherited::Other(InheritKey::Defaults),
    }
}

/// Whether bash's `-e`/`pipefail` could change this command's verdict: a
/// pipe, a list, a redirection, a substitution or a subshell.
fn is_simple(command: &str) -> bool {
    !command.contains(['|', ';', '&', '>', '<', '`', '(', ')']) && !command.contains("$(")
}

fn read_workflow(text: &str) -> Workflow {
    let all: Vec<&str> = text.lines().collect();
    let mut wf = Workflow::default();
    let mut in_jobs = false;
    let mut job_indent: Option<usize> = None;
    let mut job_key_indent: Option<usize> = None;
    let mut steps_indent: Option<usize> = None;
    let mut dash_indent: Option<usize> = None;
    for (i, raw) in text.lines().enumerate() {
        let lineno = i + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let ind = indent_of(raw);
        if ind == 0 {
            in_jobs = false;
            job_indent = None;
            job_key_indent = None;
            steps_indent = None;
            dash_indent = None;
            if let Some((k, _)) = key_of(trimmed) {
                if k == "jobs" {
                    in_jobs = true;
                } else if k == "env" || k == "defaults" {
                    wf.inherits.push((lineno, classify(&all, i)));
                }
            }
            if mentions_tree(raw) {
                wf.stray.push(lineno);
            }
            continue;
        }
        if !in_jobs {
            if mentions_tree(raw) {
                wf.stray.push(lineno);
            }
            continue;
        }
        let ji = *job_indent.get_or_insert(ind);
        if ind <= ji {
            // A new job header (or something at the jobs level).
            job_key_indent = None;
            steps_indent = None;
            dash_indent = None;
            wf.jobs.push(Job::default());
            if mentions_tree(raw) {
                wf.stray.push(lineno);
            }
            continue;
        }
        let Some(job) = wf.jobs.last_mut() else {
            if mentions_tree(raw) {
                wf.stray.push(lineno);
            }
            continue;
        };
        let jki = *job_key_indent.get_or_insert(ind);
        if ind <= jki {
            // A job-level key ends any steps list.
            steps_indent = None;
            dash_indent = None;
            if let Some((k, _)) = key_of(trimmed) {
                if k == "steps" {
                    steps_indent = Some(ind);
                } else if k == "env" || k == "defaults" {
                    job.inherits.push((lineno, classify(&all, i)));
                }
            }
            if mentions_tree(raw) {
                wf.stray.push(lineno);
            }
            continue;
        }
        if steps_indent.is_none() {
            if mentions_tree(raw) {
                wf.stray.push(lineno);
            }
            continue;
        }
        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or((trimmed == "-").then_some(""))
        {
            let di = *dash_indent.get_or_insert(ind);
            if ind == di {
                let mut step = Step {
                    line: lineno,
                    ..Step::default()
                };
                step.text.push_str(raw);
                step.text.push('\n');
                if let Some((k, v)) = key_of(item) {
                    step.keys.push((k.to_string(), v.to_string(), lineno));
                }
                job.steps.push(step);
                continue;
            }
        }
        let Some(step) = job.steps.last_mut() else {
            if mentions_tree(raw) {
                wf.stray.push(lineno);
            }
            continue;
        };
        step.text.push_str(raw);
        step.text.push('\n');
        // A key at the step's own indentation (dash + 2).
        if Some(ind) == dash_indent.map(|d| d + 2) {
            if let Some((k, v)) = key_of(trimmed) {
                step.keys.push((k.to_string(), v.to_string(), lineno));
            }
        }
    }
    wf
}

/// The `tree-<name>` tokens a step's text references.
fn referenced(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for quote in ['\'', '"'] {
        let needle = format!("{quote}tree-");
        let mut rest = text;
        while let Some(i) = rest.find(&needle) {
            let after = &rest[i + needle.len()..];
            let end = after.find(quote).unwrap_or(after.len());
            let name = &after[..end];
            if !name.is_empty() && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
            rest = &after[end..];
        }
    }
    out
}

/// A single-line scalar's value, or why it cannot be read with certainty.
fn scalar(raw: &str) -> Result<String, &'static str> {
    let v = raw.trim();
    if v.is_empty() || v.starts_with('|') || v.starts_with('>') {
        return Err("a block scalar — write the command on one line");
    }
    if v.starts_with('&') || v.starts_with('*') {
        return Err("an anchor or alias");
    }
    let value = if let Some(inner) = v.strip_prefix('"') {
        let Some(inner) = inner.strip_suffix('"') else {
            return Err("an unterminated quoted scalar");
        };
        if inner.contains(['\\', '"']) {
            return Err("a quoted scalar with escapes");
        }
        inner.to_string()
    } else if let Some(inner) = v.strip_prefix('\'') {
        let Some(inner) = inner.strip_suffix('\'') else {
            return Err("an unterminated quoted scalar");
        };
        if inner.contains('\'') {
            return Err("a quoted scalar with escapes");
        }
        inner.to_string()
    } else {
        if v.contains(" #") || v.contains(": ") || v.starts_with(['{', '[', '!', '%', '@', '`']) {
            return Err("a plain scalar YAML may read differently — quote it");
        }
        v.to_string()
    };
    if value.contains("${{") {
        return Err("`${{ }}` interpolation");
    }
    Ok(value)
}

/// Every problem in `workflows` (path, text) against `gates`.
pub fn check_texts(
    manifest: &str,
    gates: &[TreeGate],
    workflows: &[(String, String)],
) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for (file, text) in workflows {
        let wf = read_workflow(text);
        for line in &wf.stray {
            problems.push(Problem {
                file: file.clone(),
                line: *line,
                what: "a tree gate referenced outside a step — only a step may be skipped on one"
                    .into(),
            });
        }
        for job in &wf.jobs {
            for step in &job.steps {
                let names = referenced(&step.text);
                if names.is_empty() {
                    continue;
                }
                let at = |what: String| Problem {
                    file: file.clone(),
                    line: step.line,
                    what,
                };
                if names.len() > 1 {
                    problems.push(at(format!(
                        "one step is gated on several tree gates ({}) — a gate proves one command",
                        names.join(", ")
                    )));
                    continue;
                }
                let name = &names[0];
                let Some(gate) = gates.iter().find(|g| &g.name == name) else {
                    problems.push(at(format!("`tree-{name}` is not declared in {manifest}")));
                    continue;
                };
                seen.push(&gate.name);
                let inherited: Vec<(usize, Inherited)> =
                    wf.inherits.iter().chain(&job.inherits).copied().collect();
                if let Some((l, _)) = inherited
                    .iter()
                    .find(|(_, k)| matches!(k, Inherited::Other(_)))
                {
                    problems.push(Problem {
                        file: file.clone(),
                        line: *l,
                        what: format!(
                            "`tree-{name}` is skipped in a job that inherits `env:` or \
                             `defaults:` — they change what `run:` does; move them onto \
                             the steps that need them"
                        ),
                    });
                    continue;
                }
                if let Some((l, _)) = inherited.first() {
                    if !is_simple(&gate.normalized()) {
                        problems.push(Problem {
                            file: file.clone(),
                            line: *l,
                            what: format!(
                                "`tree-{name}` inherits `shell: bash`, which is accepted only \
                                 for a simple command — this one has a pipe, list, \
                                 redirection or substitution"
                            ),
                        });
                        continue;
                    }
                }
                let mut run = None;
                let mut bad = None;
                for (k, v, l) in &step.keys {
                    match k.as_str() {
                        "run" => run = Some((v, *l)),
                        "env" | "shell" => {
                            bad = Some(format!("a step-level `{k}:` changes what `run:` does"))
                        }
                        "working-directory" => match (scalar(v), &gate.cwd) {
                            (Ok(dir), Some(cwd))
                                if dir.trim_end_matches('/').trim_start_matches("./")
                                    == cwd.as_str() => {}
                            _ => {
                                bad = Some(
                                    "`working-directory:` differs from the gate's `cwd=`".into(),
                                )
                            }
                        },
                        _ => {}
                    }
                }
                if bad.is_none() && gate.cwd.is_some() {
                    let has_wd = step.keys.iter().any(|(k, _, _)| k == "working-directory");
                    if !has_wd {
                        bad = Some(format!(
                            "the gate runs in `{}` (cwd=) but the step has no \
                             `working-directory:`",
                            gate.cwd.as_deref().unwrap_or("")
                        ));
                    }
                }
                if let Some(why) = bad {
                    problems.push(at(format!("`tree-{name}`: {why}")));
                    continue;
                }
                let Some((raw, line)) = run else {
                    problems.push(at(format!("`tree-{name}` gates a step with no `run:`")));
                    continue;
                };
                match scalar(raw) {
                    Err(why) => problems.push(Problem {
                        file: file.clone(),
                        line,
                        what: format!("`tree-{name}`: `run:` is {why}"),
                    }),
                    Ok(value) => {
                        let got = normalize_command(&value);
                        let want = gate.normalized();
                        if got != want {
                            problems.push(Problem {
                                file: file.clone(),
                                line,
                                what: format!(
                                    "`tree-{name}` runs `{got}` here but `{want}` in {manifest}:{}",
                                    gate.lineno
                                ),
                            });
                        }
                    }
                }
            }
        }
    }
    for gate in gates {
        if !seen.contains(&gate.name.as_str()) {
            problems.push(Problem {
                file: manifest.into(),
                line: gate.lineno,
                what: format!(
                    "`tree-{}` is declared but no workflow step is skipped on it",
                    gate.name
                ),
            });
        }
    }
    problems
}

/// The built-in test gates a CI step may be skipped on (#288).
pub const BUILTIN_TEST_GATES: &[&str] = &[
    "pre-push-cargo-test",
    "pre-push-go-test",
    "pre-push-pytest",
    "pre-push-run-tests-js",
];

/// Flags that change what a run prints, never its verdict.
const NOISE: &[&str] = &["-q", "--quiet", "-v", "--verbose"];

/// Whether `command` runs what the built-in `gate` runs locally, under the
/// stated equivalences (#288, the t03 survey):
///
/// - `pre-push-cargo-test`: `cargo test`, with `--workspace` and
///   `--all-features` optional (the local gate passes both; a single-package
///   repository is the same suite without them).
/// - `pre-push-go-test`: `go test ./...`.
/// - `pre-push-pytest`: `pytest`, bare, as `python -m pytest`, or under
///   `uv run` with `--no-sync` or `--frozen`.
/// - `pre-push-run-tests-js`: one of the scripts the local gate runs
///   (`typecheck`, `test:unit`, `test`), through npm, pnpm or yarn.
///
/// `-q`/`-v` are ignored everywhere. Anything else differs: a coverage
/// floor, `-race`, `--locked`, a package subset, a `make` target, a pipe.
fn builtin_matches(gate: &str, command: &str) -> bool {
    if !is_simple(command) {
        return false;
    }
    let tokens = verdict_tokens(command);
    match gate {
        "pre-push-cargo-test" => {
            tokens.starts_with(&["cargo", "test"])
                && tokens[2..]
                    .iter()
                    .all(|t| matches!(*t, "--workspace" | "--all-features"))
        }
        "pre-push-go-test" => tokens == ["go", "test", "./..."],
        "pre-push-pytest" => {
            let rest: Vec<&str> = match tokens.as_slice() {
                ["uv", "run", rest @ ..] => rest
                    .iter()
                    .copied()
                    .filter(|t| !matches!(*t, "--no-sync" | "--frozen"))
                    .collect(),
                ["python" | "python3", "-m", rest @ ..] => rest.to_vec(),
                other => other.to_vec(),
            };
            rest == ["pytest"]
        }
        "pre-push-run-tests-js" => js_script(&tokens).is_some(),
        _ => false,
    }
}

/// A command's words, without the [`NOISE`] that never changes a verdict.
fn verdict_tokens(command: &str) -> Vec<&str> {
    command
        .split_whitespace()
        .filter(|t| !NOISE.contains(t))
        .collect()
}

/// The npm push-gate script (`typecheck`, `test:unit`, `test`) a command
/// runs through npm, pnpm or yarn, if it runs one.
fn js_script<'a>(tokens: &[&'a str]) -> Option<&'a str> {
    let script = match tokens {
        ["npm" | "pnpm" | "yarn", "test"] => "test",
        ["npm" | "pnpm", "run", s] => s,
        ["pnpm" | "yarn", s] => s,
        _ => return None,
    };
    crate::manifest::NPM_GATE_SCRIPTS
        .contains(&script)
        .then_some(script)
}

/// Whether a shell would pass `command`'s words as written: no quoting,
/// escape, expansion, glob, brace or comment, which a declaration (run
/// without a shell) would pass on literally instead. A deny-list: any other
/// character is compared as written. The built-in comparison does not ask
/// this: it matches the step against a fixed vocabulary, not a declared
/// argv.
fn is_literal(command: &str) -> bool {
    !command.contains(['\'', '"', '\\', '$', '*', '?', '[', '~', '{', '}', '#'])
}

/// The `pre-commit` declaration a skipped built-in `gate` defers to, as
/// `pair_verdict` finds it, read from the manifest text alone: the first
/// runnable line named after the gate (after the step's script, for the npm
/// gate) whose declared severity blocks. Config overrides and skips are not
/// read: `amont run --stamp pre-commit-<name>` stamps through a skip, and
/// that stamp still earns the signature.
fn deferred_to<'a>(
    gate: &str,
    step_tokens: &[&str],
    declared: &'a [crate::manifest::External],
) -> Option<&'a crate::manifest::External> {
    let name = if gate == "pre-push-run-tests-js" {
        js_script(step_tokens)?
    } else {
        crate::short_name(gate)
    };
    declared.iter().find(|e| {
        e.stage == crate::check::Stage::PreCommit
            && e.short_name == name
            && matches!(
                e.kind,
                crate::manifest::Kind::Runnable {
                    severity: crate::check::Severity::Block,
                    ..
                }
            )
    })
}

/// Why a step skipped on `gate` runs another command than the declaration
/// the gate defers to (f55), or `None` when they are the same, token for
/// token, noise aside. A piped step and a `files` declaration always differ.
fn declaration_drift(
    gate: &str,
    manifest: &str,
    declared: &[crate::manifest::External],
    step: &str,
) -> Option<String> {
    let step_tokens = verdict_tokens(step);
    let decl = deferred_to(gate, &step_tokens, declared)?;
    let crate::manifest::Kind::Runnable {
        program,
        args,
        files,
        ..
    } = &decl.kind
    else {
        return None;
    };
    let command = std::iter::once(program.as_str())
        .chain(args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    let same_words = !files && verdict_tokens(&command) == step_tokens;
    let at = decl
        .lineno
        .map_or_else(|| manifest.to_string(), |l| format!("{manifest}:{l}"));
    if same_words && is_simple(step) {
        if is_literal(step) {
            return None;
        }
        // The same text, but a shell rewrites the step's words.
        return Some(format!(
            "`{gate}` defers to `pre-commit {}` ({at}), which runs `{command}` as \
             written, but this step's shell rewrites the same words (quoting, `$`, \
             globs, braces or `#`); write them without shell syntax",
            decl.short_name
        ));
    }
    let plus = if *files {
        " (plus the changed files)"
    } else {
        ""
    };
    Some(format!(
        "`{gate}` defers to `pre-commit {}` ({at}), which runs `{command}`{plus}, \
         but this step runs `{step}`; make the two commands the same",
        decl.short_name
    ))
}

/// The built-in test gate a step is skipped on (`!contains(…, '<gate>')`),
/// if any. A step that runs only WHEN attested (`contains(…)` without `!`)
/// reports the skip and is not one.
fn skipped_builtin(text: &str) -> Option<&'static str> {
    if !text.contains("!contains(") {
        return None;
    }
    BUILTIN_TEST_GATES
        .iter()
        .copied()
        .find(|g| text.contains(&format!("'{g}'")) || text.contains(&format!("\"{g}\"")))
}

/// Every CI step skipped on a built-in test gate whose command is not that
/// gate's (#288), or not the command of the `pre-commit` declaration in
/// `declared` (read from `manifest`) whose stamps the gate defers to (f55):
/// either one earns the signature that skips the step. Reported at warn
/// severity: about 25 repositories differ today, and a blocking check would
/// stop their commits on upgrade. The same fail-closed reading as the tree
/// gates: what cannot be read with certainty differs.
pub fn builtin_drift_texts(
    manifest: &str,
    declared: &[crate::manifest::External],
    workflows: &[(String, String)],
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (file, text) in workflows {
        let wf = read_workflow(text);
        for job in &wf.jobs {
            for step in &job.steps {
                let Some(gate) = skipped_builtin(&step.text) else {
                    continue;
                };
                let at = |line: usize, what: String| Problem {
                    file: file.clone(),
                    line,
                    what: format!(
                        "`{gate}` {what} — CI skips this step on a signature of a \
                         different command"
                    ),
                };
                let inherited: Vec<(usize, Inherited)> =
                    wf.inherits.iter().chain(&job.inherits).copied().collect();
                if let Some((l, key)) = inherited.iter().find_map(|(l, k)| match k {
                    Inherited::Other(key) => Some((l, key.as_str())),
                    Inherited::ShellBash => None,
                }) {
                    // Who skips is the step's own `if:`, not greengate; what
                    // it inherits, and from where, is the line to fix (f140).
                    let if_line = step
                        .keys
                        .iter()
                        .find(|(k, _, _)| k == "if")
                        .map_or(step.line, |(_, _, l)| *l);
                    problems.push(at(
                        if_line,
                        format!(
                            "is skipped by this step's `if:`, but the step inherits \
                             `{key}:` from line {l} (move it onto the other steps \
                             that need it, or drop the `if:`)"
                        ),
                    ));
                    continue;
                }
                let mut run = None;
                let mut bad = None;
                for (k, v, l) in &step.keys {
                    match k.as_str() {
                        "run" => run = Some((v, *l)),
                        "env" | "shell" | "working-directory" => {
                            bad = Some((*l, format!("gates a step with its own `{k}:`")))
                        }
                        _ => {}
                    }
                }
                if let Some((l, why)) = bad {
                    problems.push(at(l, why));
                    continue;
                }
                let Some((raw, line)) = run else {
                    problems.push(at(step.line, "gates a step with no `run:`".into()));
                    continue;
                };
                match scalar(raw) {
                    Err(why) => problems.push(at(line, format!("gates a `run:` that is {why}"))),
                    Ok(value) => {
                        let got = normalize_command(&value);
                        if !builtin_matches(gate, &got) {
                            problems.push(at(line, format!("gates `{got}`")));
                        }
                        if let Some(what) = declaration_drift(gate, manifest, declared, &value) {
                            problems.push(Problem {
                                file: file.clone(),
                                line,
                                what,
                            });
                        }
                    }
                }
            }
        }
    }
    problems
}

/// [`builtin_drift_texts`] over `root`'s manifest and workflows. No
/// manifest, no declaration to compare with. `parse_of` leaks its `Scope`s
/// once per call: call this once per process, never in a loop over
/// repositories.
pub fn builtin_drift(root: &Path) -> Vec<Problem> {
    let manifest = crate::manifest::manifest_name(root);
    let declared = std::fs::read_to_string(root.join(manifest))
        .map(|t| crate::manifest::parse_of(&t, manifest))
        .unwrap_or_default();
    builtin_drift_texts(manifest, &declared, &read_workflows(root))
}

/// Every workflow file under `root`, as (relative path, text), sorted.
fn read_workflows(root: &Path) -> Vec<(String, String)> {
    let mut workflows = Vec::new();
    for dir in WORKFLOW_DIRS {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
            continue;
        };
        let mut paths: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("yml" | "yaml")))
            .collect();
        paths.sort();
        for p in paths {
            if let Ok(text) = std::fs::read_to_string(&p) {
                let rel = p.strip_prefix(root).unwrap_or(&p).display().to_string();
                workflows.push((rel, text));
            }
        }
    }
    workflows
}

/// Read `root`'s manifest and workflows, and compare them.
pub fn check_repo(root: &Path) -> Vec<Problem> {
    let Ok(manifest) = std::fs::read_to_string(root.join(crate::manifest::manifest_name(root)))
    else {
        return Vec::new();
    };
    let gates = tree_gates(&manifest);
    if gates.is_empty() {
        return Vec::new();
    }
    check_texts(
        crate::manifest::manifest_name(root),
        &gates,
        &read_workflows(root),
    )
}

/// The pre-commit check. A built-in test gate's drift warns (#288); a tree
/// gate's blocks. `Inert` when there is neither a tree gate nor a step
/// skipped on a built-in one.
pub fn run(settings: &crate::config::Settings) -> Outcome {
    let root = repo_root();
    let root = Path::new(&root);
    let drift = builtin_drift(root);
    for p in &drift {
        warn(&crate::ui::sanitize(&p.to_string()));
    }
    let declares = std::fs::read_to_string(root.join(crate::manifest::manifest_name(root)))
        .map(|t| !tree_gates(&t).is_empty())
        .unwrap_or(false);
    let problems = if declares {
        check_repo(root)
    } else {
        Vec::new()
    };
    if problems.is_empty() {
        return match (declares, drift.is_empty()) {
            (_, false) => Outcome::Warned,
            (true, true) => {
                ok(settings, "tree gates match their CI steps");
                Outcome::Passed
            }
            (false, true) => Outcome::Inert,
        };
    }
    for p in &problems {
        eprintln!("  {}", crate::ui::sanitize(&p.to_string()));
    }
    fail(&format!(
        "{} tree-gate parity problem(s) — fix the workflow or the {} line; run {} to re-check",
        problems.len(),
        crate::manifest::manifest_name(root),
        hl(concat!(crate::bin!(), " tree-parity"))
    ));
    Outcome::Failed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drift(step_run: &str) -> Vec<Problem> {
        drift_with("", "pre-push-cargo-test", step_run)
    }

    /// [`builtin_drift_texts`] for one step skipped on `gate`, beside the
    /// manifest `manifest`.
    fn drift_with(manifest: &str, gate: &str, step_run: &str) -> Vec<Problem> {
        let text = format!(
            "name: ci\non:\n  push:\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - id: attest\n        uses: greenharness/greensummit@v2\n      - if: ${{{{ !contains(fromJSON(steps.attest.outputs.gates || '[]'), '{gate}') }}}}\n        {step_run}\n"
        );
        builtin_drift_texts(
            "greengate.conf",
            &crate::manifest::parse_of(manifest, "greengate.conf"),
            &[(".github/workflows/ci.yaml".into(), text)],
        )
    }

    const T27: &str = "pre-commit  cargo-test  *.rs  block  cargo test --workspace --locked\n";

    /// f55, greenbelay t27: the step matches the built-in gate, but the
    /// declaration whose stamps the gate defers to runs another command.
    #[test]
    fn a_skipped_step_is_compared_with_the_declaration_the_gate_defers_to() {
        let p = drift_with(
            T27,
            "pre-push-cargo-test",
            "run: cargo test --workspace --all-features",
        );
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].line, 11, "{p:?}");
        assert_eq!(
            p[0].what,
            "`pre-push-cargo-test` defers to `pre-commit cargo-test` (greengate.conf:1), \
             which runs `cargo test --workspace --locked`, but this step runs \
             `cargo test --workspace --all-features`; make the two commands the same"
        );
    }

    #[test]
    fn the_declaration_comparison_cases() {
        // Matches both: silent.
        let both = "pre-commit  cargo-test  *.rs  block  cargo test --workspace\n";
        assert_eq!(
            drift_with(both, "pre-push-cargo-test", "run: cargo test --workspace"),
            vec![]
        );
        // Noise on one side only: silent.
        assert_eq!(
            drift_with(
                both,
                "pre-push-cargo-test",
                "run: cargo test -q --workspace"
            ),
            vec![]
        );
        // Matches the declaration only: the built-in warning alone.
        let p = drift_with(
            T27,
            "pre-push-cargo-test",
            "run: cargo test --workspace --locked",
        );
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].what.contains("CI skips this step"), "{p:?}");
        // Matches neither: both, the built-in one first, at the same line.
        let p = drift_with(T27, "pre-push-cargo-test", "run: make test");
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(p[0].what.contains("CI skips this step"), "{p:?}");
        assert!(
            p[1].what.contains("defers to `pre-commit cargo-test`"),
            "{p:?}"
        );
        assert_eq!(p[0].line, p[1].line);
        // No declaration, or a warn one: unchanged.
        let warn = "pre-commit  cargo-test  *.rs  warn  cargo test --workspace --locked\n";
        for manifest in [
            "",
            warn,
            "pre-push  cargo-test  *.rs  block  cargo test --locked\n",
        ] {
            assert_eq!(
                drift_with(
                    manifest,
                    "pre-push-cargo-test",
                    "run: cargo test --workspace"
                ),
                vec![],
                "{manifest:?}"
            );
        }
        // A same-named line after a warn one is refused as declared twice,
        // so it earns no stamp and is not compared.
        assert_eq!(
            drift_with(
                &format!("{warn}pre-commit  cargo-test  *.rs  block  cargo test --all-features\n"),
                "pre-push-cargo-test",
                "run: cargo test --workspace",
            ),
            vec![]
        );
        // A quoted step equal in text differs: its shell strips the quotes,
        // the declaration passes them as written.
        let quoted = "pre-commit  cargo-test  *.rs  block  cargo test 'smoke'\n";
        let p = drift_with(quoted, "pre-push-cargo-test", "run: cargo test 'smoke'");
        assert!(
            p.iter()
                .any(|p| p.what.contains("this step's shell rewrites the same words")),
            "{p:?}"
        );
        for shell in ["cargo test {a,b}", "cargo test #x", "cargo test $T"] {
            let decl = format!("pre-commit  cargo-test  *.rs  block  {shell}\n");
            // Quoted in YAML: a plain scalar with `#` or `{` is refused before.
            let p = drift_with(&decl, "pre-push-cargo-test", &format!("run: '{shell}'"));
            assert!(
                p.iter().any(|p| p.what.contains("shell rewrites")),
                "{shell}: {p:?}"
            );
        }
        // `,` and `=` are no shell syntax: equal commands stay silent.
        let plain = "cargo test --features a,b -- --test-threads=1";
        let decl = format!("pre-commit  cargo-test  *.rs  block  {plain}\n");
        let p = drift_with(&decl, "pre-push-cargo-test", &format!("run: {plain}"));
        assert!(!p.iter().any(|p| p.what.contains("defers to")), "{p:?}");
        // A `files` declaration never equals, and says why.
        let p = drift_with(
            "pre-commit  cargo-test  *.rs  block  files cargo test --workspace\n",
            "pre-push-cargo-test",
            "run: cargo test --workspace",
        );
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(
            p[0].what
                .contains("runs `cargo test --workspace` (plus the changed files)"),
            "{p:?}"
        );
        // A piped step differs from both.
        let p = drift_with(
            both,
            "pre-push-cargo-test",
            "run: cargo test --workspace | tee log",
        );
        assert_eq!(p.len(), 2, "{p:?}");
    }

    /// The npm gate pairs per script, so the step's script names the
    /// declaration.
    #[test]
    fn a_js_step_is_compared_with_its_scripts_declaration() {
        let decl = "pre-commit  test:unit  *.ts  block  pnpm vitest run\n";
        let p = drift_with(decl, "pre-push-run-tests-js", "run: pnpm test:unit");
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(
            p[0].what.contains("defers to `pre-commit test:unit`"),
            "{p:?}"
        );
        assert_eq!(
            drift_with(decl, "pre-push-run-tests-js", "run: yarn test"),
            vec![],
            "no `test` declaration"
        );
        let test = "pre-commit  test  *.ts  block  yarn test\n";
        assert_eq!(
            drift_with(test, "pre-push-run-tests-js", "run: yarn test"),
            vec![]
        );
    }

    /// f140: an inherited `env:` is reported at each gated step's line,
    /// naming who skips (the step's `if:`), the key and the line it comes
    /// from — not twice at the `env:` line, as if greengate skipped tests.
    #[test]
    fn an_inherited_env_is_reported_at_each_gated_step() {
        let gate = "if: ${{ !contains(fromJSON(steps.attest.outputs.gates), 'pre-push-go-test') }}";
        let text = format!(
            "name: ci\non:\n  push:\nenv:\n  REGISTRY: ghcr.io\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - id: attest\n        uses: greenharness/greensummit@v2\n      - name: unit\n        {gate}\n        run: go test ./...\n      - name: again\n        {gate}\n        run: go test ./...\n"
        );
        let problems = builtin_drift_texts(
            "greengate.conf",
            &[],
            &[(".github/workflows/ci.yaml".into(), text)],
        );
        assert_eq!(
            problems
                .iter()
                .map(|problem| problem.line)
                .collect::<Vec<_>>(),
            [13, 16],
            "{problems:?}"
        );
        for one in &problems {
            assert!(
                one.what.contains(
                    "`pre-push-go-test` is skipped by this step's `if:`, but the step inherits `env:` from line 4 (move it onto the other steps that need it, or drop the `if:`)"
                ),
                "{problems:?}"
            );
        }

        let text = format!(
            "name: ci\non:\n  push:\njobs:\n  web:\n    runs-on: ubuntu-latest\n    defaults:\n      run:\n        working-directory: web\n    steps:\n      - id: attest\n        uses: greenharness/greensummit@v2\n      - {gate}\n        run: go test ./...\n"
        );
        let problems = builtin_drift_texts(
            "greengate.conf",
            &[],
            &[(".github/workflows/ci.yaml".into(), text)],
        );
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].line, 13, "{problems:?}");
        assert!(
            problems[0]
                .what
                .contains("inherits `defaults:` from line 7"),
            "{problems:?}"
        );
    }

    /// #288: a step skipped on a built-in test gate must run that gate's
    /// command, under the stated equivalences.
    #[test]
    fn a_builtin_gate_step_is_compared_with_the_local_command() {
        assert_eq!(drift("run: cargo test"), vec![]);
        assert_eq!(
            drift("run: cargo test --workspace --all-features -q"),
            vec![]
        );
        let locked = drift("run: cargo test --workspace --locked");
        assert_eq!(locked.len(), 1, "{locked:?}");
        assert!(locked[0].what.contains("pre-push-cargo-test"), "{locked:?}");
        assert_eq!(drift("run: make test").len(), 1);
        assert_eq!(
            drift("run: |\n          cargo test").len(),
            1,
            "a block scalar differs"
        );
        assert_eq!(
            drift("run: cargo test\n        env:\n          X: 1").len(),
            1
        );
    }

    #[test]
    fn the_builtin_equivalences() {
        assert!(builtin_matches("pre-push-go-test", "go test ./..."));
        assert!(!builtin_matches("pre-push-go-test", "go test -race ./..."));
        assert!(builtin_matches(
            "pre-push-pytest",
            "uv run --no-sync pytest"
        ));
        assert!(builtin_matches("pre-push-pytest", "python -m pytest -q"));
        assert!(!builtin_matches(
            "pre-push-pytest",
            "uv run pytest --cov-fail-under=80"
        ));
        assert!(builtin_matches(
            "pre-push-run-tests-js",
            "pnpm run test:unit"
        ));
        assert!(builtin_matches("pre-push-run-tests-js", "npm test"));
        assert!(!builtin_matches("pre-push-run-tests-js", "pnpm coverage"));
        assert!(!builtin_matches(
            "pre-push-cargo-test",
            "cargo test | tee log"
        ));
    }

    /// A step that runs only when attested reports the skip; it is not one.
    #[test]
    fn a_step_run_when_attested_is_not_a_skipped_one() {
        assert_eq!(
            skipped_builtin("if: ${{ contains(fromJSON(x), 'pre-push-cargo-test') }}"),
            None
        );
        assert_eq!(
            skipped_builtin("if: ${{ !contains(fromJSON(x), 'pre-push-cargo-test') }}"),
            Some("pre-push-cargo-test")
        );
    }

    fn gates(text: &str) -> Vec<TreeGate> {
        let g = tree_gates(text);
        assert!(!g.is_empty(), "no gate parsed from {text:?}");
        g
    }

    fn check(manifest: &str, workflow: &str) -> Vec<Problem> {
        check_texts(
            crate::manifest::MANIFEST,
            &gates(manifest),
            &[(
                ".forgejo/workflows/ci.yaml".to_string(),
                workflow.to_string(),
            )],
        )
    }

    const ESLINT: &str = "tree eslint eslint * attest npm run lint -- {cache}";

    fn wf(step_run: &str) -> String {
        format!(
            "name: ci\non:\n  push:\njobs:\n  checks:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - id: attest\n        uses: greenharness/greensummit@v2\n      - name: Lint\n        if: ${{{{ !contains(fromJSON(steps.attest.outputs.gates || '[]'), 'tree-eslint') }}}}\n        {step_run}\n"
        )
    }

    #[test]
    fn parity_matching_run_passes() {
        assert_eq!(check(ESLINT, &wf("run: npm run lint")), vec![]);
    }

    #[test]
    fn parity_quoted_run_passes() {
        assert_eq!(check(ESLINT, &wf("run: 'npm run lint'")), vec![]);
    }

    #[test]
    fn parity_drifted_run_fails() {
        let p = check(ESLINT, &wf("run: npm run lint -- --max-warnings 0"));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0]
            .what
            .contains("runs `npm run lint -- --max-warnings 0` here"));
    }

    #[test]
    fn parity_block_scalar_rejected() {
        let p = check(ESLINT, &wf("run: |\n          npm run lint"));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].what.contains("block scalar"));
    }

    #[test]
    fn parity_anchor_rejected() {
        let p = check(ESLINT, &wf("run: *lint"));
        assert!(p[0].what.contains("anchor"), "{p:?}");
    }

    #[test]
    fn parity_interpolation_rejected() {
        let p = check(ESLINT, &wf("run: npm run ${{ matrix.task }}"));
        assert!(p[0].what.contains("interpolation"), "{p:?}");
    }

    #[test]
    fn parity_step_env_rejected() {
        let p = check(
            ESLINT,
            &wf("env:\n          CI: '1'\n        run: npm run lint"),
        );
        assert!(p[0].what.contains("step-level `env:`"), "{p:?}");
    }

    #[test]
    fn parity_step_shell_rejected() {
        let p = check(ESLINT, &wf("shell: bash\n        run: npm run lint"));
        assert!(p[0].what.contains("step-level `shell:`"), "{p:?}");
    }

    #[test]
    fn parity_undeclared_working_directory_rejected() {
        let p = check(
            ESLINT,
            &wf("working-directory: web\n        run: npm run lint"),
        );
        assert!(p[0].what.contains("working-directory"), "{p:?}");
    }

    #[test]
    fn parity_declared_cwd_passes() {
        let p = check(
            "tree eslint eslint * attest cwd=web npm run lint",
            &wf("working-directory: web\n        run: npm run lint"),
        );
        assert_eq!(p, vec![]);
    }

    #[test]
    fn parity_cwd_without_working_directory_rejected() {
        let p = check(
            "tree eslint eslint * attest cwd=web npm run lint",
            &wf("run: npm run lint"),
        );
        assert!(p[0].what.contains("no `working-directory:`"), "{p:?}");
    }

    #[test]
    fn parity_job_env_rejected() {
        let w = wf("run: npm run lint").replace(
            "    runs-on: ubuntu-latest\n",
            "    runs-on: ubuntu-latest\n    env:\n      NODE_ENV: test\n",
        );
        let p = check(ESLINT, &w);
        assert!(p[0].what.contains("inherits"), "{p:?}");
    }

    #[test]
    fn parity_job_defaults_rejected() {
        let w = wf("run: npm run lint").replace(
            "    runs-on: ubuntu-latest\n",
            "    runs-on: ubuntu-latest\n    defaults:\n      run:\n        working-directory: web\n",
        );
        let p = check(ESLINT, &w);
        assert!(p[0].what.contains("inherits"), "{p:?}");
    }

    #[test]
    fn parity_workflow_shell_bash_accepted_for_a_simple_command() {
        let w = wf("run: npm run lint")
            .replace("jobs:\n", "defaults:\n  run:\n    shell: bash\njobs:\n");
        assert_eq!(check(ESLINT, &w), vec![]);
    }

    #[test]
    fn parity_job_shell_bash_accepted_for_a_simple_command() {
        let w = wf("run: npm run lint").replace(
            "    runs-on: ubuntu-latest\n",
            "    runs-on: ubuntu-latest\n    defaults:\n      run:\n        shell: bash\n",
        );
        assert_eq!(check(ESLINT, &w), vec![]);
    }

    #[test]
    fn parity_shell_bash_rejected_for_a_pipeline() {
        let w = wf("run: npm run lint | tee lint.log")
            .replace("jobs:\n", "defaults:\n  run:\n    shell: bash\njobs:\n");
        let p = check(
            "tree eslint eslint * attest npm run lint | tee lint.log",
            &w,
        );
        assert!(p[0].what.contains("simple command"), "{p:?}");
    }

    #[test]
    fn parity_other_shell_rejected() {
        let w =
            wf("run: npm run lint").replace("jobs:\n", "defaults:\n  run:\n    shell: sh\njobs:\n");
        let p = check(ESLINT, &w);
        assert!(p[0].what.contains("inherits `env:` or"), "{p:?}");
    }

    #[test]
    fn parity_shell_bash_plus_working_directory_rejected() {
        let w = wf("run: npm run lint").replace(
            "jobs:\n",
            "defaults:\n  run:\n    shell: bash\n    working-directory: web\njobs:\n",
        );
        let p = check(ESLINT, &w);
        assert!(p[0].what.contains("inherits `env:` or"), "{p:?}");
    }

    #[test]
    fn parity_workflow_env_still_rejected_beside_shell_bash() {
        let w = wf("run: npm run lint").replace(
            "jobs:\n",
            "defaults:\n  run:\n    shell: bash\nenv:\n  CI: '1'\njobs:\n",
        );
        let p = check(ESLINT, &w);
        assert!(p[0].what.contains("inherits `env:` or"), "{p:?}");
    }

    #[test]
    fn parity_undeclared_gate_rejected() {
        let p = check(
            "tree prettier prettier * attest npx prettier --check .",
            &wf("run: npm run lint"),
        );
        assert!(
            p.iter()
                .any(|p| p.what.contains("`tree-eslint` is not declared")),
            "{p:?}"
        );
        assert!(
            p.iter().any(|p| p.what.contains("no workflow step")),
            "{p:?}"
        );
    }

    #[test]
    fn parity_declared_gate_without_step_rejected() {
        let p = check(
            ESLINT,
            "name: ci\njobs:\n  a:\n    steps:\n      - run: true\n",
        );
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].what.contains("no workflow step is skipped on it"));
    }

    #[test]
    fn parity_job_level_reference_rejected() {
        let w = "name: ci\njobs:\n  lint:\n    if: ${{ !contains(fromJSON(needs.a.outputs.gates), 'tree-eslint') }}\n    steps:\n      - run: npm run lint\n";
        let p = check(ESLINT, w);
        assert!(p.iter().any(|p| p.what.contains("outside a step")), "{p:?}");
    }

    #[test]
    fn parity_two_gates_on_one_step_rejected() {
        let w = wf("run: npm run lint").replace(
            "'tree-eslint') }}",
            "'tree-eslint') && !contains(fromJSON(steps.attest.outputs.gates), 'tree-prettier') }}",
        );
        let p = check(
            "tree eslint eslint * attest npm run lint\ntree prettier prettier * attest npx prettier --check .",
            &w,
        );
        let several = p
            .iter()
            .find(|p| p.what.contains("several tree gates"))
            .unwrap_or_else(|| panic!("{p:?}"));
        // The problem names the step's own line (`- name: Lint`), where the
        // reader has to look.
        assert_eq!(several.line, 11, "{several:?}");
    }
}
