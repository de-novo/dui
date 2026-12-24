//! Inherited values the user-agent stylesheet may reset.

use dui_core::source_model as sm;

pub(in crate::cascade) fn user_agent_inherited_uncertainty(
    tag: &str,
    property: sm::StyleProperty,
) -> bool {
    use sm::StyleProperty as P;
    match property {
        P::FontFamily => matches!(
            tag,
            "button"
                | "code"
                | "input"
                | "kbd"
                | "listing"
                | "plaintext"
                | "pre"
                | "samp"
                | "select"
                | "textarea"
                | "tt"
                | "xmp"
        ),
        P::FontWeight => matches!(
            tag,
            "b" | "button"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "input"
                | "optgroup"
                | "select"
                | "strong"
                | "textarea"
                | "th"
        ),
        P::FontStyle => matches!(
            tag,
            "address"
                | "button"
                | "cite"
                | "dfn"
                | "em"
                | "i"
                | "input"
                | "select"
                | "textarea"
                | "var"
        ),
        P::FontSize => matches!(
            tag,
            "big"
                | "button"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "input"
                | "select"
                | "small"
                | "sub"
                | "sup"
                | "textarea"
        ),
        P::Color => matches!(
            tag,
            "a" | "button"
                | "dialog"
                | "hr"
                | "input"
                | "mark"
                | "select"
                | "textarea"
                | crate::cascade::selection_box::PLACEHOLDER_TAG
        ),
        P::LineHeight => matches!(
            tag,
            "button" | "input" | "optgroup" | "option" | "select" | "sub" | "sup" | "textarea"
        ),
        P::LetterSpacing | P::WordSpacing => {
            matches!(tag, "button" | "input" | "select" | "textarea")
        }
        P::TextTransform => matches!(tag, "button" | "input" | "select" | "textarea"),
        P::TextIndent => matches!(tag, "button" | "input" | "select" | "table" | "textarea"),
        P::WhiteSpace => matches!(
            tag,
            "listing"
                | "nobr"
                | "optgroup"
                | "option"
                | "plaintext"
                | "pre"
                | "select"
                | "text"
                | "textarea"
                | "xmp"
        ),
        P::OverflowWrap => tag == "textarea",
        P::TextAlign => matches!(
            tag,
            "button" | "caption" | "center" | "input" | "marquee" | "select" | "textarea" | "th"
        ),
        P::BorderSpacing => tag == "table",
        P::ListStyleType => matches!(tag, "ol" | "summary"),
        P::ListStylePosition => tag == "summary",
        _ => false,
    }
}
