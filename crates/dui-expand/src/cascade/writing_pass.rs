//! Per-element writing-mode facts after the cascade: the `direction` the HTML `dir`
//! rule gives an element (HTML §15.3.6) becomes its `writingDirection`, and inline
//! declarations of a side, corner or axis are moved to the model property they name in
//! the element's proven writing mode (CSS Logical 1 §4). Source extraction maps inline
//! declarations without knowing the writing mode, as if it were horizontal-tb ltr.

use super::writing_mode::{self, WritingMode};
use super::{
    ElementCascadeCtx, InheritedKeyword, InlineCascadeCompetitionCtx, WritingProof,
    attribute_direction, model_property_for_css_property, writing_proof,
};
use dui_core::source_model as sm;

const SHORTHANDS: [&str; 10] = [
    "overflow",
    "inset",
    "border-radius",
    "corner-shape",
    "contain-intrinsic-size",
    "overscroll-behavior",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
];

const UNPROVEN: &str = "document writing mode or direction is unproven";

/// The model reference spelling of a longhand in `mode`: the inline start and end of
/// the spacing families, and the physical name of every other side, corner or axis.
/// `Err` names a writing mode the model spacing vocabulary cannot express.
fn reference_name(css_property: &str, mode: WritingMode) -> Option<Result<String, String>> {
    let competitors = writing_mode::competitors(css_property, mode)?;
    for prefix in ["margin", "padding"] {
        let physical = ["top", "right", "bottom", "left"]
            .into_iter()
            .map(|side| format!("{prefix}-{side}"))
            .find(|name| competitors.contains(name));
        let Some(physical) = physical else {
            continue;
        };
        if !mode.horizontal() {
            return Some(Err(format!(
                "writing-mode {} puts the inline axis on the top and bottom sides; the model spacing vocabulary has no left and right side for it",
                mode.flow.keyword()
            )));
        }
        return Some(Ok(match physical.rsplit('-').next() {
            Some("top" | "bottom") => physical,
            _ => competitors
                .into_iter()
                .find(|name| {
                    name.starts_with(&format!("{prefix}-inline-"))
                        && (name.ends_with("-start") || name.ends_with("-end"))
                })
                .unwrap_or(physical),
        }));
    }
    let physical = competitors.into_iter().find(|name| {
        !SHORTHANDS.contains(&name.as_str())
            && model_property_for_css_property(name).is_some()
            && !name.contains("inline")
            && !name.contains("block")
            && !name.contains("-start-")
            && !name.contains("-end-")
    })?;
    Some(Ok(physical))
}

fn model_property(name: &str) -> Option<sm::StyleProperty> {
    model_property_for_css_property(name).or_else(|| {
        dui_css::properties::direct()
            .find(|(css, _)| *css == name)
            .map(|(_, property)| property)
    })
}

/// The model property one inline longhand sets in `mode`.
fn target(css_property: &str, mode: WritingMode) -> Option<Result<sm::StyleProperty, String>> {
    match reference_name(css_property, mode)? {
        Ok(name) => model_property(&name).map(Ok),
        Err(reason) => Some(Err(reason)),
    }
}

fn declaration_longhands(from: &sm::StyleSource) -> Vec<sm::BuiltCssLonghand> {
    let Some((name, value)) = from.text.split_once(':') else {
        return Vec::new();
    };
    let name =
        dui_css::legacy::canonical_property_name(&name.trim().to_ascii_lowercase()).to_owned();
    let value = value.trim().trim_end_matches(';').trim();
    let (value, important) = dui_css::syntax::split_declaration_importance(value);
    dui_css::expand_declaration(&name, value, important == Some(true), from.clone()).longhands
}

