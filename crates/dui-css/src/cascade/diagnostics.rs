//! Diagnostics for declarations a browser drops while parsing.

use crate::source::{Stylesheet, with_plain_tokens};
use crate::syntax::unread_declarations;
use dui_core::source_model as m;
use std::ops::Range;
use tree_sitter::Node as Ast;

/// Diagnostic code for a declaration dropped at parse time because its value is proven
/// invalid (CSS Values 4: invalid at parse time, the entire declaration is dropped).
pub const INVALID_CSS_DECLARATION_CODE: &str = "invalid-css-declaration";

/// The parse-time drop is correct per CSS Values 4, but it is never silent: the
/// diagnostic records exactly which declaration was dropped and why, so extraction can
/// carry the evidence into the expansion output. The position travels inside the
/// message rather than the structured location because the sheet — a built artifact
/// or a virtual combined document sheet — is generally not a file of the model, and
/// the schema requires every diagnostic location to name one.
pub fn invalid_css_declaration_diagnostic(
    css_property: &str,
    value: &str,
    location: m::Location,
) -> m::Diagnostic {
    m::Diagnostic {
        code: INVALID_CSS_DECLARATION_CODE.into(),
        message: format!(
            "{}:{}:{}: {css_property}: {value} is invalid at parse time; the declaration is dropped",
            location.file, location.line, location.column
        ),
        location: None,
    }
}

/// One diagnostic for each text a browser drops from a block because it is no declaration.
pub(super) fn unread_declaration_diagnostics<S: Stylesheet + ?Sized>(
    file: &S,
) -> Vec<m::Diagnostic> {
    let unread = unread_declarations(&with_plain_tokens(file.src()));
    let diagnostic = |range: Range<usize>| {
        let text = file.src()[range.clone()].to_owned();
        let location = file.loc_of(range);
        m::Diagnostic {
            code: INVALID_CSS_DECLARATION_CODE.into(),
            message: format!(
                "{}:{}:{}: {text} is no declaration; a browser drops it",
                location.file, location.line, location.column
            ),
            location: None,
        }
    };
    unread.into_iter().map(diagnostic).collect()
}

pub(super) fn parse_drop_diagnostic<S: Stylesheet + ?Sized>(
    file: &S,
    declaration: Ast<'_>,
    css_property: &str,
    value: &str,
) -> m::Diagnostic {
    invalid_css_declaration_diagnostic(css_property, value, file.loc(declaration))
}
