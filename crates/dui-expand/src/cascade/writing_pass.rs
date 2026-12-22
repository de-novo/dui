//! Per-element writing-mode facts after the cascade: the `direction` the HTML `dir`
//! rule gives an element (HTML §15.3.6) becomes its `writingDirection`, and inline
//! declarations of a side, corner or axis are moved to the model property they name in
//! the element's proven writing mode (CSS Logical 1 §4). Source extraction maps inline
//! declarations without knowing the writing mode, as if it were horizontal-tb ltr.

use super::element_ctx::ElementCascadeCtx;
use super::evidence::{InheritedKeyword, WritingProof};
use super::inline_competition::InlineCascadeCompetitionCtx;
use super::property_names::model_property_for_css_property;
use super::writing_mode::WritingMode;
use super::writing_proof::{attribute_direction, writing_proof};
use crate::cascade::writing_mode;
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

/// The model reference spelling of a longhand in `mode`: the physical name of every top or
/// bottom side, corner or axis, and for the left and right sides of the spacing families the
/// inline start and end they are in a horizontal line. In a vertical writing mode the inline
/// axis is vertical, so `paddingStart` and `paddingEnd` there still name the left and right
/// sides: start is left in an ltr element and right in an rtl one (CSS Writing Modes 4 §6.2).
fn reference_name(css_property: &str, mode: WritingMode) -> Option<String> {
    let competitors = writing_mode::competitors(css_property, mode)?;
    for prefix in ["margin", "padding"] {
        let physical = ["top", "right", "bottom", "left"]
            .into_iter()
            .map(|side| format!("{prefix}-{side}"))
            .find(|name| competitors.contains(name));
        let Some(physical) = physical else {
            continue;
        };
        return Some(match physical.rsplit('-').next() {
            Some("top" | "bottom") => physical,
            Some(side) => {
                let start = (side == "left") != mode.rtl;
                format!("{prefix}-inline-{}", if start { "start" } else { "end" })
            }
            None => physical,
        });
    }
    let physical = competitors.into_iter().find(|name| {
        !SHORTHANDS.contains(&name.as_str())
            && model_property_for_css_property(name).is_some()
            && !name.contains("inline")
            && !name.contains("block")
            && !name.contains("-start-")
            && !name.contains("-end-")
    })?;
    Some(physical)
}

fn model_property(name: &str) -> Option<sm::StyleProperty> {
    model_property_for_css_property(name).or_else(|| {
        dui_css::properties::direct()
            .find(|(css, _)| *css == name)
            .map(|(_, property)| property)
    })
}

/// The one model property a side, corner or axis longhand names in horizontal-tb ltr, the
/// reference the source model uses before the writing mode is known.
pub(crate) fn horizontal_ltr_target(css_property: &str) -> Option<sm::StyleProperty> {
    target(css_property, WritingMode::LTR_HORIZONTAL)
}

