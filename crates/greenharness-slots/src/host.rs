//! The host sizing keys and switches, resolved once for every client
//! (ADR-0021).
//! `resolve` is pure: the environment, the `git config --show-scope` rows and
//! the detected core count are passed in, and it returns the values, where
//! each came from, and the warnings. The caller prints the warnings, so this
//! module writes nothing.
//!
//! Precedence, as greengate's `host_integer_or` has it: a valid environment
//! variable, then the last `global` or `system` row for the key, then the
//! detected default. An invalid environment value is a warning and the next
//! source is read; an invalid git value is a warning and the default is used.
//! A key set only in a repository's own config is a warning, never used.

use std::ops::RangeInclusive;
use std::sync::OnceLock;

use crate::Sizing;

/// The git key for the core count, and its environment name.
pub const CORES_KEY: &str = "greengate.hostCores";
pub const CORES_ENV: &str = "GREENGATE_HOST_CORES";
/// The git key for the slot count (unset auto, `0` off, `N` fixed), and its
/// environment name.
pub const SLOTS_KEY: &str = "greengate.hostSlots";
pub const SLOTS_ENV: &str = "GREENGATE_HOST_SLOTS";

/// The git key for slot promotion (`0` off, `1` or unset on), and its
/// environment name. The environment can only turn promotion off.
pub const PROMOTE_KEY: &str = "greengate.hostPromote";
pub const PROMOTE_ENV: &str = "GREENGATE_HOST_PROMOTE";

/// The git key for the floor of 2 under automatic sizing (`0` off, `1` or
/// unset on), and its environment name. The environment can only turn it off.
pub const SECOND_SLOT_KEY: &str = "greengate.hostSecondSlot";
pub const SECOND_SLOT_ENV: &str = "GREENGATE_HOST_SECOND_SLOT";

/// Accepted range of the core count.
pub const CORES_RANGE: RangeInclusive<i64> = 1..=1024;
/// Accepted range of the slot count.
pub const SLOTS_RANGE: RangeInclusive<i64> = 0..=64;

/// One `git config --show-scope --get-regexp` row: (scope, lowercased key,
/// value).
pub type Row = (String, String, String);

/// Where a resolved value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// The environment variable.
    Env,
    /// `git config --global`.
    Global,
    /// `git config --system`.
    System,
    /// Detected: the physical cores, or automatic sizing for the slots.
    Detected,
    /// Detected, but the OS reported no physical count: the logical count.
    LogicalFallback,
    /// Detected, but an affinity or cgroup limit allows fewer cores than the
    /// physical count: that limit.
    LimitedByAffinity,
}

impl Source {
    /// `env`, `global`, `system`, `detected`, `detected (logical fallback)`,
    /// `limited by affinity`.
    pub fn name(self) -> &'static str {
        match self {
            Source::Env => "env",
            Source::Global => "global",
            Source::System => "system",
            Source::Detected => "detected",
            Source::LogicalFallback => "detected (logical fallback)",
            Source::LimitedByAffinity => "limited by affinity",
        }
    }

    /// A stable token for machine output (`slots --json`): `env`, `global`,
    /// `system`, `detected`, `logical_fallback`, `limited_by_affinity`. Unlike
    /// [`Source::name`], it never changes once released.
    pub fn token(self) -> &'static str {
        match self {
            Source::Env => "env",
            Source::Global => "global",
            Source::System => "system",
            Source::Detected => "detected",
            Source::LogicalFallback => "logical_fallback",
            Source::LimitedByAffinity => "limited_by_affinity",
        }
    }
}

/// The warning when git cannot list config with scopes: the host keys are
/// not read. One text for every client.
pub const NO_SCOPES_WARNING: &str = "git cannot list config with scopes, so the host keys are \
     not read; using the detected sizing\n  Fix: check that git runs (git config --global --list)";

/// A value and the source it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved<T> {
    pub value: T,
    pub source: Source,
}

