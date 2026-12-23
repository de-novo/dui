//! Checks style declarations and the conditions they depend on.

use super::accepts::{accepts, accepts_refinement};
use super::check::Check;
use super::scope::Scope;
use crate::source_model::declaration::{BuiltCssCascadeReference, StyleSyntax};
use crate::source_model::property::StyleProperty;
use crate::source_model::tree::{Condition, StyleDeclaration};
use crate::source_model::value::StyleValue;
use std::collections::BTreeSet;

impl<'a> Check<'a> {
    pub(super) fn declaration(
        &mut self,
        pointer: &str,
        declaration: &'a StyleDeclaration,
        scope: &Scope<'a>,
    ) {
        let value_pointer = format!("{pointer}/value");
        self.style_value(&value_pointer, &declaration.value);
        let checked = match &declaration.value {
            StyleValue::Token { token, resolved } => {
                if !self.tokens.contains_key(token.as_str()) {
                    self.error(
                        format!("{value_pointer}/token"),
                        format!("unknown token {token:?}"),
                    );
                }
                resolved
                    .as_deref()
                    .map(|value| (format!("{value_pointer}/resolved"), value))
            }
            other @ (StyleValue::Length { .. }
            | StyleValue::Clamp { .. }
            | StyleValue::LengthExpression { .. }
            | StyleValue::TextShadows { .. }
            | StyleValue::BorderSpacing { .. }
            | StyleValue::Color { .. }
            | StyleValue::Number { .. }
            | StyleValue::Keyword { .. }
            | StyleValue::Tracks { .. }
            | StyleValue::GridAreas { .. }
            | StyleValue::GridLine { .. }
            | StyleValue::Transforms { .. }
            | StyleValue::FillLayers { .. }
            | StyleValue::Filters { .. }
            | StyleValue::Image { .. }
            | StyleValue::ClipShape { .. }
            | StyleValue::ScrollbarColor { .. }
            | StyleValue::FontFeatures { .. }
            | StyleValue::FontVariationAxes { .. }
            | StyleValue::DashPattern { .. }
            | StyleValue::NineSlice { .. }
            | StyleValue::ImageSlice { .. }
            | StyleValue::Reflection { .. }
            | StyleValue::Position { .. }
            | StyleValue::Unresolved { .. }) => Some((value_pointer.clone(), other)),
        };
        if let Some((pointer, value)) = checked
            && !accepts(declaration.property, value)
        {
            self.error(
                pointer,
                format!("not a value for {:?}", declaration.property),
            );
        }
        if let StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } = &declaration.value
            && !accepts_refinement(declaration.property, refinement)
        {
            self.error(
                format!("{value_pointer}/refinement"),
                format!("not a value for {:?}", declaration.property),
            );
        }
        if let Some(condition) = &declaration.when {
            self.condition(&format!("{pointer}/when"), condition, scope);
        }
        if let Some(cascade) = &declaration.cascade {
            self.cascade_reference(&format!("{pointer}/cascade"), cascade, &declaration.value);
        }
        self.font_size_evidence(pointer, declaration);
        if declaration.important.is_some() && declaration.from.syntax != StyleSyntax::Inline {
            self.error(
                format!("{pointer}/important"),
                "is only valid on an element-attached inline declaration",
            );
        }
        self.non_empty(format!("{pointer}/from/text"), &declaration.from.text);
        self.location(
            &format!("{pointer}/from/location"),
            &declaration.from.location,
        );
    }

    fn cascade_reference(
        &mut self,
        cascade_pointer: &str,
        cascade: &BuiltCssCascadeReference,
        value: &StyleValue,
    ) {
        self.non_empty(
            format!("{cascade_pointer}/cssProperty"),
            &cascade.css_property,
        );
        self.non_empty(
            format!("{cascade_pointer}/candidateSetId"),
            &cascade.candidate_set_id,
        );
        let candidate_sets = self
            .model
            .built_css_cascade
            .as_ref()
            .map(|table| {
                table
                    .candidate_sets
                    .iter()
                    .map(|set| set.id.as_str())
                    .collect::<BTreeSet<_>>()
            })
            .unwrap_or_default();
        if !candidate_sets.contains(cascade.candidate_set_id.as_str()) {
            self.error(
                format!("{cascade_pointer}/candidateSetId"),
                format!(
                    "unknown built-CSS cascade candidate set {:?}",
                    cascade.candidate_set_id
                ),
            );
        }
        if !matches!(value, StyleValue::Unresolved { reason, .. } if reason == "Cannot prove the winning built CSS cascade")
        {
            self.error(
                cascade_pointer,
                "is only valid on the incomplete winning built-CSS cascade proof",
            );
        }
    }

    pub(super) fn font_size_evidence(&mut self, pointer: &str, declaration: &StyleDeclaration) {
        let Some(evidence) = &declaration.font_size_evidence else {
            return;
        };
        let evidence_pointer = format!("{pointer}/fontSizeEvidence");
        if declaration.property != StyleProperty::FontSize {
            self.error(
                evidence_pointer.clone(),
                "is only valid on a fontSize declaration",
            );
        }
        for (name, value) in [
            ("specifiedPx", evidence.specified_px),
            ("computedPx", evidence.computed_px),
        ] {
            if !value.is_finite() || value < 0.0 {
                self.error(
                    format!("{evidence_pointer}/{name}"),
                    "must be a finite non-negative number",
                );
            }
        }
        if evidence.specified_px == 0.0 && evidence.computed_px != 0.0 {
            self.error(
                format!("{evidence_pointer}/computedPx"),
                "must remain zero when the specified font size is zero",
            );
        }
        if evidence.specified_px != 0.0 && evidence.computed_px < evidence.specified_px {
            self.error(
                format!("{evidence_pointer}/computedPx"),
                "must not be lower than the nonzero specified font size",
            );
        }
    }

    pub(super) fn document_declaration(&mut self, pointer: &str, declaration: &StyleDeclaration) {
        let value_pointer = format!("{pointer}/value");
        self.style_value(&value_pointer, &declaration.value);
        let checked = match &declaration.value {
            StyleValue::Token { token, resolved } => {
                if !self.tokens.contains_key(token.as_str()) {
                    self.error(
                        format!("{value_pointer}/token"),
                        format!("unknown token {token:?}"),
                    );
                }
                resolved
                    .as_deref()
                    .map(|value| (format!("{value_pointer}/resolved"), value))
            }
            other @ (StyleValue::Length { .. }
            | StyleValue::Clamp { .. }
            | StyleValue::LengthExpression { .. }
            | StyleValue::TextShadows { .. }
            | StyleValue::BorderSpacing { .. }
            | StyleValue::Color { .. }
            | StyleValue::Number { .. }
            | StyleValue::Keyword { .. }
            | StyleValue::Tracks { .. }
            | StyleValue::GridAreas { .. }
            | StyleValue::GridLine { .. }
            | StyleValue::Transforms { .. }
            | StyleValue::FillLayers { .. }
            | StyleValue::Filters { .. }
            | StyleValue::Image { .. }
            | StyleValue::ClipShape { .. }
            | StyleValue::ScrollbarColor { .. }
            | StyleValue::FontFeatures { .. }
            | StyleValue::FontVariationAxes { .. }
            | StyleValue::DashPattern { .. }
            | StyleValue::NineSlice { .. }
            | StyleValue::ImageSlice { .. }
            | StyleValue::Reflection { .. }
            | StyleValue::Position { .. }
            | StyleValue::Unresolved { .. }) => Some((value_pointer.clone(), other)),
        };
        if let Some((pointer, value)) = checked
            && !accepts(declaration.property, value)
        {
            self.error(
                pointer,
                format!("not a value for {:?}", declaration.property),
            );
        }
        if let StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } = &declaration.value
            && !accepts_refinement(declaration.property, refinement)
        {
            self.error(
                format!("{value_pointer}/refinement"),
                format!("not a value for {:?}", declaration.property),
            );
        }
        self.font_size_evidence(pointer, declaration);
        if let Some(condition) = &declaration.when {
            if condition.expr.is_some() {
                self.error(
                    format!("{pointer}/when/expr"),
                    "document style conditions cannot read component expressions",
                );
            }
            for (name, length) in [
                ("minWidth", &condition.min_width),
                ("maxWidth", &condition.max_width),
            ] {
                if let Some(length) = length
                    && !length.value.is_finite()
                {
                    self.error(
                        format!("{pointer}/when/{name}/value"),
                        "must be a finite number",
                    );
                }
            }
        }
        if declaration.important.is_some() && declaration.from.syntax != StyleSyntax::Inline {
            self.error(
                format!("{pointer}/important"),
                "is only valid on an element-attached inline declaration",
            );
        }
        self.non_empty(format!("{pointer}/from/text"), &declaration.from.text);
        self.location(
            &format!("{pointer}/from/location"),
            &declaration.from.location,
        );
    }

    pub(super) fn condition(&mut self, pointer: &str, condition: &'a Condition, scope: &Scope<'a>) {
        if condition.min_width.is_none()
            && condition.max_width.is_none()
            && condition.interaction.is_none()
            && condition.color_scheme.is_none()
            && condition.expr.is_none()
            && condition.highlight.is_none()
        {
            self.error(pointer.to_owned(), "must set at least one condition");
        }
        for (name, length) in [
            ("minWidth", &condition.min_width),
            ("maxWidth", &condition.max_width),
        ] {
            if let Some(length) = length
                && !length.value.is_finite()
            {
                self.error(format!("{pointer}/{name}/value"), "must be a finite number");
            }
        }
        if condition.equals.is_some() && condition.expr.is_none() {
            self.error(
                format!("{pointer}/equals"),
                "requires expr so the compared value is explicit",
            );
        }
        if let Some(expr) = &condition.expr {
            self.expr(&format!("{pointer}/expr"), expr, scope);
        }
    }
}
