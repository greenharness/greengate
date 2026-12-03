//! The Rust selector: a changed path to nextest filters, by module path
//! (decisions programme project-modes, t02).
//!
//! A changed `src/a/b.rs` selects its crate's unit tests under `a::b::`.
//! Integration tests under `tests/` are never reached from a `src/` change:
//! when one could reach it, the change is cannot-map and the agent is asked.
//! Root build files force the full suite. A per-test coverage map was
//! rejected in t02 (weeks to build, a store to keep warm).

use super::{Pick, Selection, Unmapped};

/// One workspace member, as `cargo metadata` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    /// The member's directory relative to the repository root, `""` for a
    /// package at the root. Never ends with `/`.
    pub dir: String,
    /// It builds a proc-macro: a change to it reaches every user at compile
    /// time, so it forces the full suite.
    pub proc_macro: bool,
    /// Its integration test binaries (`test` targets), by target name.
    pub test_targets: Vec<String>,
    /// The workspace members it depends on by path.
    pub deps: Vec<String>,
}

/// The workspace, as the selector needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    /// The workspace root relative to the repository root, `""` when they
    /// are the same directory. Never ends with `/`.
    pub prefix: String,
    pub members: Vec<Member>,
}

/// Read `cargo metadata --no-deps --format-version 1` output. `repo_root` is
/// the repository root the changed paths are relative to. `None` when the
/// document is not what cargo writes.
pub fn workspace_from_metadata(json: &str, repo_root: &std::path::Path) -> Option<Workspace> {
    let doc = crate::json_read::parse(json)?;
    let root = std::path::PathBuf::from(doc.get("workspace_root")?.as_str()?);
    let rel = |p: &std::path::Path| -> Option<String> {
        let canon_repo = repo_root.canonicalize().ok()?;
        let canon = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let r = canon.strip_prefix(&canon_repo).ok()?;
        Some(r.to_string_lossy().replace('\\', "/"))
    };
    let prefix = rel(&root)?;
    let names: Vec<String> = doc
        .get("packages")?
        .items()
        .iter()
        .filter_map(|p| p.get("name")?.as_str().map(str::to_string))
        .collect();
    let mut members = Vec::new();
    for p in doc.get("packages")?.items() {
        let name = p.get("name")?.as_str()?.to_string();
        let manifest = std::path::PathBuf::from(p.get("manifest_path")?.as_str()?);
        let dir = rel(manifest.parent()?)?;
        let mut proc_macro = false;
        let mut test_targets = Vec::new();
        for t in p.get("targets").map(|t| t.items()).unwrap_or(&[]) {
            let kinds: Vec<&str> = t
                .get("kind")
                .map(|k| k.items())
                .unwrap_or(&[])
                .iter()
                .filter_map(|k| k.as_str())
                .collect();
            if kinds.contains(&"proc-macro") {
                proc_macro = true;
            }
            if kinds.contains(&"test") {
                if let Some(n) = t.get("name").and_then(|n| n.as_str()) {
                    test_targets.push(n.to_string());
                }
            }
        }
        let mut deps = Vec::new();
        for d in p.get("dependencies").map(|d| d.items()).unwrap_or(&[]) {
            let Some(dep) = d.get("name").and_then(|n| n.as_str()) else {
                continue;
            };
            if d.get("path").is_some()
                && names.iter().any(|n| n == dep)
                && !deps.iter().any(|x| x == dep)
            {
                deps.push(dep.to_string());
            }
        }
        members.push(Member {
            name,
            dir,
            proc_macro,
            test_targets,
            deps,
        });
    }
    Some(Workspace { prefix, members })
}

/// `path` relative to `dir`, when it is inside it (`dir` empty: always).
fn inside<'a>(dir: &str, path: &'a str) -> Option<&'a str> {
    if dir.is_empty() {
        return Some(path);
    }
    path.strip_prefix(dir)?.strip_prefix('/')
}

/// Root files that change how every crate builds.
fn root_build_file(rel: &str) -> bool {
    matches!(
        rel,
        "Cargo.lock"
            | "Cargo.toml"
            | "rust-toolchain"
            | "rust-toolchain.toml"
            | ".cargo/config"
            | ".cargo/config.toml"
    )
}