/// The host sizing keys and the second-slot switch, resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HostSizing {
    pub cores: Resolved<u32>,
    /// The slot sizing; `None` when `greengate.hostSlots 0` turns slots off.
    pub slots: Resolved<Option<Sizing>>,
    /// What turned the floor of 2 off, or `None` when it is on. It changes
    /// `slots` only under automatic sizing, to [`Sizing::AutoLoad`].
    pub second_slot_off: Option<OffBy>,
    /// Problems found while resolving, each with the fix for its source.
    pub warnings: Vec<String>,
}

/// The core count the slots use when nothing overrides it, and how it was
/// found: the physical count, capped at the logical one (which also honours a
/// cgroup or affinity limit).
pub fn choose_cores(physical: Option<u32>, logical: u32) -> Resolved<u32> {
    let logical = logical.max(1);
    match physical {
        None => Resolved {
            value: logical,
            source: Source::LogicalFallback,
        },
        Some(p) if p > logical => Resolved {
            value: logical,
            source: Source::LimitedByAffinity,
        },
        Some(p) => Resolved {
            value: p.max(1),
            source: Source::Detected,
        },
    }
}

/// Resolve the keys and the switch from the environment `env`, the git `rows`, and the
/// `detected` core count.
pub fn resolve(
    env: impl Fn(&str) -> Option<String>,
    rows: &[Row],
    detected: Resolved<u32>,
) -> HostSizing {
    let (cores, cores_warnings) = read_key(
        CORES_KEY,
        CORES_ENV,
        CORES_RANGE,
        &env,
        rows,
        &format!("{} detected cores", detected.value),
    );
    let (slots, slots_warnings) = read_key(SLOTS_KEY, SLOTS_ENV, SLOTS_RANGE, &env, rows, "auto");
    let cores = match cores {
        Some(r) => Resolved {
            value: u32::try_from(r.value).unwrap_or(u32::MAX),
            source: r.source,
        },
        None => detected,
    };
    let (second_slot_off, switch_warnings) = resolve_switch(&SECOND_SLOT_SWITCH, &env, Some(rows));
    let slots = match slots {
        Some(Resolved { value: 0, source }) => Resolved {
            value: None,
            source,
        },
        Some(Resolved { value, source }) => Resolved {
            value: Some(Sizing::Fixed(u32::try_from(value).unwrap_or(u32::MAX))),
            source,
        },
        None => Resolved {
            value: Some(match second_slot_off {
                None => Sizing::Auto,
                Some(_) => Sizing::AutoLoad,
            }),
            source: Source::Detected,
        },
    };
    HostSizing {
        cores,
        slots,
        second_slot_off,
        warnings: cores_warnings
            .into_iter()
            .chain(slots_warnings)
            .chain(switch_warnings)
            .collect(),
    }
}

/// One key: the value a person set and where, or `None` for the default, and
/// any warnings. `using` names the default in a warning (`6 detected cores`).
fn read_key(
    key: &str,
    env_name: &str,
    range: RangeInclusive<i64>,
    env: &impl Fn(&str) -> Option<String>,
    rows: &[Row],
    using: &str,
) -> (Option<Resolved<i64>>, Vec<String>) {
    let mut warnings = Vec::new();
    // Parsed once: the value used is the value checked.
    let accept = |raw: &str| -> Result<i64, String> {
        match raw.trim().parse::<i64>() {
            Ok(v) if range.contains(&v) => Ok(v),
            Ok(v) => Err(format!("{v}, outside {}..={}", range.start(), range.end())),
            Err(_) => Err(format!("{raw:?}, not a whole number")),
        }
    };

    if let Some(raw) = env(env_name).filter(|v| !v.trim().is_empty()) {
        match accept(&raw) {
            Ok(value) => {
                return (
                    Some(Resolved {
                        value,
                        source: Source::Env,
                    }),
                    warnings,
                )
            }
            Err(why) => warnings.push(format!(
                "{env_name} is {why}; reading git config instead\n  Fix: unset {env_name}"
            )),
        }
    }

    let wanted = key.to_ascii_lowercase();
    let host = rows
        .iter()
        .rev()
        .find(|(scope, k, _)| *k == wanted && (scope == "global" || scope == "system"));
    if host.is_none() && rows.iter().any(|(_, k, _)| *k == wanted) {
        warnings.push(format!(
            "{key} in this repository is ignored (host keys are global); using {using}\n  \
             Fix: git config --unset {key}, then git config --global {key} <n>"
        ));
    }
    let Some((scope, _, raw)) = host else {
        return (None, warnings);
    };
    let source = if scope == "system" {
        Source::System
    } else {
        Source::Global
    };
    match accept(raw) {
        Ok(value) => (Some(Resolved { value, source }), warnings),
        Err(why) => {
            warnings.push(format!(
                "{key} in git config --{scope} is {why}; using {using}\n  \
                 Fix: git config --{scope} --unset {key}"
            ));
            (None, warnings)
        }
    }
}

