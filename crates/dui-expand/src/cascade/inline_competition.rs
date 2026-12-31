//! Inline declarations that compete with stylesheet winners.

use super::animation_override::css_animation_may_override;
use super::custom_properties::{Substitution, substitute_vars};
use super::decide::decide_declaration;
use super::element_ctx::{CascadePass, ElementCascadeCtx};
use super::evidence::Decision;
use super::fill_geometry::FillGeometry;
use super::property_names::style_css_property;
use super::rule_lookup::{inferred_candidate_rule_ids, inferred_reference};
use super::user_agent::{
    important_element_attached_challenger, winner_is_important, winner_is_user_agent_important,
};
use super::vector_paint::resolve_stop_color;
use crate::cascade::font_shaping::evidence::inline_font_or_color_value;
use crate::cascade::{background, inline, mask, settled_animation};
use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(super) fn apply_inline_cascade_competition(node: &mut sm::Node, pass: CascadePass<'_>) {
    if let sm::Node::Element(element) = node {
        match pass.of(element) {
            Some(ctx) => compete(
                element,
                InlineCompetition {
                    ctx,
                    settled_execution: pass.settled_execution,
                },
            ),
            None => background::settle_without_sheets(element),
        }
    }
    for child in node.children_mut() {
        apply_inline_cascade_competition(child, pass);
    }
}

#[derive(Clone, Copy)]
struct InlineCompetition<'a> {
    ctx: ElementCascadeCtx<'a>,
    settled_execution: bool,
}

fn compete(element: &mut sm::Element, competition: InlineCompetition<'_>) {
    let InlineCompetition {
        ctx,
        settled_execution,
    } = competition;
    if element.tag == "stop" {
        resolve_stop_color(element, ctx, settled_execution);
    }
    let mut mask_composed = false;
    if ctx.table.unknown_sheets.is_empty() {
        mask_composed = competition.compose_masks(element);
        competition.substitute_variables(element);
    }
    competition.compose_backgrounds(element);
    let contested: Vec<(sm::StyleProperty, bool)> = element
        .style
        .iter()
        .filter(|declaration| {
            declaration.from.syntax == sm::StyleSyntax::Inline
                && declaration.when.is_none()
                && !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                && !inline::settles(declaration)
                // Composed masks took each longhand from whichever side wins it.
                && !(mask_composed && declaration.property == sm::StyleProperty::MaskLayers)
        })
        .map(|declaration| (declaration.property, declaration.important == Some(true)))
        .collect();
    inline::settle(
        element,
        Some(inline::Sheets {
            ctx,
            settled_execution,
        }),
    );
    let mut additions = Vec::new();
    for (property, important) in contested {
        additions.extend(competition.sheet_winner(element, property, important));
    }
    element.style.extend(additions);
}

/// The text of an inline mask that has to be composed again with the sheet, if any.
fn pending_mask_text(
    declaration: &sm::StyleDeclaration,
    ctx: ElementCascadeCtx<'_>,
) -> Option<String> {
    if declaration.property != sm::StyleProperty::MaskLayers || declaration.when.is_some() {
        return None;
    }
    if let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value
        && reason == dui_css::mask::INLINE_PENDING
    {
        return Some(text.clone());
    }
    // A fully declared inline mask still loses each longhand an important rule wins.
    if declaration.from.syntax != sm::StyleSyntax::Inline
        || !matches!(declaration.value, sm::StyleValue::FillLayers { .. })
        || !mask::sheet_wins_a_longhand(declaration.important == Some(true), ctx)
    {
        return None;
    }
    let mut input = dui_css::mask::MaskInput::default();
    for piece in declaration.from.text.split(';') {
        if let Some((name, value)) = piece.split_once(':') {
            let value = value.trim();
            let value = value.strip_suffix("!important").unwrap_or(value).trim();
            input.push(name.trim(), value);
        }
    }
    Some(input.css_text())
}

