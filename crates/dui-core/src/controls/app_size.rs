//! The sizes an app gives a control. A look's minimum width or height is the control's own
//! default: a container that fixes that side wins over it. Compose applies its minimums with
//! `defaultMinSize`, which yields to fixed constraints, and Flutter's tight constraints and an
//! AppKit or UIKit frame do the same. A size that fits the content fixes nothing.

use crate::source_model::{StyleDeclaration, StyleProperty as P, StyleValue as V};

/// Drops the look's minimum on each side that the app's own declarations fix.
pub(super) fn yield_minimums(look: &mut Vec<StyleDeclaration>, app: &[StyleDeclaration]) {
    let fixes = |side: P| {
        app.iter().any(|declaration| {
            declaration.property == side
                && !matches!(&declaration.value, V::Keyword { value } if value == "fit")
        })
    };
    let (width, height) = (fixes(P::Width), fixes(P::Height));
    look.retain(|declaration| {
        !(declaration.property == P::MinWidth && width
            || declaration.property == P::MinHeight && height)
    });
}