impl Workspace {
    fn member(&self, name: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.name == name)
    }

    /// The member that owns `path`: the longest directory containing it.
    fn owner(&self, path: &str) -> Option<(&Member, String)> {
        self.members
            .iter()
            .filter_map(|m| inside(&m.dir, path).map(|rest| (m, rest.to_string())))
            .max_by_key(|(m, _)| m.dir.len())
    }

    /// The members with integration tests that `name`'s code may reach:
    /// itself, and every member that depends on it, transitively.
    fn reached_by_integration_tests(&self, name: &str) -> Vec<&Member> {
        let mut reach: Vec<&str> = vec![name];
        loop {
            let before = reach.len();
            for m in &self.members {
                if !reach.contains(&m.name.as_str())
                    && m.deps.iter().any(|d| reach.contains(&d.as_str()))
                {
                    reach.push(&m.name);
                }
            }
            if reach.len() == before {
                break;
            }
        }
        reach
            .iter()
            .filter_map(|n| self.member(n))
            .filter(|m| !m.test_targets.is_empty())
            .collect()
    }
}

/// `src/a/b.rs` → `Some("a::b")`; `src/lib.rs`, `src/main.rs` and
/// `src/bin/**` → `Some("")` (the whole crate's unit tests); a path that
/// is not a Rust module under `src/` → `None`.
fn module_path(in_member: &str) -> Option<String> {
    let rest = in_member.strip_prefix("src/")?;
    let stem = rest.strip_suffix(".rs")?;
    if stem == "lib" || stem == "main" || stem.starts_with("bin/") {
        return Some(String::new());
    }
    let stem = stem.strip_suffix("/mod").unwrap_or(stem);
    if stem.is_empty()
        || !stem.split('/').all(|seg| {
            !seg.is_empty() && seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    {
        return None;
    }
    Some(stem.replace('/', "::"))
}

/// The selection for `changed` (repository-relative paths).
pub fn select(ws: &Workspace, changed: &[String]) -> Selection {
    let mut sel = Selection::default();
    for path in changed {
        let Some(rel) = inside(&ws.prefix, path) else {
            if !path.ends_with(".md") {
                sel.unmapped.push(Unmapped {
                    path: path.clone(),
                    why: "outside the Cargo workspace".into(),
                });
            }
            continue;
        };
        if root_build_file(rel) {
            sel.force_full(format!("{path} changed"));
            continue;
        }
        if rel.rsplit('/').next() == Some("build.rs") {
            sel.force_full(format!("{path} is a build script"));
            continue;
        }
        let Some((member, in_member)) = ws.owner(rel) else {
            // Documentation outside every crate cannot change a test; a
            // `.md` inside one may be `include_str!`-ed, so it is judged below.
            if path.ends_with(".md") {
                continue;
            }
            sel.unmapped.push(Unmapped {
                path: path.clone(),
                why: "outside every crate".into(),
            });
            continue;
        };
        let pkg = &member.name;
        if member.proc_macro {
            sel.force_full(format!("{path} is in proc-macro crate {pkg}"));
            continue;
        }
        if in_member == "Cargo.toml" {
            sel.force_full(format!("{path} changed"));
            continue;
        }
        if let Some(test_path) = in_member.strip_prefix("tests/") {
            // A test file selects its own binary: `tests/x.rs` is binary `x`,
            // `tests/x/**` is binary `x` when it has `tests/x/main.rs`. A
            // helper several binaries share selects them all.
            let target = test_path
                .split_once('/')
                .map(|(dir, _)| dir.to_string())
                .unwrap_or_else(|| test_path.trim_end_matches(".rs").to_string());
            if member.test_targets.contains(&target) {
                sel.pick(Pick {
                    label: format!("{pkg}: test binary {target}"),
                    expr: format!("binary_id(={pkg}::{target})"),
                });
            } else {
                sel.pick(Pick {
                    label: format!("{pkg}: every test binary"),
                    expr: format!("package(={pkg}) and kind(test)"),
                });
            }
            continue;
        }
        match module_path(&in_member) {
            Some(module) => {
                sel.pick(if module.is_empty() {
                    Pick {
                        label: format!("{pkg}: all unit tests"),
                        expr: format!("package(={pkg}) and (kind(lib) or kind(bin))"),
                    }
                } else {
                    Pick {
                        label: format!("{pkg}: unit tests under {module}::"),
                        expr: format!(
                            "package(={pkg}) and (kind(lib) or kind(bin)) and test(/^{module}::/)"
                        ),
                    }
                });
                let reachers = ws.reached_by_integration_tests(pkg);
                if !reachers.is_empty() {
                    let dirs: Vec<String> = reachers
                        .iter()
                        .map(|m| {
                            if m.dir.is_empty() {
                                "tests".to_string()
                            } else {
                                format!("{}/tests", m.dir)
                            }
                        })
                        .collect();
                    sel.unmapped.push(Unmapped {
                        path: path.clone(),
                        why: format!("integration tests in {} may reach it", dirs.join(", ")),
                    });
                }
            }
            None => sel.unmapped.push(Unmapped {
                path: path.clone(),
                why: format!("inside {pkg} but not a Rust module under src/ or tests/"),
            }),
        }
    }
    sel
}

/// Whether `id` is shaped like an id `cargo nextest list` prints, so it can
/// be put in a filter without escaping: a binary id (`greengate::it`,
/// `greengate::bin/greengate`), then optionally a test name or a module
/// prefix ending in `::`.
pub fn id_is_well_formed(id: &str) -> bool {
    let (binary, test) = match id.split_once(' ') {
        Some((b, t)) => (b, Some(t.trim())),
        None => (id, None),
    };
    let binary_ok = !binary.is_empty()
        && binary
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '/'));
    let test_ok = test.map_or(true, |t| {
        !t.is_empty()
            && t.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':'))
    });
    binary_ok && test_ok
}

