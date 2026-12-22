//! Inline declarations that compete with stylesheet winners.

use super::animation_override::css_animation_may_override;
use super::custom_properties::{Substitution, substitute_vars};
use super::decide::decide_declaration;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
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
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(super) struct InlineCascadeCompetitionCtx<'a> {
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) direction_rule_ids: BTreeSet<String>,
    pub(super) writing_mode_rule_ids: BTreeSet<String>,
    pub(super) tree: &'a ElementTree,
    pub(super) viewport: Option<Viewport>,
    pub(super) color_scheme: Option<sm::ColorScheme>,
    pub(super) settled_execution: bool,
}

pub(super) fn apply_inline_cascade_competition(
    node: &mut sm::Node,
    ctx: &InlineCascadeCompetitionCtx<'_>,
) {
    let InlineCascadeCompetitionCtx {
        table,
        direction_rule_ids,
        writing_mode_rule_ids,
        tree,
        viewport,
        color_scheme,
        settled_execution,
    } = ctx;
    let (table, tree, viewport, color_scheme, settled_execution) =
        (*table, *tree, *viewport, *color_scheme, *settled_execution);
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        if element.tag == "stop" {
            resolve_stop_color(
                element,
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                settled_execution,
            );
        }
        // An inline block that declares only some mask longhands takes the others from
        // the stylesheet. An unknown sheet or an animation leaves it unresolved.
        let mask_animated = || {
            dui_css::mask::LONGHANDS
                .iter()
                .chain(&["mask"])
                .any(|css_property| {
                    css_animation_may_override(
                        ElementCascadeCtx {
                            table,
                            tree,
                            element: element_index,
                            viewport,
                            color_scheme,
                        },
                        settled_execution,
                        css_property,
                    )
                })
        };
        // Masks composed here took each longhand from whichever side wins it, so they skip
        // the whole-property contest below.
        let mut mask_composed = false;
        for declaration in &mut element.style {
            if declaration.property != sm::StyleProperty::MaskLayers
                || declaration.when.is_some()
                || !table.unknown_sheets.is_empty()
                || declaration.from.syntax != sm::StyleSyntax::Inline
                    && !matches!(
                        &declaration.value,
                        sm::StyleValue::Unresolved { reason, .. } if reason == dui_css::mask::INLINE_PENDING
                    )
            {
                continue;
            }
            let important = declaration.important == Some(true);
            let pending = if let sm::StyleValue::Unresolved { text, reason, .. } =
                &declaration.value
                && reason == dui_css::mask::INLINE_PENDING
            {
                Some(text.clone())
            } else {
                None
            };
            let text = match pending {
                Some(text) => text,
                // A fully declared inline mask still loses each longhand an important rule
                // wins.
                None if matches!(declaration.value, sm::StyleValue::FillLayers { .. })
                    && mask::sheet_wins_a_longhand(
                        important,
                        ElementCascadeCtx {
                            table,
                            tree,
                            element: element_index,
                            viewport,
                            color_scheme,
                        },
                    ) =>
                {
                    let mut input = dui_css::mask::MaskInput::default();
                    for piece in declaration.from.text.split(';') {
                        if let Some((name, value)) = piece.split_once(':') {
                            let value = value.trim();
                            let value = value.strip_suffix("!important").unwrap_or(value).trim();
                            input.push(name.trim(), value);
                        }
                    }
                    input.css_text()
                }
                None => continue,
            };
            if mask_animated() {
                continue;
            }
            declaration.value = mask::compose_inline(
                &text,
                important,
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
            );
            mask_composed = true;
        }
        // The inline declaration uses the same inherited custom-property
        // environment as a stylesheet winner. Resolve supported values
        // before the existing !important competition and unknown-sheet checks.
        for declaration in &mut element.style {
            if declaration.from.syntax != sm::StyleSyntax::Inline
                || declaration.when.is_some()
                || !table.unknown_sheets.is_empty()
            {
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
            // A background shorthand also projects onto Background. Its other
            // layers and resets require the full shorthand grammar.
            let font_or_color = matches!(css, "font-weight" | "font-family" | "color")
                || (css == "background-color"
                    && declaration
                        .from
                        .text
                        .split_once(':')
                        .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(css)));
            if !inset
                && !font_or_color
                && !matches!(
                    css,
                    "height" | "width" | "min-height" | "max-height" | "min-width" | "max-width"
                )
            {
                continue;
            }
            if css_animation_may_override(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                settled_execution,
                css,
            ) {
                continue;
            }
            let Substitution::Value {
                text, standalone, ..
            } = substitute_vars(
                text,
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                &mut BTreeSet::new(),
                0,
            )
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
        // Inline background longhands without an image take the stylesheet's image
        // layers, and an inline background without a blend mode keeps the stylesheet's.
        let background_animated = || {
            FillGeometry::ALL
                .iter()
                .map(|geometry| geometry.css_property())
                .chain(["background", "background-image"])
                .any(|css_property| {
                    css_animation_may_override(
                        ElementCascadeCtx {
                            table,
                            tree,
                            element: element_index,
                            viewport,
                            color_scheme,
                        },
                        settled_execution,
                        css_property,
                    )
                })
        };
        for declaration in &mut element.style {
            if declaration.property != sm::StyleProperty::FillLayers
                || declaration.from.syntax != sm::StyleSyntax::Inline
                || declaration.when.is_some()
                || !table.unknown_sheets.is_empty()
                || background_animated()
            {
                continue;
            }
            if let sm::StyleValue::Unresolved { text, reason, .. } = &declaration.value
                && reason == dui_css::cascade::BACKGROUND_INLINE_PENDING
            {
                let Some((reference, css_property)) =
                    inferred_reference(sm::StyleProperty::FillLayers)
                else {
                    continue;
                };
                let rule_ids =
                    inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
                let sheet = if rule_ids.is_empty() {
                    Decision::Absent
                } else {
                    decide_declaration(
                        ElementCascadeCtx {
                            table,
                            tree,
                            element: element_index,
                            viewport,
                            color_scheme,
                        },
                        direction_rule_ids.clone(),
                        writing_mode_rule_ids.clone(),
                        sm::StyleProperty::FillLayers,
                        &reference,
                        Some(rule_ids),
                        settled_execution,
                    )
                };
                declaration.value = background::compose_inline(text, sheet);
                continue;
            }
            if let sm::StyleValue::FillLayers { layers } = &mut declaration.value
                && background::keep_sheet_blend_mode(
                    layers,
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                )
                .is_none()
            {
                declaration.value = sm::StyleValue::Unresolved {
                    text: declaration.from.text.clone(),
                    reason: "the stylesheet background-blend-mode cannot be applied to the inline background layers".into(),
                    refinement: None,
                };
            }
        }
        let inline_properties: Vec<(sm::StyleProperty, bool)> = element
            .style
            .iter()
            .filter(|declaration| {
                declaration.from.syntax == sm::StyleSyntax::Inline
                    && declaration.when.is_none()
                    && !matches!(declaration.value, sm::StyleValue::Unresolved { .. })
                    && !inline::settles(declaration)
            })
            .map(|declaration| (declaration.property, declaration.important == Some(true)))
            .collect();
        inline::settle(
            element,
            Some(inline::Sheets {
                ctx: ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                settled_execution,
            }),
        );
        let mut additions = Vec::new();
        for (property, inline_important) in inline_properties {
            if mask_composed && property == sm::StyleProperty::MaskLayers {
                continue;
            }
            let Some((reference, css_property)) = inferred_reference(property) else {
                continue;
            };
            // CSS Cascade 5 §6.1: the animation origin outranks normal inline declarations.
            if !inline_important
                && css_animation_may_override(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    settled_execution,
                    &css_property,
                )
                && settled_animation::settle_inline(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    element,
                    (property, &css_property),
                    settled_execution,
                )
            {
                continue;
            }
            let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
            if rule_ids.is_empty() {
                continue;
            }
            let decide = |property| {
                decide_declaration(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    direction_rule_ids.clone(),
                    writing_mode_rule_ids.clone(),
                    property,
                    &reference,
                    Some(rule_ids.clone()),
                    settled_execution,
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
                if let Decision::Winner { value, .. } = &alternative
                    && dui_css::properties::grid_column_projection(value) == Some(other)
                {
                    decision = alternative;
                    winner_property = other;
                }
            }
            let inline_wins = match &decision {
                Decision::Absent => true,
                Decision::Winner { .. } => {
                    !winner_is_important(table, tree.table_identity, &decision)
                        || (inline_important
                            && !winner_is_user_agent_important(
                                table,
                                tree.table_identity,
                                &decision,
                            ))
                }
                Decision::Unresolved { .. } => !important_element_attached_challenger(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    &rule_ids,
                    &css_property,
                    inline_important,
                ),
            };
            if inline_wins {
                continue;
            }
            match decision {
                Decision::Winner { value, from, .. } => {
                    if winner_property != property {
                        element.style.retain(|d| {
                            d.property != property
                                || d.from.syntax != sm::StyleSyntax::Inline
                                || d.when.is_some()
                        });
                        if element.style.iter().any(|d| {
                            d.property == winner_property
                                && d.when.is_none()
                                && d.from == from
                                && d.value == value
                        }) {
                            continue;
                        }
                    }
                    additions.push(sm::StyleDeclaration {
                        important: None,
                        property: winner_property,
                        value,
                        when: None,
                        provenance: None,
                        cascade: None,
                        font_size_evidence: None,
                        from,
                    });
                }
                Decision::Unresolved {
                    reason,
                    winner_from,
                    ..
                } => {
                    let (text, from) = if let Some(winner_from) = winner_from {
                        (winner_from.text.clone(), winner_from)
                    } else {
                        (
                            format!("{css_property}: unproven cascade winner"),
                            sm::StyleSource {
                                syntax: sm::StyleSyntax::Stylesheet,
                                text: css_property.clone(),
                                location: element.location.clone(),
                            },
                        )
                    };
                    additions.push(sm::StyleDeclaration {
                        important: None,
                        property,
                        value: sm::StyleValue::Unresolved {
                            text,
                            reason,
                            refinement: None,
                        },
                        when: None,
                        provenance: None,
                        cascade: None,
                        font_size_evidence: None,
                        from,
                    });
                }
                Decision::Absent => {}
            }
        }
        element.style.extend(additions);
    }
    for child in node.children_mut() {
        apply_inline_cascade_competition(child, ctx);
    }
}