/// The rows of a `git config --show-scope --get-regexp` run, from its exit
/// code and stdout. git exits 1 when no key matches, which is no rows, not a
/// failure; any other failure is `None`, git cannot report scopes.
pub fn rows_from(code: Option<i32>, stdout: &[u8]) -> Option<Vec<Row>> {
    match code {
        Some(0) => Some(parse_rows(&String::from_utf8_lossy(stdout))),
        Some(1) => Some(Vec::new()),
        _ => None,
    }
}

/// `scope<TAB>key value` lines, the key lowercased (git keys are
/// case-insensitive).
pub fn parse_rows(text: &str) -> Vec<Row> {
    text.lines()
        .filter_map(|line| {
            let (scope, rest) = line.split_once('\t')?;
            let (k, v) = rest.split_once(' ').unwrap_or((rest, ""));
            Some((scope.to_string(), k.to_ascii_lowercase(), v.to_string()))
        })
        .collect()
}

/// The arguments of the one git call that lists the host keys.
pub const GIT_ARGS: [&str; 4] = ["config", "--show-scope", "--get-regexp", r"^greengate\."];

/// Which setting turned a host switch off: slot promotion, or the floor of 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffBy {
    /// The switch's environment variable at `0`, for one process.
    Env,
    /// The switch's key at `0` in `git config --global`.
    Global,
    /// The switch's key at `0` in `git config --system`.
    System,
}

impl OffBy {
    /// The journal token: `env`, `global` or `system`.
    pub fn token(self) -> &'static str {
        match self {
            OffBy::Env => "env",
            OffBy::Global => "global",
            OffBy::System => "system",
        }
    }

    /// The git scope flag that set it, for a command that undoes it.
    fn git_flag(self) -> &'static str {
        match self {
            OffBy::System => "--system",
            OffBy::Global | OffBy::Env => "--global",
        }
    }
}

/// One on/off host switch: its names, and the words its warnings use.
struct Switch {
    key: &'static str,
    env: &'static str,
    /// The key's short name, when git cannot list scopes.
    short: &'static str,
    /// What an invalid git value leaves as it was.
    stays_on: &'static str,
    /// What the environment's `1` cannot do over a host `0`.
    one_cannot: &'static str,
    /// What only an environment `0` does.
    zero_does: &'static str,
}

const PROMOTE_SWITCH: Switch = Switch {
    key: PROMOTE_KEY,
    env: PROMOTE_ENV,
    short: "hostPromote",
    stays_on: "promotion stays on",
    one_cannot: "does not turn promotion back on",
    zero_does: "only 0 turns promotion off",
};

const SECOND_SLOT_SWITCH: Switch = Switch {
    key: SECOND_SLOT_KEY,
    env: SECOND_SLOT_ENV,
    short: "hostSecondSlot",
    stays_on: "second slot stays on",
    one_cannot: "does not turn it back on",
    zero_does: "only 0 turns it off",
};

/// Whether `slot promote` may move jobs: `None` when promotion is on, else
/// what turned it off. `GREENGATE_HOST_PROMOTE=0` turns it off for one
/// process; else the last `global` or `system` row of [`PROMOTE_KEY`] turns it
/// off with `0`. Anything else leaves it on, with a warning. The environment
/// can only turn promotion off: a `1` never undoes a host `0`, so a session
/// cannot turn a rollback back on (a deliberate exception to the usual
/// environment-first order). `rows` is `None` when git cannot list scopes:
/// the key is then not read, and that is said. A key set only in a
/// repository's own config is ignored with a warning. Pure, as [`resolve`].
pub fn resolve_promote(
    env: impl Fn(&str) -> Option<String>,
    rows: Option<&[Row]>,
) -> (Option<OffBy>, Vec<String>) {
    resolve_switch(&PROMOTE_SWITCH, &env, rows)
}