/// The model property one inline longhand sets in `mode`.
fn target(css_property: &str, mode: WritingMode) -> Option<sm::StyleProperty> {
    model_property(&reference_name(css_property, mode)?)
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
                Some(property) if property == declaration.property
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
                        Some(property) if property == declaration.property
                    )
            }) {
                Some(source) => source,
                None => continue,
            }
        } else {
            source
        };
        let result = match proof {
            WritingProof::Proven(mode) => target(&source.css_property, mode).map(Ok),
            WritingProof::Unknown => {
                let varies = WritingMode::all()
                    .any(|mode| target(&source.css_property, mode) != Some(declaration.property));
                varies.then_some(Err(UNPROVEN))
            }
        };
        match result {
            None => {}
            Some(Ok(property)) => declaration.property = property,
            Some(Err(reason)) => {
                declaration.value = sm::StyleValue::Unresolved {
                    text: declaration.from.text.clone(),
                    reason: reason.to_owned(),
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

/// Move every inline side, corner or axis declaration to the model property it names in
/// its element's writing mode. This runs before the stylesheet and user-agent cascade, so
/// they compete with the inline value on the side it really sets.
pub(super) fn remap_inline_sides(node: &mut sm::Node, ctx: &InlineCascadeCompetitionCtx<'_>) {
    if let sm::Node::Element(element) = node
        && let Some(index) = ctx.tree.by_id.get(&element.id).copied()
        && (element
            .style
            .iter()
            .any(|declaration| declaration.from.syntax == sm::StyleSyntax::Inline)
            || element
                .unmodeled_style
                .iter()
                .any(|style| style.syntax == sm::StyleSyntax::Inline))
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
        model_logical_inline(element, proof);
        drop_overridden_inline(element);
    }
    for child in node.children_mut() {
        remap_inline_sides(child, ctx);
    }
}

/// An inline logical side the extraction keeps in `unmodeledStyle` (`inset-inline-start`,
/// `border-inline-end-width` and the like) sets one physical side in the element's writing
/// mode, where it competes with the stylesheet like every inline declaration (CSS Logical 1
/// §4). It becomes a declaration on that side; with an unproven mode, a value the side does
/// not take, or another inline declaration of the side whose order to it is unknown, the side
/// is unresolved.
fn model_logical_inline(element: &mut sm::Element, proof: WritingProof) {
    let logical = |css: &str| {
        WritingMode::all()
            .map(|mode| target(css, mode))
            .collect::<Vec<_>>()
            .windows(2)
            .any(|pair| pair[0] != pair[1])
    };
    let mut added = Vec::new();
    element.unmodeled_style.retain(|style| {
        if style.syntax != sm::StyleSyntax::Inline {
            return true;
        }
        let from = sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: style.text.clone(),
            location: style.location.clone(),
        };
        let longhands = declaration_longhands(&from);
        if longhands.is_empty()
            || !longhands
                .iter()
                .all(|longhand| logical(&longhand.css_property))
        {
            return true;
        }
        let important = style
            .text
            .split_once(':')
            .map(|(_, value)| {
                dui_css::syntax::split_declaration_importance(value.trim().trim_end_matches(';')).1
            })
            .unwrap_or(None);
        let unresolved = |reason: &str| sm::StyleValue::Unresolved {
            text: style.text.clone(),
            reason: reason.to_owned(),
            refinement: None,
        };
        for longhand in &longhands {
            let targets: Vec<(sm::StyleProperty, sm::StyleValue)> = match proof {
                WritingProof::Proven(mode) => match target(&longhand.css_property, mode) {
                    Some(property) if sm::accepts_style_value(property, &longhand.value) => {
                        vec![(property, longhand.value.clone())]
                    }
                    Some(property) => {
                        vec![(
                            property,
                            unresolved("the inline value does not fit the side it sets"),
                        )]
                    }
                    None => Vec::new(),
                },
                WritingProof::Unknown => {
                    let mut sides: Vec<sm::StyleProperty> = WritingMode::all()
                        .filter_map(|mode| target(&longhand.css_property, mode))
                        .collect();
                    sides.sort();
                    sides.dedup();
                    sides
                        .into_iter()
                        .map(|property| (property, unresolved(UNPROVEN)))
                        .collect()
                }
            };
            for (property, value) in targets {
                added.push(sm::StyleDeclaration {
                    property,
                    value,
                    important: if matches!(proof, WritingProof::Proven(_)) {
                        important
                    } else {
                        None
                    },
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: from.clone(),
                });
            }
        }
        false
    });
    for mut declaration in added {
        if element.style.iter().any(|other| {
            other.property == declaration.property
                && other.from.syntax == sm::StyleSyntax::Inline
                && other.when.is_none()
        }) {
            declaration.value = sm::StyleValue::Unresolved {
                text: declaration.from.text.clone(),
                reason: "the order of the inline declarations for this side is unknown".into(),
                refinement: None,
            };
            declaration.important = None;
        }
        element.style.push(declaration);
    }
}

/// CSS Cascade 5 §6.1: within one style attribute an important declaration beats every
/// normal one for the same property, whatever their order. With the sides on their real
/// model properties, the normal inline declarations that lose so are dropped; the later of
/// two declarations of equal importance stays last and wins as before.
fn drop_overridden_inline(element: &mut sm::Element) {
    let unconditional_inline = |declaration: &sm::StyleDeclaration| {
        declaration.from.syntax == sm::StyleSyntax::Inline && declaration.when.is_none()
    };
    let important: Vec<sm::StyleProperty> = element
        .style
        .iter()
        .filter(|declaration| {
            unconditional_inline(declaration) && declaration.important == Some(true)
        })
        .map(|declaration| declaration.property)
        .collect();
    if important.is_empty() {
        return;
    }
    element.style.retain(|declaration| {
        !(unconditional_inline(declaration)
            && declaration.important == Some(false)
            && important.contains(&declaration.property))
    });
}

/// The `direction` the HTML `dir` rules give an element without its own declaration, and
/// the direction a component's top-level elements inherit from the document they are
/// mounted in.
pub(super) fn apply_writing_modes(node: &mut sm::Node, ctx: &InlineCascadeCompetitionCtx<'_>) {
    walk(node, ctx, true);
}

const DOCUMENT_DIRECTION: &str =
    "direction inherited from the document the component is mounted in";

/// A top-level element of the component inherits `direction` from mount ancestors that the
/// model does not hold, so the proven value is written on it. The initial `ltr` is not.
fn inherit_document_direction(
    element: &mut sm::Element,
    index: usize,
    ctx: &InlineCascadeCompetitionCtx<'_>,
) {
    let own = element
        .style
        .iter()
        .rposition(|declaration| declaration.property == sm::StyleProperty::WritingDirection);
    // An own value other than `inherit` decides by itself, an unresolved one included.
    if let Some(position) = own
        && !matches!(
            &element.style[position].value,
            sm::StyleValue::Keyword { value } if value == "inherit"
        )
        && !matches!(
            &element.style[position].value,
            sm::StyleValue::Unresolved { text, .. } if text.trim().eq_ignore_ascii_case("inherit")
        )
    {
        return;
    }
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
    let value = match proof {
        WritingProof::Proven(mode) if mode.rtl => sm::StyleValue::Keyword {
            value: "rtl".into(),
        },
        WritingProof::Proven(_) if own.is_none() => return,
        WritingProof::Proven(_) => sm::StyleValue::Keyword {
            value: "ltr".into(),
        },
        WritingProof::Unknown => sm::StyleValue::Unresolved {
            text: "direction".into(),
            reason: "the direction the component inherits from its document is unproven".into(),
            refinement: None,
        },
    };
    if let Some(position) = own {
        element.style[position].value = value;
        return;
    }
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
            text: DOCUMENT_DIRECTION.into(),
            location: element.location.clone(),
        },
    });
}

