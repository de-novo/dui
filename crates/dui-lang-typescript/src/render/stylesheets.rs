//! Applies compiled stylesheet rules to an element's classes.

use super::Context;
use crate::style;
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(super) fn mark_stylesheet_needs_build(&self, el: &mut m::Element) {
        if self.built.is_some() || !self.stylesheet_needs_build {
            return;
        }
        for declaration in &mut el.style {
            if declaration.from.syntax == m::StyleSyntax::Stylesheet
                && !declaration.from.location.file.ends_with(".module.css")
            {
                declaration.value = m::StyleValue::Unresolved {
                    text: declaration.from.text.clone(),
                    reason: crate::css_source::NEEDS_BUILD_REASON.into(),
                    refinement: None,
                };
                declaration.cascade = None;
            }
        }
    }

    pub(super) fn apply_sheet_classes(
        &mut self,
        open: Ast<'_>,
        el: &mut m::Element,
        classes: Option<&str>,
    ) {
        let sheets: Vec<&style::built::Sheet<'_>> = if let Some(sheet) = self.built {
            vec![sheet]
        } else {
            self.sources.iter().collect()
        };
        for sheet in sheets {
            sheet.apply_classes(
                self.file,
                open,
                el,
                classes,
                self.model.built_css_cascade.as_mut(),
            );
        }
        self.mark_stylesheet_needs_build(el);
    }

    pub(super) fn ensure_unresolved_class(
        &self,
        el: &mut m::Element,
        text: &str,
        location: m::Location,
    ) {
        if el
            .unresolved_style
            .iter()
            .any(|item| item.syntax == m::StyleSyntax::Class)
        {
            return;
        }
        let reason = if self.built.is_none() && self.stylesheet_needs_build {
            crate::css_source::NEEDS_BUILD_REASON
        } else {
            "Unsupported style syntax"
        };
        el.unresolved_style.push(m::UnresolvedStyle {
            css_property: None,
            syntax: m::StyleSyntax::Class,
            text: text.into(),
            reason: reason.into(),
            location,
        });
    }
}
