//! Owns adding a diagnostic only once.

use dui_core::source_model as m;

pub(crate) fn push_unique_diagnostics(
    target: &mut Vec<m::Diagnostic>,
    incoming: Vec<m::Diagnostic>,
) {
    for diagnostic in incoming {
        let duplicate = target.iter().any(|existing| {
            existing == &diagnostic
                || (existing.code == diagnostic.code
                    && existing.code == "unrepresentable-mutation"
                    && existing.location.is_some()
                    && existing.location == diagnostic.location)
        });
        if !duplicate {
            target.push(diagnostic);
        }
    }
}