/// The `unicode-bidi` half of the HTML user-agent rules (HTML §15.3.6), measured in Chrome:
/// `isolate-override` on every `bdo`; `plaintext` on a `pre`, a `textarea` and a search,
/// tel, url or email `input` with `dir=auto`; `isolate` on `bdi`, `output` and an element
/// whose `dir` is in a valid state. An author or inline `unicode-bidi` wins. The rule that
/// isolates block tags such as `div` and `p` is left out: an isolate on a block container
/// opens nothing its paragraph does not (CSS Writing Modes 4 §2.4.2), so it only matters for
/// such an element made inline, which stays a gap.
fn user_agent_bidi_mode(
    element: &mut sm::Element,
    index: usize,
    ctx: &InlineCascadeCompetitionCtx<'_>,
) {
    let author = element
        .style
        .iter()
        .any(|declaration| declaration.property == sm::StyleProperty::BidiMode)
        || element
            .unmodeled_style
            .iter()
            .any(|style| style.css_property == "unicode-bidi")
        || element
            .unresolved_style
            .iter()
            .any(|style| style.css_property.as_deref() == Some("unicode-bidi"));
    if author {
        return;
    }
    let record = ctx.tree.element(index);
    let tag = record.tag.to_ascii_lowercase();
    let dir_unknown = record.unknown_attrs.contains("dir");
    let dir = record.attrs.get("dir").map(|dir| dir.to_ascii_lowercase());
    let auto = dir.as_deref() == Some("auto");
    let plaintext_input = tag == "input"
        && record.attrs.get("type").is_some_and(|kind| {
            ["search", "tel", "url", "email"]
                .iter()
                .any(|text_like| kind.eq_ignore_ascii_case(text_like))
        });
    let (value, text) = if tag == "bdo" {
        ("isolate-override", "bdo { unicode-bidi: isolate-override }")
    } else if auto && (tag == "pre" || tag == "textarea" || plaintext_input) {
        ("plaintext", "[dir=auto i] { unicode-bidi: plaintext }")
    } else if dir_unknown {
        ("", "[dir] { unicode-bidi: isolate }")
    } else if tag == "bdi"
        || tag == "output"
        || dir
            .as_deref()
            .is_some_and(|dir| matches!(dir, "ltr" | "rtl" | "auto"))
    {
        ("isolate", "[dir], bdi, output { unicode-bidi: isolate }")
    } else {
        return;
    };
    let value = if value.is_empty() {
        sm::StyleValue::Unresolved {
            text: text.into(),
            reason: "the dir attribute that decides unicode-bidi is not static".into(),
            refinement: None,
        }
    } else {
        sm::StyleValue::Keyword {
            value: value.into(),
        }
    };
    element.style.push(sm::StyleDeclaration {
        property: sm::StyleProperty::BidiMode,
        value,
        important: None,
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::UserAgent,
            text: text.into(),
            location: element.location.clone(),
        },
    });
}

