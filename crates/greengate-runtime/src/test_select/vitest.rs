//! The vitest selector: the changed files, handed to `vitest related`
//! (decisions programme project-modes, t02).
//!
//! vitest walks its module graph from the changed files to the test files
//! that import them. Its one trap: a file outside the graph gives an empty
//! selection, silently. That counts as cannot-map, never as "no tests
//! needed". Known gap: when two files change and only one is in the graph,
//! the run is not empty and the other is not detected.

use super::{Selection, Unmapped};

/// The extensions vitest can trace through its module graph.
const JS: &[&str] = &[
    ".js", ".jsx", ".ts", ".tsx", ".mts", ".cts", ".mjs", ".cjs", ".vue",
];

/// Files that change how every test runs.
fn forces_full(path: &str) -> bool {
    let base = path.rsplit('/').next().unwrap_or(path);
    matches!(
        base,
        "package.json" | "package-lock.json" | "pnpm-lock.yaml" | "yarn.lock"
    ) || base.starts_with("vitest.config.")
        || base.starts_with("vite.config.")
        || base.starts_with("vitest.workspace.")
        || (base.starts_with("tsconfig") && base.ends_with(".json"))
}

/// What the changed paths ask of vitest. The picks are the files to hand
/// to `vitest related`; whether they select anything is known only once
/// it has run (see [`ran_nothing`]).
pub fn select(changed: &[String]) -> Selection {
    let mut sel = Selection::default();
    for path in changed {
        if forces_full(path) {
            sel.force_full(format!("{path} changed"));
        } else if JS.iter().any(|e| path.ends_with(e)) {
            sel.pick(super::Pick {
                label: path.clone(),
                expr: path.clone(),
            });
        } else if !path.ends_with(".md") {
            sel.unmapped.push(Unmapped {
                path: path.clone(),
                why: "not a module vitest can trace".into(),
            });
        }
    }
    sel
}

/// The test files a `vitest --reporter=json` report says ran, or `None`
/// when it is not such a report.
pub fn files_run(report: &str) -> Option<usize> {
    let doc = crate::json_read::parse(report)?;
    Some(doc.get("testResults")?.items().len())
}

/// The silent empty selection: changed modules were handed over, and no
/// test file ran.
pub fn ran_nothing(picks: usize, files_run: usize) -> bool {
    picks > 0 && files_run == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(paths: &[&str]) -> Selection {
        select(&paths.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn modules_are_handed_over_and_configuration_forces_the_full_suite() {
        let s = sel(&["app/a.ts", "app/b.test.tsx", "README.md"]);
        assert_eq!(s.full, None);
        assert_eq!(s.picks.len(), 2);
        assert!(s.unmapped.is_empty());
        for f in [
            "package.json",
            "pnpm-lock.yaml",
            "vitest.config.ts",
            "tsconfig.app.json",
        ] {
            assert!(sel(&[f]).full.is_some(), "{f}");
        }
        assert_eq!(sel(&["app/style.css"]).unmapped.len(), 1);
    }

    #[test]
    fn an_empty_run_is_cannot_map_never_nothing_to_test() {
        assert!(ran_nothing(1, 0));
        assert!(!ran_nothing(1, 3));
        assert!(!ran_nothing(0, 0));
        assert_eq!(
            files_run(r#"{"numTotalTests":0,"testResults":[]}"#),
            Some(0)
        );
        assert_eq!(
            files_run(r#"{"testResults":[{"name":"a"},{"name":"b"}]}"#),
            Some(2)
        );
        assert_eq!(files_run("not json"), None);
    }
}