/// The rule every host switch follows, as [`resolve_promote`] tells it.
fn resolve_switch(
    switch: &Switch,
    env: &impl Fn(&str) -> Option<String>,
    rows: Option<&[Row]>,
) -> (Option<OffBy>, Vec<String>) {
    let Switch {
        key,
        env: env_name,
        short,
        stays_on,
        one_cannot,
        zero_does,
    } = *switch;
    let mut warnings = Vec::new();
    let mut git_off = None;
    match rows {
        None => warnings.push(format!(
            "git cannot list config scopes: {short} is not read\n  \
             Fix: check that git runs (git config --global --list)"
        )),
        Some(rows) => {
            let wanted = key.to_ascii_lowercase();
            let host = rows
                .iter()
                .rev()
                .find(|(scope, k, _)| *k == wanted && (scope == "global" || scope == "system"));
            if host.is_none() && rows.iter().any(|(_, k, _)| *k == wanted) {
                warnings.push(format!(
                    "{key} in a repository is ignored\n  \
                     Fix: git config --global {key} 0 # off"
                ));
            }
            if let Some((scope, _, raw)) = host {
                let by = if scope == "system" {
                    OffBy::System
                } else {
                    OffBy::Global
                };
                match raw.trim() {
                    "0" => git_off = Some(by),
                    "1" => {}
                    other => warnings.push(format!(
                        "{key} is {other:?}: {stays_on}\n  \
                         Fix: git config {} {key} 0 # off",
                        by.git_flag()
                    )),
                }
            }
        }
    }
    if let Some(raw) = env(env_name).filter(|v| !v.trim().is_empty()) {
        match raw.trim() {
            "0" => return (Some(OffBy::Env), warnings),
            "1" => {
                if let Some(by) = git_off {
                    warnings.push(format!(
                        "{env_name}=1 {one_cannot}\n  \
                         Fix: git config {} --unset {key}",
                        by.git_flag()
                    ));
                }
            }
            other => warnings.push(format!(
                "{env_name} is {other:?}; {zero_does}\n  \
                 Fix: unset {env_name}"
            )),
        }
    }
    (git_off, warnings)
}

/// [`resolve_promote`] from this process's environment and the one cached git
/// call: the reader for a client with no rows of its own (relais). The caller
/// prints the warnings, and checks the answer before `promote_in_waiting`.
pub fn promote_from_host() -> (Option<OffBy>, Vec<String>) {
    resolve_promote(|name| std::env::var(name).ok(), git_rows())
}

/// The git rows, read once per process for a client with no rows of its own.
fn git_rows() -> Option<&'static [Row]> {
    static ROWS: OnceLock<Option<Vec<Row>>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let out = std::process::Command::new("git")
            .args(GIT_ARGS)
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        rows_from(out.status.code(), &out.stdout)
    })
    .as_deref()
}

/// [`resolve`] from this process's environment and one cached git
/// call, against the `detected` core count (`crate::detect_cores()`).
pub fn from_host(detected: Resolved<u32>) -> HostSizing {
    let rows = git_rows();
    let mut sizing = resolve(
        |name| std::env::var(name).ok(),
        rows.unwrap_or(&[]),
        detected,
    );
    if rows.is_none() {
        sizing.warnings.push(NO_SCOPES_WARNING.to_string());
    }
    sizing
}

/// The physical core count from a `/proc/cpuinfo` text: the distinct
/// (physical id, core id) pairs. `None` when the text carries neither field
/// (aarch64 does not), so the caller falls back to the logical count.
/// Linux reads it; other platforms compile it for its tests only.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn physical_from_cpuinfo(text: &str) -> Option<u32> {
    let mut pairs = std::collections::BTreeSet::new();
    for block in text.split("\n\n") {
        let mut physical = None;
        let mut core = None;
        for line in block.lines() {
            if let Some((k, v)) = line.split_once(':') {
                match k.trim() {
                    "physical id" => physical = Some(v.trim().to_string()),
                    "core id" => core = Some(v.trim().to_string()),
                    _ => {}
                }
            }
        }
        if let Some(core) = core {
            pairs.insert((physical.unwrap_or_default(), core));
        }
    }
    (!pairs.is_empty()).then(|| u32::try_from(pairs.len()).unwrap_or(u32::MAX))
}

