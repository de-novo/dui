//! Collapses white space as the `white-space` value asks.

// A non-breaking space is a glyph within a word, including at a run
// boundary. It cannot be collapsed or turned into a soft wrap opportunity.
pub(in crate::engine) fn wrapping_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\n' | '\x0c')
}

pub(in crate::engine) fn collapse_white_space(text: &str, white_space: &str) -> String {
    match white_space {
        "pre" | "pre-wrap" | "break-spaces" => text.to_owned(),
        "pre-line" => {
            let mut out = String::new();
            let mut pending_space = false;
            for ch in text.chars() {
                if ch == '\n' || ch == '\r' {
                    out.push(ch);
                    pending_space = false;
                } else if wrapping_space(ch) {
                    pending_space = !out.is_empty();
                } else {
                    if pending_space {
                        out.push(' ');
                        pending_space = false;
                    }
                    out.push(ch);
                }
            }
            out
        }
        _ => text
            .split(wrapping_space)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
    }
}

pub(in crate::engine) fn collapse_leaf_white_space(
    text: &str,
    white_space: &str,
    preserve_boundary: bool,
) -> String {
    let collapsed = collapse_white_space(text, white_space);
    if !preserve_boundary
        || matches!(
            white_space,
            "pre" | "pre-wrap" | "pre-line" | "break-spaces"
        )
    {
        return collapsed;
    }
    let mut out = collapsed;
    let literal_space_boundaries = !text.chars().any(|ch| matches!(ch, '\n' | '\r' | '\t'));
    if literal_space_boundaries && text.starts_with(' ') && !out.starts_with(' ') {
        out.insert(0, ' ');
    }
    if literal_space_boundaries && text.ends_with(' ') && !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{collapse_leaf_white_space, collapse_white_space};

    #[test]
    fn normal_white_space_collapses_markup_formatting() {
        assert_eq!(
            collapse_white_space("\n            2D Screen Map\n          ", "normal"),
            "2D Screen Map"
        );
        assert_eq!(collapse_white_space("a  b\n c", "normal"), "a b c");
        assert_eq!(
            collapse_white_space("a\u{3000}\u{2009}b", "normal"),
            "a\u{3000}\u{2009}b"
        );
        assert_eq!(collapse_white_space("a  b\n c", "pre"), "a  b\n c");
    }

    #[test]
    fn inline_leaf_measurement_preserves_boundary_spaces() {
        assert_eq!(collapse_leaf_white_space(" · ", "normal", true), " · ");
        assert_eq!(
            collapse_leaf_white_space("  a  b  ", "normal", true),
            " a b "
        );
        assert_eq!(collapse_leaf_white_space(" · ", "normal", false), "·");
        assert_eq!(collapse_leaf_white_space("\n  a  \n", "normal", true), "a");
    }
}
