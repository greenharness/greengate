//! The pushing agent's answer to a test-selection request:
//! `.greengate/test-selection.md`, never committed (ADR-0094, t04).
//!
//! Its first line binds it to one tree, `tree <full sha>`. An answer for
//! another tree is stale and never reused: the change it answered is not the
//! change being gated. The rest is one test id per line, or the single word
//! `none` for "the tool's selection is enough". The answer can only ADD
//! tests: nothing in it can remove one the selector picked.

/// What was found at the answer path, judged against the gated tree.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// No file.
    Missing,
    /// The path exists and could not be read as text (permissions, not UTF-8).
    Unreadable(String),
    /// The file names another tree (or no `tree` line at all).
    Stale { answered: Option<String> },
    /// The right tree, and neither an id nor `none`: half written.
    Empty,
    /// The right tree; `ids` may be empty only when `none` was written.
    Given { ids: Vec<String> },
}

/// Read `text` as an answer for `tree`.
pub fn parse(text: &str, tree: &str) -> Answer {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("").trim();
    let answered = first
        .strip_prefix("tree ")
        .map(|sha| sha.trim().trim_matches('`').to_string());
    if answered.as_deref() != Some(tree) {
        return Answer::Stale { answered };
    }
    let mut ids = Vec::new();
    let mut none = false;
    for raw in lines {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("<!--") {
            continue;
        }
        let line = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .unwrap_or(line)
            .trim()
            .trim_matches('`')
            .trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("none") {
            none = true;
            continue;
        }
        if !ids.iter().any(|i| i == line) {
            ids.push(line.to_string());
        }
    }
    if ids.is_empty() && !none {
        return Answer::Empty;
    }
    Answer::Given { ids }
}

/// Read the answer file at `path` for `tree`.
pub fn read(path: &std::path::Path, tree: &str) -> Answer {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text, tree),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Answer::Missing,
        // A permission error or a directory is not "no answer": say what it is.
        Err(e) => Answer::Unreadable(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn the_first_line_binds_the_tree() {
        let other = "tree ffffffffffffffffffffffffffffffffffffffff\nnone\n";
        assert_eq!(
            parse(other, T),
            Answer::Stale {
                answered: Some("ffffffffffffffffffffffffffffffffffffffff".into())
            }
        );
        // An id on line 1 is not a tree line: the whole answer is stale.
        assert_eq!(
            parse("greengate::it\n", T),
            Answer::Stale { answered: None }
        );
        // A tree line anywhere but first does not count either.
        assert_eq!(
            parse(&format!("\ntree {T}\nnone\n"), T),
            Answer::Stale { answered: None }
        );
    }

    #[test]
    fn ids_are_read_one_per_line_with_markdown_stripped() {
        let text = format!(
            "tree {T}\n# Extra tests\n\n- `greengate::it dispatchers::`\n* greengate-runtime\n<!-- a note -->\ngreengate::it dispatchers::\n"
        );
        assert_eq!(
            parse(&text, T),
            Answer::Given {
                ids: vec![
                    "greengate::it dispatchers::".to_string(),
                    "greengate-runtime".to_string()
                ]
            }
        );
    }

    #[test]
    fn none_is_the_explicit_empty_answer_and_nothing_is_half_written() {
        assert_eq!(
            parse(&format!("tree {T}\nnone\n"), T),
            Answer::Given { ids: vec![] }
        );
        assert_eq!(parse(&format!("tree {T}\n\n# Tests\n"), T), Answer::Empty);
        assert_eq!(
            parse(&format!("tree `{T}`\n- NONE\n"), T),
            Answer::Given { ids: vec![] }
        );
    }

    #[test]
    fn an_unreadable_answer_is_not_a_missing_one() {
        // A file that is present but not text: the same on every platform
        // (a directory reads differently on each).
        let path = std::env::temp_dir().join(format!("tsa-bad-{}.md", std::process::id()));
        std::fs::write(&path, [0xff_u8, 0xfe, 0xfd]).unwrap();
        let got = read(&path, T);
        let _ = std::fs::remove_file(&path); // test scratch: a leftover is harmless
        assert!(matches!(got, Answer::Unreadable(_)), "{got:?}");
    }

    #[test]
    fn a_missing_file_is_missing() {
        assert_eq!(
            read(std::path::Path::new("/nonexistent/greengate/answer.md"), T),
            Answer::Missing
        );
    }
}
