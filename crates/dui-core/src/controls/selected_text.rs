//! The highlight of selected text in a part: `selection` of a look table holds what CSS
//! `::selection` would.

use super::{
    draw::Scene,
    table::Part,
    value::{Style, apply},
};
use crate::source_model::{Condition, Highlight, StyleDeclaration};

impl Scene<'_> {
    /// The declarations of the part that hold for its selected text alone. `holds` answers the
    /// conditions of the part.
    pub(super) fn selected_text(
        &self,
        part: &Part,
        holds: impl Fn(&[String]) -> Result<bool, String>,
    ) -> Result<Vec<StyleDeclaration>, String> {
        let mut style = Style::new();
        apply(&mut style, &part.selection, self)?;
        for when in &part.when {
            if !when.selection.is_empty() && holds(&when.conditions)? {
                apply(&mut style, &when.selection, self)?;
            }
        }
        if let Some(other) = style.keys().find(|name| !Highlight::styles(**name)) {
            return Err(format!("{other:?} does not style selected text"));
        }
        let mut declarations = self.declarations(style, part);
        for declaration in &mut declarations {
            declaration.when = Some(Condition {
                highlight: Some(Highlight::Selection),
                ..Condition::default()
            });
        }
        Ok(declarations)
    }
}
