//! Shared CSS syntax helpers: cascade layer ordering (CSS Cascade 5), dotted `@layer` AST
//! recovery, and classification of spec-valid constructs that `tree-sitter-css` marks as errors.

mod content;
mod ident;
mod importance;
#[cfg(feature = "sheets")]
mod layers;
#[cfg(feature = "sheets")]
mod recovery;
mod string;
#[cfg(feature = "sheets")]
mod unclosed;
#[cfg(feature = "sheets")]
mod unread_declarations;

pub use content::{ContentQuoteUse, content_quote_use};
pub(crate) use content::{consume_content_function, consume_content_string};
pub(crate) use ident::consume_ident_token;
pub use ident::{
    consume_css_escape, is_css_ident, is_css_ident_char, is_css_ident_start,
    is_css_ident_with_escapes, is_escaped_dashed_ident, unescape_css,
};
#[cfg(feature = "sheets")]
pub(crate) use importance::declaration_keywords;
pub use importance::{
    INLINE_COMPOSITION_REASON, STYLE_OBJECT_IMPORTANT_REASON, split_declaration_importance,
};
#[cfg(feature = "sheets")]
pub use layers::{DottedLayer, LayerTree, is_layer_name, parse_dotted_layer_at};
#[cfg(feature = "sheets")]
pub use recovery::{has_structural_error, unrecoverable_errors};
pub(crate) use string::decode_string_token;
#[cfg(feature = "sheets")]
pub(crate) use string::{find_subslice, skip_string};
pub use string::{literal_content, strip_css_comments};
#[cfg(feature = "sheets")]
pub use unclosed::ends_inside_an_open_construct;
#[cfg(feature = "sheets")]
pub(crate) use unread_declarations::{unread_declarations, without_unread_declarations};

#[cfg(test)]
mod importance_tests {
    use super::split_declaration_importance;

    #[test]
    fn declaration_importance_uses_css_tokens() {
        assert_eq!(
            split_declaration_importance("red !important"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red! IMPORTANT"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red !/**/important"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red !\\69 mportant"),
            ("red", Some(true))
        );
        assert_eq!(
            split_declaration_importance("red !important solid"),
            ("red !important solid", Some(false))
        );
        assert_eq!(
            split_declaration_importance("red !important 0"),
            ("red !important 0", Some(false))
        );
        assert_eq!(split_declaration_importance("red"), ("red", Some(false)));
    }
}

#[cfg(test)]
mod content_quote_tests {
    use super::{ContentQuoteUse, content_quote_use};

    #[test]
    fn quote_keywords_are_detected_only_as_top_level_content_idents() {
        for (raw, expected) in [
            ("open-quote", ContentQuoteUse::Yes),
            ("'x' close-quote / 'alt'", ContentQuoteUse::Yes),
            (r"\6f pen-quote", ContentQuoteUse::Yes),
            ("'open-quote'", ContentQuoteUse::No),
            (r#""open-quote""#, ContentQuoteUse::No),
            ("counter(open-quote)", ContentQuoteUse::No),
            ("contents", ContentQuoteUse::No),
            ("none", ContentQuoteUse::No),
            ("var(--content)", ContentQuoteUse::Unknown),
            ("env(safe-area-inset-top)", ContentQuoteUse::Unknown),
            ("inherit", ContentQuoteUse::Unknown),
            ("unknown-keyword", ContentQuoteUse::Unknown),
        ] {
            assert_eq!(content_quote_use(raw), expected, "{raw}");
        }
    }
}

#[cfg(test)]
mod generated_string_tests {
    use super::literal_content;

    #[test]
    fn decodes_one_css_string_and_bounds_decoded_bytes() {
        for (raw, expected) in [
            (r#""\000041 B""#, "AB"),
            (r#""\110000""#, "\u{fffd}"),
            (r#"'\0' "#, "\u{fffd}"),
            (r#""가\"나""#, "가\"나"),
            (r#""\41 B""#, "A\u{a0}B"),
            ("' '", " "),
        ] {
            assert_eq!(literal_content(raw).as_deref(), Some(expected));
        }
        for raw in [
            "",
            "''",
            "'abc",
            "'a' 'b'",
            "var(--word)",
            "'a\nb'",
            "'a' / 'alt'",
            "'\\'",
        ] {
            assert!(literal_content(raw).is_none(), "{raw:?}");
        }
        assert!(literal_content(&format!("'{}'", "é".repeat(256))).is_some());
        assert!(literal_content(&format!("'{}'", "é".repeat(257))).is_none());
    }
}
