//! Diagnostics for declarations a browser drops while parsing.

use crate::source::Stylesheet;
use dui_core::source_model as m;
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

pub(super) fn parse_drop_diagnostic<S: Stylesheet + ?Sized>(
    file: &S,
    declaration: Ast<'_>,
    css_property: &str,
    value: &str,
) -> m::Diagnostic {
    invalid_css_declaration_diagnostic(css_property, value, file.loc(declaration))
}