/// The physical core count from sysfs `core_cpus_list` entries: each physical
/// core lists its hardware threads, so the distinct lists are the cores.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn physical_from_core_lists<'a>(
    lists: impl IntoIterator<Item = &'a str>,
) -> Option<u32> {
    let distinct: std::collections::BTreeSet<&str> = lists
        .into_iter()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    (!distinct.is_empty()).then(|| u32::try_from(distinct.len()).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(scope: &str, key: &str, value: &str) -> Row {
        (
            scope.to_string(),
            key.to_ascii_lowercase(),
            value.to_string(),
        )
    }

    fn no_env(_: &str) -> Option<String> {
        None
    }

    const SIX: Resolved<u32> = Resolved {
        value: 6,
        source: Source::Detected,
    };

    #[test]
    fn detected_when_nothing_is_set() {
        let s = resolve(no_env, &[], SIX);
        assert_eq!(s.cores, SIX);
        assert_eq!(
            s.slots,
            Resolved {
                value: Some(Sizing::Auto),
                source: Source::Detected
            }
        );
        assert!(s.warnings.is_empty());
    }

    #[test]
    fn an_override_of_two_gives_two() {
        let env = |n: &str| (n == CORES_ENV).then(|| "2".to_string());
        assert_eq!(
            resolve(env, &[], SIX).cores,
            Resolved {
                value: 2,
                source: Source::Env
            }
        );
    }

    #[test]
    fn env_beats_git() {
        let env = |n: &str| (n == CORES_ENV).then(|| "4".to_string());
        let rows = [row("global", CORES_KEY, "8")];
        let s = resolve(env, &rows, SIX);
        assert_eq!(
            s.cores,
            Resolved {
                value: 4,
                source: Source::Env
            }
        );
    }

    #[test]
    fn invalid_env_falls_through_to_git_with_a_warning() {
        let env = |n: &str| (n == CORES_ENV).then(|| "abc".to_string());
        let rows = [row("global", CORES_KEY, "3")];
        let s = resolve(env, &rows, SIX);
        assert_eq!(
            s.cores,
            Resolved {
                value: 3,
                source: Source::Global
            }
        );
        assert_eq!(s.warnings.len(), 1);
        assert!(
            s.warnings[0].starts_with("GREENGATE_HOST_CORES is \"abc\", not a whole number;"),
            "{}",
            s.warnings[0]
        );
        assert!(s.warnings[0].contains("Fix: unset GREENGATE_HOST_CORES"));
    }

    #[test]
    fn last_global_row_wins_and_system_is_used_when_global_is_absent() {
        let rows = [row("system", SLOTS_KEY, "2")];
        assert_eq!(
            resolve(no_env, &rows, SIX).slots,
            Resolved {
                value: Some(Sizing::Fixed(2)),
                source: Source::System
            }
        );
        let rows = [row("global", SLOTS_KEY, "1"), row("global", SLOTS_KEY, "5")];
        assert_eq!(
            resolve(no_env, &rows, SIX).slots.value,
            Some(Sizing::Fixed(5))
        );
    }

    #[test]
    fn slots_zero_turns_slots_off() {
        let rows = [row("global", SLOTS_KEY, "0")];
        assert_eq!(resolve(no_env, &rows, SIX).slots.value, None);
    }

    #[test]
    fn out_of_range_cores_warns_and_uses_detected() {
        let rows = [row("global", CORES_KEY, "0")];
        let s = resolve(no_env, &rows, SIX);
        assert_eq!(s.cores, SIX);
        assert_eq!(s.warnings.len(), 1);
        assert!(s.warnings[0].contains("using 6 detected cores"));
    }

    #[test]
    fn slots_65_warns_and_uses_auto() {
        let rows = [row("global", SLOTS_KEY, "65")];
        let s = resolve(no_env, &rows, SIX);
        assert_eq!(s.slots.value, Some(Sizing::Auto));
        assert_eq!(s.warnings.len(), 1);
        assert!(s.warnings[0].contains("using auto"));
    }

    #[test]
    fn repo_only_key_is_warned_and_ignored() {
        let rows = [row("local", CORES_KEY, "4")];
        let s = resolve(no_env, &rows, SIX);
        assert_eq!(s.cores, SIX);
        assert_eq!(s.warnings.len(), 1);
        assert!(s.warnings[0].contains("repository"));
    }

    #[test]
    fn non_numeric_git_value_warns_and_uses_detected() {
        let rows = [row("global", CORES_KEY, "abc")];
        let s = resolve(no_env, &rows, SIX);
        assert_eq!(s.cores, SIX);
        assert_eq!(s.warnings.len(), 1);
    }

    fn env_of(v: &'static str) -> impl Fn(&str) -> Option<String> {
        move |k| (k == PROMOTE_ENV).then(|| v.to_string())
    }

    /// Every warning line measured as if each carried the `greengate: warning: `
    /// prefix (the real one is on the first line only: this is the stricter bound).
    fn printed(warnings: &[String]) -> Vec<String> {
        warnings
            .iter()
            .flat_map(|x| x.lines().map(|l| format!("greengate: warning: {l}")))
            .collect()
    }

    #[test]
    fn promotion_is_on_unless_something_turns_it_off() {
        assert_eq!(resolve_promote(no_env, Some(&[])), (None, vec![]));
        let rows = [row("global", PROMOTE_KEY, "1")];
        assert_eq!(resolve_promote(no_env, Some(&rows)), (None, vec![]));
    }

    #[test]
    fn a_host_zero_turns_it_off_and_names_its_scope() {
        let global_zero = [row("global", PROMOTE_KEY, "0")];
        assert_eq!(
            resolve_promote(no_env, Some(&global_zero)).0,
            Some(OffBy::Global)
        );
        let system_zero = [row("system", PROMOTE_KEY, "0")];
        assert_eq!(
            resolve_promote(no_env, Some(&system_zero)).0,
            Some(OffBy::System)
        );
        let last = [
            row("system", PROMOTE_KEY, "0"),
            row("global", PROMOTE_KEY, "1"),
        ];
        assert_eq!(
            resolve_promote(no_env, Some(&last)).0,
            None,
            "the last row wins"
        );
    }

    #[test]
    fn the_environment_only_turns_it_off() {
        assert_eq!(
            resolve_promote(env_of("0"), Some(&[])),
            (Some(OffBy::Env), vec![])
        );
        assert_eq!(resolve_promote(env_of("1"), Some(&[])), (None, vec![]));
        let global_zero = [row("global", PROMOTE_KEY, "0")];
        let (by, warnings) = resolve_promote(env_of("1"), Some(&global_zero));
        assert_eq!(by, Some(OffBy::Global), "a 1 never undoes a host 0");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("--global --unset"), "{warnings:?}");
        let system_zero = [row("system", PROMOTE_KEY, "0")];
        let (_, warnings) = resolve_promote(env_of("1"), Some(&system_zero));
        assert!(warnings[0].contains("--system --unset"), "{warnings:?}");
        let on = [row("global", PROMOTE_KEY, "1")];
        assert_eq!(resolve_promote(env_of("0"), Some(&on)).0, Some(OffBy::Env));
    }

    #[test]
    fn an_invalid_value_leaves_promotion_on_and_names_the_zero() {
        for bad in ["false", "off", "2", ""] {
            let rows = [row("global", PROMOTE_KEY, bad)];
            let (by, warnings) = resolve_promote(no_env, Some(&rows));
            assert_eq!(by, None, "{bad:?} must leave promotion on");
            assert_eq!(warnings.len(), 1, "{bad:?}: {warnings:?}");
            assert!(
                warnings[0].contains("stays on")
                    && warnings[0].contains("--global greengate.hostPromote 0")
            );
        }
        let (by, warnings) = resolve_promote(env_of("off"), Some(&[]));
        assert_eq!((by, warnings.len()), (None, 1));
    }

    #[test]
    fn a_repository_value_is_ignored_with_a_warning() {
        let rows = [row("local", PROMOTE_KEY, "0")];
        let (by, warnings) = resolve_promote(no_env, Some(&rows));
        assert_eq!(by, None);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("in a repository"));
    }

    #[test]
    fn no_scopes_says_so_and_an_environment_zero_still_refuses() {
        let (by, warnings) = resolve_promote(no_env, None);
        assert_eq!(by, None);
        assert!(
            warnings[0].contains("cannot list config scopes"),
            "{warnings:?}"
        );
        assert_eq!(resolve_promote(env_of("0"), None).0, Some(OffBy::Env));
    }

    /// Every line, with the `greengate: warning: ` the person sees, fits 80
    /// columns: the cases a person can reach.
    #[test]
    fn every_promote_warning_fits_eighty_columns_as_printed() {
        let cases: Vec<(Option<OffBy>, Vec<String>)> = vec![
            resolve_promote(no_env, None),
            resolve_promote(no_env, Some(&[row("local", PROMOTE_KEY, "0")])),
            resolve_promote(no_env, Some(&[row("global", PROMOTE_KEY, "false")])),
            resolve_promote(env_of("off"), Some(&[])),
            resolve_promote(env_of("1"), Some(&[row("system", PROMOTE_KEY, "0")])),
        ];
        for (_, warnings) in cases {
            for line in printed(&warnings) {
                assert!(line.chars().count() <= 80, "{line:?}");
            }
        }
    }

    /// The sizing, what turned the floor of 2 off and the warning count, for
    /// an environment value and git rows.
    fn second_slot(env: Option<&str>, rows: &[Row]) -> (Option<Sizing>, Option<OffBy>, usize) {
        let env = |n: &str| env.filter(|_| n == SECOND_SLOT_ENV).map(str::to_string);
        let s = resolve(env, rows, SIX);
        (s.slots.value, s.second_slot_off, s.warnings.len())
    }

    #[test]
    fn the_second_slot_is_on_unless_something_turns_it_off() {
        let on = (Some(Sizing::Auto), None, 0);
        assert_eq!(second_slot(None, &[]), on);
        assert_eq!(second_slot(Some("1"), &[]), on);
        let one = [row("global", SECOND_SLOT_KEY, "1")];
        assert_eq!(second_slot(None, &one), on);
        for (env, scope, by) in [
            (Some("0"), None, OffBy::Env),
            (None, Some("global"), OffBy::Global),
            (None, Some("system"), OffBy::System),
        ] {
            let rows: Vec<Row> = scope
                .map(|scope| row(scope, SECOND_SLOT_KEY, "0"))
                .into_iter()
                .collect();
            let off = (Some(Sizing::AutoLoad), Some(by), 0);
            assert_eq!(second_slot(env, &rows), off);
        }
    }

    #[test]
    fn an_environment_one_never_undoes_a_host_zero_for_the_second_slot() {
        let rows = [row("global", SECOND_SLOT_KEY, "0")];
        let still_off = (Some(Sizing::AutoLoad), Some(OffBy::Global), 1);
        assert_eq!(second_slot(Some("1"), &rows), still_off);
    }

    #[test]
    fn a_repository_or_invalid_second_slot_value_is_warned_about() {
        let on = (Some(Sizing::Auto), None, 1);
        let repository = [row("local", SECOND_SLOT_KEY, "0")];
        assert_eq!(second_slot(None, &repository), on);
        let invalid = [row("global", SECOND_SLOT_KEY, "2")];
        assert_eq!(second_slot(None, &invalid), on);
        assert_eq!(second_slot(Some("2"), &[]), on);
    }

    #[test]
    fn fixed_slots_stay_fixed_beside_the_second_slot_switch() {
        let rows = [
            row("global", SLOTS_KEY, "3"),
            row("global", SECOND_SLOT_KEY, "0"),
        ];
        let s = resolve(no_env, &rows, SIX);
        let fixed = Resolved {
            value: Some(Sizing::Fixed(3)),
            source: Source::Global,
        };
        assert_eq!(s.slots, fixed);
        assert_eq!(s.second_slot_off, Some(OffBy::Global));
    }

    #[test]
    fn every_second_slot_warning_fits_eighty_columns_as_printed() {
        let zero = [row("system", SECOND_SLOT_KEY, "0")];
        let env_of = |v: &'static str| move |k: &str| (k == SECOND_SLOT_ENV).then(|| v.to_string());
        let cases = [
            resolve(no_env, &[row("local", SECOND_SLOT_KEY, "0")], SIX),
            resolve(no_env, &[row("global", SECOND_SLOT_KEY, "false")], SIX),
            resolve(env_of("off"), &[], SIX),
            resolve(env_of("1"), &zero, SIX),
        ];
        for sizing in cases {
            assert!(!sizing.warnings.is_empty());
            for line in printed(&sizing.warnings) {
                assert!(line.chars().count() <= 80, "{line:?}");
            }
        }
    }

    #[test]
    fn the_old_names_are_ignored() {
        let env = |n: &str| (n == "AMONT_HOST_CORES").then(|| "2".to_string());
        let rows = [row("global", "amont.hostCores", "3")];
        let s = resolve(env, &rows, SIX);
        assert_eq!(s.cores, SIX);
        assert!(s.warnings.is_empty());
    }

    #[test]
    fn detection_reports_how_it_found_the_cores() {
        assert_eq!(
            choose_cores(Some(6), 12),
            Resolved {
                value: 6,
                source: Source::Detected
            }
        );
        assert_eq!(
            choose_cores(None, 12),
            Resolved {
                value: 12,
                source: Source::LogicalFallback
            }
        );
        // An affinity limit of 4 on a 6-core host: the limit wins.
        assert_eq!(
            choose_cores(Some(6), 4),
            Resolved {
                value: 4,
                source: Source::LimitedByAffinity
            }
        );
    }

    /// Machine output gets stable tokens, never the display names.
    #[test]
    fn every_source_has_a_stable_token() {
        let all = [
            (Source::Env, "env"),
            (Source::Global, "global"),
            (Source::System, "system"),
            (Source::Detected, "detected"),
            (Source::LogicalFallback, "logical_fallback"),
            (Source::LimitedByAffinity, "limited_by_affinity"),
        ];
        for (source, token) in all {
            assert_eq!(source.token(), token);
            assert!(token.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
        }
    }

    #[test]
    fn rows_from_reads_no_match_as_no_rows_and_failure_as_none() {
        let out = b"global\tgreengate.hostCores 4\nsystem\tgreengate.hostSlots 2\n";
        assert_eq!(
            rows_from(Some(0), out),
            Some(vec![
                row("global", "greengate.hostcores", "4"),
                row("system", "greengate.hostslots", "2"),
            ])
        );
        assert_eq!(rows_from(Some(1), b""), Some(Vec::new()));
        assert_eq!(rows_from(Some(128), b""), None);
        assert_eq!(rows_from(None, b""), None);
    }

    #[test]
    fn cpuinfo_on_a_6_core_12_thread_host_gives_6() {
        // Twelve logical CPUs, two hyper-threads per core: core ids 0-5 twice.
        let mut text = String::new();
        for cpu in 0..12 {
            text.push_str(&format!(
                "processor\t: {cpu}\nphysical id\t: 0\ncore id\t\t: {}\n\n",
                cpu % 6
            ));
        }
        assert_eq!(physical_from_cpuinfo(&text), Some(6));
        // Two packages with the same core ids: the physical id tells them apart.
        let two = "physical id: 0\ncore id: 0\n\nphysical id: 1\ncore id: 0\n";
        assert_eq!(physical_from_cpuinfo(two), Some(2));
    }

    #[test]
    fn cpuinfo_without_core_fields_is_none() {
        assert_eq!(
            physical_from_cpuinfo("processor : 0\nBogoMIPS : 48\n"),
            None
        );
        assert_eq!(physical_from_cpuinfo(""), None);
    }

    #[test]
    fn sysfs_core_lists_count_distinct_cores() {
        // Siblings list the same pair: 6 cores with 2 threads each.
        let lists = [
            "0,6", "1,7", "2,8", "3,9", "4,10", "5,11", "0,6", "1,7", "2,8", "3,9", "4,10", "5,11",
        ];
        assert_eq!(physical_from_core_lists(lists), Some(6));
        assert_eq!(physical_from_core_lists(Vec::<&str>::new()), None);
    }
}