/// Which of `ids` match no line of `listed` (`cargo nextest list
/// --message-format oneline`: `<binary-id> <test name>` per line). An id
/// that is not well formed is unknown too.
pub fn unknown_ids<'a>(ids: &'a [String], listed: &str) -> Vec<&'a str> {
    let tests: Vec<(&str, &str)> = listed
        .lines()
        .filter_map(|l| l.trim().split_once(' '))
        .collect();
    ids.iter()
        .filter(|id| {
            if !id_is_well_formed(id) {
                return true;
            }
            !tests.iter().any(|(b, t)| matches_id(id, b, t))
        })
        .map(String::as_str)
        .collect()
}

fn matches_id(id: &str, binary: &str, test: &str) -> bool {
    match id.split_once(' ') {
        None => binary == id,
        Some((b, t)) => {
            let t = t.trim();
            b == binary
                && if t.ends_with("::") {
                    test.starts_with(t)
                } else {
                    test == t
                }
        }
    }
}

/// The filter for one answered id. Only called on a well-formed id, whose
/// characters need no escaping inside a nextest matcher.
pub fn id_filter(id: &str) -> String {
    match id.split_once(' ') {
        None => format!("binary_id(={id})"),
        Some((b, t)) => {
            let t = t.trim();
            if t.ends_with("::") {
                format!("(binary_id(={b}) and test(/^{t}/))")
            } else {
                format!("(binary_id(={b}) and test(={t}))")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// amont's own shape: a bin with integration tests over a runtime lib,
    /// which two leaf libs serve.
    fn amont() -> Workspace {
        let m = |name: &str, dir: &str, tests: &[&str], deps: &[&str]| Member {
            name: name.into(),
            dir: dir.into(),
            proc_macro: false,
            test_targets: tests.iter().map(|s| s.to_string()).collect(),
            deps: deps.iter().map(|s| s.to_string()).collect(),
        };
        Workspace {
            prefix: String::new(),
            members: vec![
                m(
                    "greengate",
                    "crates/greengate",
                    &["it"],
                    &["greengate-runtime"],
                ),
                m(
                    "greengate-runtime",
                    "crates/greengate-runtime",
                    &[],
                    &["greenharness-quiet"],
                ),
                m("greenharness-quiet", "crates/greenharness-quiet", &[], &[]),
                m("standalone", "crates/standalone", &[], &[]),
            ],
        }
    }

    fn sel(paths: &[&str]) -> Selection {
        select(
            &amont(),
            &paths.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    }

    #[test]
    fn a_module_file_selects_its_unit_tests_by_module_path() {
        for (file, module) in [
            ("crates/standalone/src/a/b.rs", "a::b"),
            ("crates/standalone/src/a/b/mod.rs", "a::b"),
            ("crates/standalone/src/a.rs", "a"),
        ] {
            let s = sel(&[file]);
            assert_eq!(s.full, None);
            assert!(s.unmapped.is_empty(), "{file}: {:?}", s.unmapped);
            assert_eq!(
                s.picks[0].expr,
                format!(
                    "package(=standalone) and (kind(lib) or kind(bin)) and test(/^{module}::/)"
                )
            );
        }
    }

    #[test]
    fn a_crate_root_selects_every_unit_test_of_the_crate() {
        for file in [
            "crates/standalone/src/lib.rs",
            "crates/standalone/src/main.rs",
            "crates/standalone/src/bin/tool.rs",
        ] {
            let s = sel(&[file]);
            assert_eq!(
                s.picks[0].expr, "package(=standalone) and (kind(lib) or kind(bin))",
                "{file}"
            );
        }
    }

    #[test]
    fn root_build_files_force_the_full_suite() {
        for file in [
            "Cargo.lock",
            "Cargo.toml",
            "rust-toolchain.toml",
            ".cargo/config.toml",
            "crates/standalone/build.rs",
            "crates/standalone/Cargo.toml",
        ] {
            assert!(sel(&[file]).full.is_some(), "{file}");
        }
    }

    #[test]
    fn a_proc_macro_crate_forces_the_full_suite() {
        let mut ws = amont();
        ws.members[3].proc_macro = true;
        let s = select(&ws, &["crates/standalone/src/lib.rs".to_string()]);
        assert!(s.full.is_some());
    }

    #[test]
    fn a_change_integration_tests_may_reach_asks_back() {
        // The leaf: greengate's tests/it reaches it through runtime.
        let s = sel(&["crates/greenharness-quiet/src/lib.rs"]);
        assert_eq!(s.unmapped.len(), 1);
        assert_eq!(
            s.unmapped[0].why,
            "integration tests in crates/greengate/tests may reach it"
        );
        // Its unit tests are still selected: the answer only adds.
        assert_eq!(s.picks.len(), 1);
        // A crate no integration test reaches maps without asking.
        assert!(sel(&["crates/standalone/src/x.rs"]).unmapped.is_empty());
    }

    #[test]
    fn a_test_file_selects_its_own_binary() {
        let s = sel(&["crates/greengate/tests/it/dispatchers.rs"]);
        assert!(s.unmapped.is_empty());
        assert_eq!(s.picks[0].expr, "binary_id(=greengate::it)");
        let s = sel(&["crates/greengate/tests/common/mod.rs"]);
        assert_eq!(s.picks[0].expr, "package(=greengate) and kind(test)");
    }

    #[test]
    fn other_files_are_cannot_map_and_markdown_is_ignored_outside_every_crate() {
        let s = sel(&[
            "crates/standalone/templates/x.txt",
            "crates/standalone/src/data.json",
            "scripts/x.sh",
            "README.md",
            "crates/standalone/src/README.md",
        ]);
        let paths: Vec<&str> = s.unmapped.iter().map(|u| u.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "crates/standalone/templates/x.txt",
                "crates/standalone/src/data.json",
                "scripts/x.sh",
                // Inside a crate a `.md` may be `include_str!`-ed.
                "crates/standalone/src/README.md",
            ]
        );
        assert!(s.picks.is_empty());
    }

    #[test]
    fn answered_ids_match_only_listed_tests() {
        let listed = "greengate::it dispatchers::pre_commit_runs\n\
                      greengate::it audit::x\n\
                      greengate-runtime dispatch::tests::y\n";
        let ids: Vec<String> = [
            "greengate::it",
            "greengate::it dispatchers::",
            "greengate-runtime dispatch::tests::y",
            "greengate::it dispatchers::nope",
            "greengate::other",
            "greengate::it x) or all()",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            unknown_ids(&ids, listed),
            [
                "greengate::it dispatchers::nope",
                "greengate::other",
                "greengate::it x) or all()"
            ]
        );
        assert_eq!(id_filter("greengate::it"), "binary_id(=greengate::it)");
        assert_eq!(
            id_filter("greengate::it dispatchers::"),
            "(binary_id(=greengate::it) and test(/^dispatchers::/))"
        );
    }

    #[test]
    fn metadata_is_read_as_cargo_writes_it() {
        let dir = std::env::temp_dir().join(format!("ts-meta-{}", std::process::id()));
        let a_dir = dir.join("crates").join("a");
        let b_dir = dir.join("crates").join("b");
        std::fs::create_dir_all(&a_dir).unwrap();
        std::fs::create_dir_all(&b_dir).unwrap();
        let root = dir.canonicalize().unwrap();
        // Every path is built with `join`, never with a `/` on a Windows
        // verbatim path, and escaped for the JSON string it sits in.
        let escaped = |p: &std::path::Path| p.display().to_string().replace('\\', "\\\\");
        let a_manifest = escaped(&a_dir.join("Cargo.toml"));
        let b_manifest = escaped(&b_dir.join("Cargo.toml"));
        let json = format!(
            r#"{{"workspace_root":"{root}","packages":[{{"name":"a","manifest_path":"{a_manifest}","targets":[{{"kind":["lib"],"name":"a"}},{{"kind":["test"],"name":"it"}}],"dependencies":[{{"name":"b","path":"{b_dir}"}},{{"name":"serde"}}]}},{{"name":"b","manifest_path":"{b_manifest}","targets":[{{"kind":["proc-macro"],"name":"b"}}],"dependencies":[]}}]}}"#,
            root = escaped(&root),
            b_dir = escaped(&b_dir),
        );
        let ws = workspace_from_metadata(&json, &root).expect("parsed");
        assert_eq!(ws.prefix, "");
        assert_eq!(ws.members[0].dir, "crates/a");
        assert_eq!(ws.members[0].test_targets, ["it"]);
        assert_eq!(ws.members[0].deps, ["b"]);
        assert!(ws.members[1].proc_macro);
        let _ = std::fs::remove_dir_all(&dir); // test scratch: a leftover is harmless
    }
}
