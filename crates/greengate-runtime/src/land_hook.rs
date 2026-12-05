//! The greengate the pre-push hook runs, against the one running `land`.
//!
//! A built-in gate's stamp is sealed under the version of the binary that ran
//! it ([`crate::gate_identity::builtin_token`]). Land's pre-stage runs in land's
//! own binary; the push it then makes runs the repository's pre-push hook,
//! which runs the binary baked into the hook. When the two versions differ,
//! the pre-stage finds the tree stamped and the hook finds no stamp of its own
//! version: `evidence-missing`, and `rehearse --wait` says there is nothing to
//! rehearse, so following the refusal's advice loops (follow-up f06, seen
//! 2026-11-21 when a worktree's `pnpm install` re-baked the shared hooks to
//! its `node_modules` greengate).
//!
//! So land asks first, before the pre-stage: which binary would the hook run,
//! and what version is it? A different version refuses at once, naming both.
//! Every question this cannot answer (a hook that is not ours, a binary that
//! does not answer `--version`) lets land go on as before: a probe that fails
//! is never a new way to refuse.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The pre-push hook would run another greengate version than this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Split {
    /// The binary the hook resolves to, as the shim would spell it.
    pub hook_bin: String,
    pub hook_version: String,
}

impl Split {
    /// The refusal's one line.
    pub fn why(&self) -> String {
        format!(
            "the pre-push hook runs greengate {} ({}), this land is greengate {}: \
             the stamps land makes would not count at that hook; nothing was pushed",
            self.hook_version,
            self.hook_bin,
            env!("CARGO_PKG_VERSION"),
        )
    }

    /// What to run instead: re-bake the hooks to this binary, or land with
    /// the hook's. A re-bake does not stick in a repository whose `prepare`
    /// runs `greengate init` from its own `node_modules`, hence the second.
    pub fn next(&self, me: &Path, again: &str) -> Vec<String> {
        vec![
            format!("{} init", crate::land::shell_word(&me.to_string_lossy())),
            again.to_string(),
            self.hook_land(again),
        ]
    }

    /// The refusal's one line when the split appeared during the pre-stage
    /// (f40): the hook's binary was replaced while the gates ran.
    pub fn why_changed(&self) -> String {
        format!(
            "the pre-push hook's greengate changed during the pre-stage, from {} to {}; \
             the stamps just made would not count there; nothing was pushed",
            env!("CARGO_PKG_VERSION"),
            self.hook_version,
        )
    }

    /// What to run after [`Split::why_changed`]: land with the hook's binary
    /// first, then land again. No `init`: the upgrade was deliberate.
    pub fn next_changed(&self, again: &str) -> Vec<String> {
        vec![self.hook_land(again), again.to_string()]
    }

    /// `again` (`greengate land …`) run by the hook's binary.
    fn hook_land(&self, again: &str) -> String {
        let land_args = again.split_once(' ').map_or("land", |(_, rest)| rest);
        format!("{} {land_args}", crate::land::shell_word(&self.hook_bin))
    }
}

/// The split, when there is one: this repository's pre-push hook is our shim
/// and resolves to a binary whose version differs from this one's.
pub(crate) fn split() -> Option<Split> {
    let installed = crate::install::installed_here();
    // Not our shim (a hand-written hook, none at all): no greengate runs at
    // the push, so there is nothing to disagree with.
    let (_, baked) = installed
        .shims
        .iter()
        .find(|(name, _)| *name == "pre-push")?;
    let hook_bin = resolve(
        std::env::var_os("GIT_HOOKS_BIN").as_deref(),
        baked.as_deref(),
        std::env::var_os("HOME").as_deref(),
        &|tool| crate::hooks::common::which(tool),
    )?;
    split_with(hook_bin, env!("CARGO_PKG_VERSION"), &version_of)
}

/// [`split`] once the hook's binary is known. The binary is always asked its
/// version, even when it is land's own file: a binary replaced at the same
/// path, or a symlink re-pointed (a Homebrew upgrade), is the same path with
/// another version (f40, the f13 sighting). A probe that fails is no split;
/// the hook's own refusal then names a stale stamp ([`stale`]).
pub(crate) fn split_with(
    hook_bin: String,
    mine: &str,
    probe: &dyn Fn(&str) -> Option<String>,
) -> Option<Split> {
    let hook_version = probe(&hook_bin)?;
    (hook_version != mine).then_some(Split {
        hook_bin,
        hook_version,
    })
}