impl InlineCompetition<'_> {
    fn any_animated<'p>(self, css_properties: impl IntoIterator<Item = &'p str>) -> bool {
        css_properties.into_iter().any(|css_property| {
            css_animation_may_override(self.ctx, self.settled_execution, css_property)
        })
    }

    /// An inline block that declares only some mask longhands takes the others from the
    /// stylesheet. An animation leaves it unresolved. Returns whether a mask was composed.
    fn compose_masks(self, element: &mut sm::Element) -> bool {
        let mut composed = false;
        for declaration in &mut element.style {
            let Some(text) = pending_mask_text(declaration, self.ctx) else {
                continue;
            };
            if self.any_animated(dui_css::mask::LONGHANDS.into_iter().chain(["mask"])) {
                continue;
            }
            let important = declaration.important == Some(true);
            declaration.value = mask::compose_inline(&text, important, self.ctx);
            composed = true;
        }
        composed
    }

    /// The inline declaration uses the same inherited custom-property environment as a
    /// stylesheet winner. Resolve supported values before the !important competition.
    fn substitute_variables(self, element: &mut sm::Element) {
        for declaration in &mut element.style {
            if declaration.from.syntax != sm::StyleSyntax::Inline || declaration.when.is_some() {
                continue;
            }
            let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value else {
                continue;
            };
            if reason != "CSS custom property depends on the element cascade environment"
                || !text.contains("var(")
            {
                continue;
            }
            let Some(css) = style_css_property(declaration.property) else {
                continue;
            };
            let inset = matches!(css, "top" | "bottom" | "left" | "right");
            let size = matches!(
                css,
                "height" | "width" | "min-height" | "max-height" | "min-width" | "max-width"
            );
            // A background shorthand also projects onto Background. Its other
            // layers and resets require the full shorthand grammar.
            let font_or_color = matches!(
                css,
                "font-weight" | "font-family" | "color" | "flood-color" | "lighting-color"
            ) || css == "background-color" && written_name(declaration, css);
            if !inset && !size && !font_or_color || self.any_animated([css]) {
                continue;
            }
            let Substitution::Value {
                text, standalone, ..
            } = substitute_vars(text, self.ctx, &mut BTreeSet::new(), 0)
            else {
                continue;
            };
            if font_or_color {
                if standalone && let Some(value) = inline_font_or_color_value(css, &text) {
                    declaration.value = value;
                }
            } else if let Some(length) = dui_css::value::numeric_length(&text)
                && (inset || length.value >= 0.0)
            {
                declaration.value = sm::StyleValue::Length {
                    value: length.value,
                    unit: length.unit,
                };
            }
        }
    }

    /// Inline background longhands without an image take the stylesheet's image layers, and
    /// an inline background takes the geometry and the blend mode it does not declare.
    fn compose_backgrounds(self, element: &mut sm::Element) {
        for declaration in &mut element.style {
            if declaration.property != sm::StyleProperty::FillLayers
                || declaration.from.syntax != sm::StyleSyntax::Inline
            {
                continue;
            }
            let undeclared = background::take_undeclared(declaration);
            if declaration.when.is_some() || !self.ctx.table.unknown_sheets.is_empty() {
                continue;
            }
            let longhands = FillGeometry::ALL
                .iter()
                .map(|geometry| geometry.css_property())
                .chain(["background", "background-image"]);
            if self.any_animated(longhands) {
                continue;
            }
            if let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value
                && reason == dui_css::cascade::BACKGROUND_INLINE_PENDING
            {
                if let Some(sheet) = self.sheet_background() {
                    declaration.value = background::compose_inline(text, sheet);
                }
            } else if let sm::StyleValue::FillLayers { layers } = &mut declaration.value
                && let Err((text, reason)) =
                    background::keep_sheet_values(layers, undeclared, self.ctx)
            {
                declaration.value = sm::StyleValue::Unresolved {
                    text: text.unwrap_or_else(|| declaration.from.text.clone()),
                    reason,
                    refinement: None,
                };
            }
        }
    }

    fn sheet_background(self) -> Option<Decision> {
        let property = sm::StyleProperty::FillLayers;
        let (reference, css_property) = inferred_reference(property)?;
        let rule_ids = inferred_candidate_rule_ids(
            self.ctx.table,
            self.ctx.tree.table_identity,
            &css_property,
        );
        Some(if rule_ids.is_empty() {
            Decision::Absent
        } else {
            decide_declaration(
                self.ctx,
                property,
                &reference,
                Some(rule_ids),
                self.settled_execution,
            )
        })
    }

    /// The declaration a rule puts above the element's own inline one.
    fn sheet_winner(
        self,
        element: &mut sm::Element,
        property: sm::StyleProperty,
        important: bool,
    ) -> Option<sm::StyleDeclaration> {
        let (table, table_id) = (self.ctx.table, self.ctx.tree.table_identity);
        let (reference, css_property) = inferred_reference(property)?;
        // CSS Cascade 5 §6.1: the animation origin outranks normal inline declarations.
        if !important
            && self.any_animated([css_property.as_str()])
            && settled_animation::settle_inline(
                self.ctx,
                element,
                (property, &css_property),
                self.settled_execution,
            )
        {
            return None;
        }
        let rule_ids = inferred_candidate_rule_ids(table, table_id, &css_property);
        if rule_ids.is_empty() {
            return None;
        }
        let decide = |property| {
            decide_declaration(
                self.ctx,
                property,
                &reference,
                Some(rule_ids.clone()),
                self.settled_execution,
            )
        };
        let mut decision = decide(property);
        let mut winner_property = property;
        // An absent projection can mean the competing rule uses the
        // other grid representation. Compare its actual priority
        // before discarding either inline value.
        if matches!(decision, Decision::Absent) && css_property == "grid-template-columns" {
            let other = if property == sm::StyleProperty::GridTemplateColumns {
                sm::StyleProperty::GridColumnMinimum
            } else {
                sm::StyleProperty::GridTemplateColumns
            };
            let alternative = decide(other);
            if alternative.value().is_some_and(|value| {
                dui_css::properties::grid_column_projection(value) == Some(other)
            }) {
                decision = alternative;
                winner_property = other;
            }
        }
        let inline_wins = match &decision {
            Decision::Absent => true,
            Decision::Winner { .. } => {
                !winner_is_important(table, table_id, &decision)
                    || important && !winner_is_user_agent_important(table, table_id, &decision)
            }
            Decision::Unresolved { .. } => !important_element_attached_challenger(
                self.ctx,
                &rule_ids,
                &css_property,
                important,
            ),
        };
        if inline_wins {
            return None;
        }
        match decision {
            Decision::Winner { value, from, .. } => {
                let replaced = winner_property == property
                    || replace_grid_form(element, property, winner_property, &value, &from);
                replaced.then(|| added_declaration(winner_property, value, from))
            }
            Decision::Unresolved {
                reason,
                winner_from,
                ..
            } => {
                let (text, from) = match winner_from {
                    Some(from) => (from.text.clone(), from),
                    None => (
                        format!("{css_property}: unproven cascade winner"),
                        sm::StyleSource {
                            syntax: sm::StyleSyntax::Stylesheet,
                            text: css_property,
                            location: element.location.clone(),
                        },
                    ),
                };
                let value = sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement: None,
                };
                Some(added_declaration(property, value, from))
            }
            Decision::Absent => None,
        }
    }
}

fn written_name(declaration: &sm::StyleDeclaration, css: &str) -> bool {
    declaration
        .from
        .text
        .split_once(':')
        .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(css))
}

/// Drop the inline grid form that lost to a rule of the other form. False when the element
/// already has the rule's declaration.
fn replace_grid_form(
    element: &mut sm::Element,
    lost: sm::StyleProperty,
    winner: sm::StyleProperty,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
) -> bool {
    element.style.retain(|declaration| {
        declaration.property != lost
            || declaration.from.syntax != sm::StyleSyntax::Inline
            || declaration.when.is_some()
    });
    !element.style.iter().any(|declaration| {
        declaration.property == winner
            && declaration.when.is_none()
            && declaration.from == *from
            && declaration.value == *value
    })
}

fn added_declaration(
    property: sm::StyleProperty,
    value: sm::StyleValue,
    from: sm::StyleSource,
) -> sm::StyleDeclaration {
    sm::StyleDeclaration {
        important: None,
        property,
        value,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from,
    }
}
