//! The characters a display guard escapes besides the controls (f38, f41).
//!
//! It lives in this crate, which has no dependencies, so that greengate's
//! guards (`ui::printable`, `ui::sanitize`) and this crate's own marker hint
//! share one table: greengate-runtime already depends on this crate, and
//! this crate may depend on nothing.

/// A character that shows nothing itself but can reorder or hide text: the
/// soft hyphen, the Arabic letter mark, the zero-width and bidirectional
/// marks (ZWJ and ZWNJ included), the line and paragraph separators, the
/// invisible operators and the deprecated format characters, the BOM and the
/// tag block.
///
/// The table greengate's and the slots crate's display guards share: each
/// guard escapes these and the control characters ([`char::is_control`]),
/// in its own format.
pub fn is_invisible_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

#[cfg(test)]
mod tests {
    use super::is_invisible_format;

    /// Both ends of each range are in; the code point on each side is out,
    /// so a range typed one too wide or too narrow fails here.
    #[test]
    fn each_range_holds_its_ends_and_nothing_beside_them() {
        let ranges = [
            ('\u{00AD}', '\u{00AD}'),
            ('\u{061C}', '\u{061C}'),
            ('\u{200B}', '\u{200F}'),
            ('\u{2028}', '\u{202E}'),
            ('\u{2060}', '\u{2064}'),
            ('\u{2066}', '\u{206F}'),
            ('\u{FEFF}', '\u{FEFF}'),
            ('\u{E0000}', '\u{E007F}'),
        ];
        for (first, last) in ranges {
            assert!(is_invisible_format(first), "{first:?}");
            assert!(is_invisible_format(last), "{last:?}");
        }
        for outside in [
            '\u{00AC}',
            '\u{00AE}',
            '\u{061B}',
            '\u{061D}',
            '\u{200A}',
            '\u{2010}',
            '\u{2027}',
            '\u{202F}',
            '\u{205F}',
            '\u{2065}',
            '\u{2070}',
            '\u{FEFE}',
            '\u{FF00}',
            '\u{DFFFF}',
            '\u{E0080}',
            'é',
            '✓',
            'a',
        ] {
            assert!(!is_invisible_format(outside), "{outside:?}");
        }
    }
}