fn walk(node: &mut sm::Node, ctx: &InlineCascadeCompetitionCtx<'_>, top: bool) {
    let is_element = matches!(node, sm::Node::Element(_));
    if let sm::Node::Element(element) = node
        && let Some(index) = ctx.tree.by_id.get(&element.id).copied()
    {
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
        user_agent_bidi_mode(element, index, ctx);
        if top
            && ctx
                .tree
                .element(index)
                .parent
                .is_some_and(|parent| !ctx.tree.by_id.values().any(|known| *known == parent))
        {
            inherit_document_direction(element, index, ctx);
        }
    }
    for child in node.children_mut() {
        walk(child, ctx, top && !is_element);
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
        assert_eq!(target("margin-left", rtl), Some(P::MarginEnd));
        assert_eq!(
            target("margin-left", WritingMode::LTR_HORIZONTAL),
            Some(P::MarginStart)
        );
        assert_eq!(target("padding-inline-start", rtl), Some(P::PaddingStart));
        assert_eq!(target("inset-inline-start", rtl), Some(P::Right));
        assert_eq!(
            target("border-inline-start-width", rtl),
            Some(P::BorderRightWidth)
        );
        let vertical = WritingMode {
            flow: Flow::VerticalRl,
            rtl: false,
        };
        assert_eq!(target("inline-size", vertical), Some(P::Height));
        assert_eq!(target("margin-top", vertical), Some(P::MarginTop));
        assert_eq!(
            target("padding-inline-start", vertical),
            Some(P::PaddingTop)
        );
        assert_eq!(target("padding-block-start", vertical), Some(P::PaddingEnd));
        let vertical_rtl = WritingMode {
            flow: Flow::VerticalLr,
            rtl: true,
        };
        assert_eq!(
            target("margin-block-start", vertical_rtl),
            Some(P::MarginEnd)
        );
        assert_eq!(
            target("margin-inline-start", vertical_rtl),
            Some(P::MarginBottom)
        );
        assert_eq!(target("color", rtl), None);
    }
}