/// Owed built-in gates whose stamp another greengate version made (f40): the
/// hook's refusal names the split instead of a bare `evidence-missing`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stale {
    pub gates: Vec<String>,
    /// The version the stamps were sealed under, when land said which it is
    /// and every stale gate holds that version's token. `None` covers both an
    /// older land that said nothing and a version no stale token matches: the
    /// refusal says "not recorded", which is true of either.
    pub stamped: Option<String>,
}

/// The owed gates of `missing` that passed on a pushed tip's tree under
/// another version: a built-in gate whose note holds a `run … <gate> pass`
/// line and a token of that gate that is not this binary's. `None` when
/// there is none.
pub(crate) fn stale(
    missing: &[&str],
    tips: &[String],
    externals: &[crate::manifest::External],
    land_version: Option<&str>,
) -> Option<Stale> {
    let builtin: Vec<&str> = missing
        .iter()
        .copied()
        .filter(|g| crate::gate_identity::is_builtin(externals, g))
        .collect();
    if builtin.is_empty() || tips.is_empty() {
        return None;
    }
    let stamps = crate::gate_stamp::stamps_for(tips);
    let mut tokens: Vec<&str> = stamps.values().flatten().map(String::as_str).collect();
    tokens.sort_unstable();
    tokens.dedup();
    let mut runs = Vec::new();
    for tip in tips {
        if let Some(tree) =
            crate::git::stdout(&["rev-parse", "--verify", "-q", &format!("{tip}^{{tree}}")])
        {
            runs.extend(crate::gate_stamp::runs_on(&tree));
        }
    }
    stale_in(&builtin, &tokens, &runs, land_version, &|gate, version| {
        crate::gate_identity::builtin_token_for(gate, version)
    })
}

/// [`stale`] on what the notes hold: `tokens` (every token on the pushed
/// tips) and `runs` (their trees' run lines). `seal(gate, version)` is
/// [`crate::gate_identity::builtin_token_for`].
pub(crate) fn stale_in(
    builtin: &[&str],
    tokens: &[&str],
    runs: &[crate::gate_stamp::Run],
    land_version: Option<&str>,
    seal: &dyn Fn(&str, &str) -> Option<String>,
) -> Option<Stale> {
    let mine = |gate: &str| seal(gate, env!("CARGO_PKG_VERSION"));
    let mut gates = Vec::new();
    let mut all_named = land_version.is_some();
    for gate in builtin {
        let passed = runs
            .iter()
            .any(|r| r.gate == *gate && r.outcome == crate::gate_stamp::RunOutcome::Passed);
        let own = mine(gate);
        // This version's own stamp is there: whatever else the note holds,
        // the gate is not owed for a version split.
        if own.as_deref().is_some_and(|o| tokens.contains(&o)) {
            continue;
        }
        let foreign: Vec<&str> = tokens
            .iter()
            .copied()
            .filter(|t| crate::gate_identity::base(t) == *gate && Some(*t) != own.as_deref())
            .collect();
        if !passed || foreign.is_empty() {
            continue;
        }
        let named = land_version
            .and_then(|v| seal(gate, v))
            .is_some_and(|t| foreign.contains(&t.as_str()));
        all_named &= named;
        gates.push(gate.to_string());
    }
    (!gates.is_empty()).then(|| Stale {
        gates,
        stamped: all_named
            .then(|| land_version.map(str::to_string))
            .flatten(),
    })
}