/// Move inline side, corner and axis declarations to the model property they set in the
/// element's writing mode, or leave them unresolved when that mode is unknown.
fn remap_inline(element: &mut sm::Element, proof: WritingProof) {
    for declaration in &mut element.style {
        if declaration.from.syntax != sm::StyleSyntax::Inline {
            continue;
        }
        let longhands = declaration_longhands(&declaration.from);
        // The longhand the extraction mapped to this property, as if horizontal-tb ltr.
        let mut sources = longhands.iter().filter(|longhand| {
            matches!(
                target(&longhand.css_property, WritingMode::LTR_HORIZONTAL),
                Some(Ok(property)) if property == declaration.property
            )
        });
        let Some(source) = sources.next() else {
            continue;
        };
        let source = if sources.next().is_some() {
            match longhands.iter().find(|longhand| {
                longhand.value == declaration.value
                    && matches!(
                        target(&longhand.css_property, WritingMode::LTR_HORIZONTAL),
                        Some(Ok(property)) if property == declaration.property
                    )
            }) {
                Some(source) => source,
                None => continue,
            }
        } else {
            source
        };
        let result = match proof {
            WritingProof::Proven(mode) => target(&source.css_property, mode),
            WritingProof::Unknown => {
                let varies = WritingMode::all().any(|mode| {
                    target(&source.css_property, mode) != Some(Ok(declaration.property))
                });
                varies.then(|| Err(UNPROVEN.to_owned()))
            }
        };
        match result {
            None => {}
            Some(Ok(property)) => declaration.property = property,
            Some(Err(reason)) => {
                declaration.value = sm::StyleValue::Unresolved {
                    text: declaration.from.text.clone(),
                    reason,
                    refinement: None,
                };
            }
        }
    }
}

fn direction_source(keyword: &str, tag: &str) -> String {
    if tag == "bdi" {
        format!("bdi:dir({keyword}) {{ direction: {keyword} }}")
    } else {
        format!("[dir]:dir({keyword}) {{ direction: {keyword} }}")
    }
}

pub(super) fn apply_writing_modes(node: &mut sm::Node, ctx: &InlineCascadeCompetitionCtx<'_>) {
    if let sm::Node::Element(element) = node
        && let Some(index) = ctx.tree.by_id.get(&element.id).copied()
    {
        let proof = writing_proof(
            ElementCascadeCtx {
                table: ctx.table,
                tree: ctx.tree,
                element: index,
                viewport: ctx.viewport,
                color_scheme: ctx.color_scheme,
            },
            ctx.direction_rule_ids.clone(),
            ctx.writing_mode_rule_ids.clone(),
            false,
        );
        remap_inline(element, proof);
        let declared = element
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::WritingDirection);
        let inline = &ctx.tree.element(index).inline_direction;
        if !declared
            && *inline == super::directionality::InlineAxis::Absent
            && let Some(direction) = attribute_direction(ctx.tree, index, false)
        {
            let record = ctx.tree.element(index);
            let (value, text) = match direction {
                InheritedKeyword::Value(keyword) => (
                    sm::StyleValue::Keyword {
                        value: keyword.clone(),
                    },
                    direction_source(&keyword, &record.tag),
                ),
                InheritedKeyword::Initial | InheritedKeyword::Unknown => (
                    sm::StyleValue::Unresolved {
                        text: "[dir]:dir() { direction }".into(),
                        reason:
                            "the dir attribute value or the text that dir=auto reads is not static"
                                .into(),
                        refinement: None,
                    },
                    "[dir]:dir() { direction }".into(),
                ),
            };
            element.style.push(sm::StyleDeclaration {
                property: sm::StyleProperty::WritingDirection,
                value,
                important: None,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::UserAgent,
                    text,
                    location: element.location.clone(),
                },
            });
        }
    }
    for child in node.children_mut() {
        apply_writing_modes(child, ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sm::StyleProperty as P;
    use writing_mode::Flow;

    #[test]
    fn inline_physical_sides_take_the_model_side_of_the_writing_mode() {
        let rtl = WritingMode {
            flow: Flow::HorizontalTb,
            rtl: true,
        };
        assert_eq!(target("margin-left", rtl), Some(Ok(P::MarginEnd)));
        assert_eq!(
            target("margin-left", WritingMode::LTR_HORIZONTAL),
            Some(Ok(P::MarginStart))
        );
        assert_eq!(
            target("padding-inline-start", rtl),
            Some(Ok(P::PaddingStart))
        );
        assert_eq!(target("inset-inline-start", rtl), Some(Ok(P::Right)));
        assert_eq!(
            target("border-inline-start-width", rtl),
            Some(Ok(P::BorderRightWidth))
        );
        let vertical = WritingMode {
            flow: Flow::VerticalRl,
            rtl: false,
        };
        assert_eq!(target("inline-size", vertical), Some(Ok(P::Height)));
        assert!(matches!(target("margin-top", vertical), Some(Err(_))));
        assert_eq!(target("color", rtl), None);
    }
}