/// The binary the hook shim would exec, in the shim's own order
/// (`templates/hooks/pre-commit`, the `BIN=` chain): `$GIT_HOOKS_BIN`, the
/// baked path, `~/.local/bin`, then `PATH`. Keep the two in step.
pub(crate) fn resolve(
    git_hooks_bin: Option<&OsStr>,
    baked: Option<&str>,
    home: Option<&OsStr>,
    which: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let runnable = |p: &Path| crate::gate_identity::is_executable(p);
    if let Some(bin) = git_hooks_bin.filter(|b| !b.is_empty()) {
        if runnable(Path::new(bin)) {
            return Some(bin.to_string_lossy().into_owned());
        }
    }
    if let Some(bin) = baked.filter(|b| is_absolute(b)) {
        if runnable(Path::new(bin)) {
            return Some(bin.to_string());
        }
    }
    if let Some(home) = home.filter(|h| !h.is_empty()) {
        let local = PathBuf::from(home).join(".local").join("bin");
        for name in ["greengate", "greengate.exe", "amont", "amont.exe"] {
            let p = local.join(name);
            if runnable(&p) {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    which("greengate").or_else(|| which("amont"))
}

/// The shim's own test: POSIX `/…` or a Windows drive path.
fn is_absolute(p: &str) -> bool {
    let b = p.as_bytes();
    p.starts_with('/')
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'/' | b'\\'))
}

/// `<bin> --version`, bounded; `greengate 4.12.0` (or `amont 2.3.1`) → the
/// version. Anything else is no answer.
fn version_of(bin: &str) -> Option<String> {
    static NEVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let deadline = std::time::Instant::now() + crate::hooks::common::PROBE_DEADLINE;
    let argv = [bin.to_string(), "--version".to_string()];
    let cwd = std::env::current_dir().ok()?;
    let out = crate::tree_run::run_output(&argv, &cwd, deadline, &NEVER).ok()?;
    parse_version(&out)
}

pub(crate) fn parse_version(out: &str) -> Option<String> {
    let mut words = out.lines().next()?.split_whitespace();
    let (name, version) = (words.next()?, words.next()?);
    let ours = matches!(name, "greengate" | "amont");
    let shaped = version.starts_with(|c: char| c.is_ascii_digit()) && version.contains('.');
    (ours && shaped).then(|| version.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn scratch(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("greengate-land-hook-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); // best-effort: a scratch path
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    fn exec(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn land_hook_resolves_in_the_shims_order() {
        let dir = scratch("order");
        let env_bin = dir.join("env/greengate");
        let baked = dir.join("baked/greengate");
        let home = dir.join("home");
        let local = home.join(".local/bin/greengate");
        let none = |_: &str| None;
        let path = |t: &str| (t == "greengate").then(|| "greengate".to_string());
        let s = |p: &Path| p.to_str().unwrap().to_string();

        // Nothing exists yet: only PATH answers.
        let r = |e: Option<&Path>, b: Option<&Path>, w: &dyn Fn(&str) -> Option<String>| {
            resolve(
                e.map(Path::as_os_str),
                b.and_then(Path::to_str),
                Some(home.as_os_str()),
                w,
            )
        };
        assert_eq!(
            r(Some(&env_bin), Some(&baked), &path),
            Some("greengate".into())
        );
        assert_eq!(r(Some(&env_bin), Some(&baked), &none), None);
        exec(&local);
        assert_eq!(r(Some(&env_bin), Some(&baked), &path), Some(s(&local)));
        exec(&baked);
        assert_eq!(r(Some(&env_bin), Some(&baked), &path), Some(s(&baked)));
        exec(&env_bin);
        assert_eq!(r(Some(&env_bin), Some(&baked), &path), Some(s(&env_bin)));
        // A relative baked path is the shim's "unbaked": skipped.
        assert_eq!(
            resolve(None, Some("greengate"), Some(OsStr::new("")), &none),
            None
        );
        let _ = std::fs::remove_dir_all(&dir); // best-effort: a scratch path
    }

    #[test]
    fn land_hook_reads_only_our_version_line() {
        assert_eq!(parse_version("greengate 4.12.0\n"), Some("4.12.0".into()));
        assert_eq!(parse_version("amont 2.3.1"), Some("2.3.1".into()));
        assert_eq!(parse_version("git version 2.47.0"), None);
        assert_eq!(parse_version("greengate: unknown flag"), None);
        assert_eq!(parse_version(""), None);
    }

    /// f40: the f13 shape. The hook's binary is land's own path, replaced in
    /// place by an upgrade: the same file to `canonicalize`, another version
    /// to `--version`. The old same-file shortcut never asked.
    #[test]
    fn land_hook_asks_the_version_even_of_lands_own_path() {
        let me = "/usr/local/bin/greengate".to_string();
        let upgraded = |_: &str| Some("99.0.0".to_string());
        let split = split_with(me.clone(), "5.1.1", &upgraded).expect("a split");
        assert_eq!(split.hook_version, "99.0.0");
        assert_eq!(split.hook_bin, me);
        let same = |_: &str| Some("5.1.1".to_string());
        assert_eq!(split_with(me.clone(), "5.1.1", &same), None);
        // A probe that fails is never a new way to refuse.
        assert_eq!(split_with(me, "5.1.1", &|_: &str| None), None);
    }

    #[test]
    fn land_hook_changed_refusal_runs_the_hooks_binary_first() {
        let split = Split {
            hook_bin: "/opt/my tools/greengate".into(),
            hook_version: "99.0.0".into(),
        };
        let why = split.why_changed();
        assert!(why.contains("changed during the pre-stage"), "{why}");
        assert!(why.contains(&format!("from {} to 99.0.0", env!("CARGO_PKG_VERSION"))));
        assert_eq!(
            split.next_changed("greengate land --tag v1"),
            [
                "'/opt/my tools/greengate' land --tag v1",
                "greengate land --tag v1"
            ]
        );
    }

    fn run(gate: &str, outcome: crate::gate_stamp::RunOutcome) -> crate::gate_stamp::Run {
        crate::gate_stamp::Run {
            at: 1,
            gate: gate.into(),
            outcome,
            ms: 1,
        }
    }

    /// A fake seal: `<gate>@<version>`, so a test reads which version a
    /// token stands for.
    fn seal(gate: &str, version: &str) -> Option<String> {
        Some(format!("{gate}@{version}"))
    }

    #[test]
    fn land_hook_finds_a_pass_sealed_under_another_version() {
        use crate::gate_stamp::RunOutcome::{Failed, Passed};
        let mine = format!("pre-push-cargo-test@{}", env!("CARGO_PKG_VERSION"));
        let runs = [run("pre-push-cargo-test", Passed)];
        let gate = ["pre-push-cargo-test"];

        // Land said 0.0.1 and the note holds 0.0.1's token: named.
        let tokens = ["pre-push-cargo-test@0.0.1"];
        let got = stale_in(&gate, &tokens, &runs, Some("0.0.1"), &seal).unwrap();
        assert_eq!(got.gates, ["pre-push-cargo-test"]);
        assert_eq!(got.stamped.as_deref(), Some("0.0.1"));

        // An older land said nothing: still stale, version not recorded.
        let got = stale_in(&gate, &tokens, &runs, None, &seal).unwrap();
        assert_eq!(got.stamped, None);

        // Land's version is not the one the token holds: not recorded.
        let got = stale_in(&gate, &tokens, &runs, Some("0.0.2"), &seal).unwrap();
        assert_eq!(got.stamped, None);

        // Only this version's own token: nothing stale.
        assert_eq!(stale_in(&gate, &[mine.as_str()], &runs, None, &seal), None);
        // A foreign token but no pass line: nothing to say.
        let failed = [run("pre-push-cargo-test", Failed)];
        assert_eq!(stale_in(&gate, &tokens, &failed, None, &seal), None);
        // Another gate's token does not count.
        assert_eq!(
            stale_in(&gate, &["pre-push-secrets@0.0.1"], &runs, None, &seal),
            None
        );
        // This version's own token beside another's: no split to name.
        assert_eq!(
            stale_in(
                &gate,
                &["pre-push-cargo-test@0.0.1", mine.as_str()],
                &runs,
                Some("0.0.1"),
                &seal
            ),
            None
        );
        // A seal that fails names nothing.
        let none = |_: &str, _: &str| None;
        let got = stale_in(&gate, &tokens, &runs, Some("0.0.1"), &none).unwrap();
        assert_eq!(got.stamped, None);
    }

    /// f13's recipe: `printf 'builtin\0<gate>\0<v>' | git hash-object --stdin`.
    #[test]
    fn land_hook_seals_another_version_as_f13_measured() {
        // `hash-object` spawns git in the process cwd: see `crate::TEST_CWD`
        let _cwd = crate::lock_cwd();
        let gate = "pre-push-cargo-test";
        assert_eq!(
            crate::gate_identity::builtin_token_for(gate, "5.1.1").as_deref(),
            Some("pre-push-cargo-test@1a412c1f905ca181")
        );
        assert_eq!(
            crate::gate_identity::builtin_token_for(gate, "5.2.0").as_deref(),
            Some("pre-push-cargo-test@2653670353ffc0f5")
        );
    }

    #[test]
    fn land_hook_names_both_versions_and_both_ways_out() {
        let split = Split {
            hook_bin: "/repo/node_modules/greengate".into(),
            hook_version: "4.11.0".into(),
        };
        let why = split.why();
        assert!(
            why.contains("greengate 4.11.0 (/repo/node_modules/greengate)"),
            "{why}"
        );
        assert!(why.contains(&format!(
            "this land is greengate {}",
            env!("CARGO_PKG_VERSION")
        )));
        let next = split.next(
            Path::new("/usr/local/bin/greengate"),
            "greengate land --tag v1",
        );
        assert_eq!(
            next,
            [
                "/usr/local/bin/greengate init",
                "greengate land --tag v1",
                "/repo/node_modules/greengate land --tag v1",
            ]
        );
    }
}
