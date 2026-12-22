//! The inherited values of each element, from the document element down.

use super::font_size::{compute_font_size_inherited, is_css_math_expression};
use super::font_state::{
    FontInheritanceEnv, FontSizeState, InheritedContext, InheritedFontContext,
};
use super::initial::{
    document_element_inherited_values, inherited_initial_source, initial_inherited_value,
};
use super::properties::inherited_properties;
use super::user_agent::user_agent_inherited_uncertainty;
use super::value::compute_inherited_value;
use crate::cascade::decide_simple::decide_simple;
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{Decision, Tri};
use crate::cascade::font_size;
use crate::cascade::media::style_condition_state;
use crate::cascade::property_names::inherited_property_css;
use crate::cascade::report::UNREADABLE_STYLESHEET_REASON;
use crate::cascade::rule_lookup::{exact_rule_ids, singleton};
use crate::cascade::substitution::resolve_custom_properties;
use crate::cascade::unknown_sheets::applicable_unknown_sheets;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::BTreeMap;

pub(in crate::cascade) fn initial_root_font_size(
    source_model: &sm::SourceModel,
    viewport: Option<Viewport>,
    base_initial_font_size: f64,
) -> f64 {
    if let Some(viewport) = viewport {
        return viewport.initial_font_size;
    }
    if let Some(root_font_size) = source_model
        .document_style
        .as_ref()
        .and_then(|document| document.root_font_size.as_ref())
    {
        match root_font_size.unit {
            sm::LengthUnit::Px | sm::LengthUnit::Dp => return root_font_size.value,
            sm::LengthUnit::Pt => return root_font_size.value * 96.0 / 72.0,
            sm::LengthUnit::Vw
            | sm::LengthUnit::Vh
            | sm::LengthUnit::Svw
            | sm::LengthUnit::Svh
            | sm::LengthUnit::Lvw
            | sm::LengthUnit::Lvh
            | sm::LengthUnit::Dvw
            | sm::LengthUnit::Dvh
            | sm::LengthUnit::Vmin
            | sm::LengthUnit::Vmax
            | sm::LengthUnit::Cqw
            | sm::LengthUnit::Cqh
            | sm::LengthUnit::Cqi
            | sm::LengthUnit::Cqb
            | sm::LengthUnit::Cqmin
            | sm::LengthUnit::Cqmax
            | sm::LengthUnit::Rem
            | sm::LengthUnit::Em
            | sm::LengthUnit::Ch
            | sm::LengthUnit::Ex
            | sm::LengthUnit::Cap
            | sm::LengthUnit::Ic
            | sm::LengthUnit::Lh
            | sm::LengthUnit::Rlh
            | sm::LengthUnit::Rex
            | sm::LengthUnit::Rch
            | sm::LengthUnit::Rcap
            | sm::LengthUnit::Ric
            | sm::LengthUnit::Percent
            | sm::LengthUnit::Sp => {}
        }
    }
    base_initial_font_size
}

#[derive(Clone, Copy)]
pub(in crate::cascade) struct CascadeEnv {
    pub(in crate::cascade) viewport: Option<Viewport>,
    pub(in crate::cascade) base_initial_font_size: f64,
    pub(in crate::cascade) color_scheme: Option<sm::ColorScheme>,
    pub(in crate::cascade) font_minimums: Option<sm::FontSizeMinimums>,
}

pub(in crate::cascade) fn inherited_context(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    source_model: &sm::SourceModel,
    env: CascadeEnv,
) -> (InheritedContext, InheritedFontContext) {
    let CascadeEnv {
        viewport,
        base_initial_font_size,
        color_scheme,
        font_minimums,
    } = env;
    let mut context = BTreeMap::new();
    let root_default_font_size =
        initial_root_font_size(source_model, viewport, base_initial_font_size);
    let root_default_font_state = FontSizeState::new(root_default_font_size, false, font_minimums);
    let of_the_default = |state: FontSizeState| FontSizeState {
        keyword: ((state.specified - 16.0).abs() <= 1e-9).then_some(dui_core::font_size::MEDIUM),
        ..state
    };
    let root_default_font_state = root_default_font_state.map(of_the_default);
    let initial_font_state =
        FontSizeState::new(base_initial_font_size, false, font_minimums).map(of_the_default);
    // An applicable unknown author sheet may declare any inherited property on any
    // ancestor, so the initial value seeded at the root is not proven while one applies.
    let unknown_sheets_apply = !applicable_unknown_sheets(table, viewport, color_scheme).is_empty();
    for property in inherited_properties() {
        // Keep sparse inherited properties absent until a declaration supplies them.
        // The vector paint family is sparse for the same reason: the initial fill and
        // stroke behavior belongs to SVG content, and seeding it at the document root
        // would attach ten meaningless paint declarations to every HTML element.
        // Simple styles are sparse as a class: a table row says nothing about where the
        // initial value would be visible.
        if property.simple().is_none()
            && let Some(css_property) = inherited_property_css(property)
            && !matches!(
                css_property,
                "visibility"
                    | "tab-size"
                    | "word-break"
                    | "text-indent"
                    | "text-wrap-style"
                    | "text-underline-offset"
                    | "text-underline-position"
                    | "text-decoration-skip-ink"
                    | "fill"
                    | "fill-opacity"
                    | "stroke"
                    | "stroke-width"
                    | "stroke-linecap"
                    | "stroke-linejoin"
                    | "stroke-miterlimit"
                    | "stroke-dasharray"
                    | "stroke-dashoffset"
                    | "stroke-opacity"
            )
        {
            let initial = if property == sm::StyleProperty::FontSize {
                root_default_font_state.map(|state| sm::StyleValue::Length {
                    value: state.computed,
                    unit: sm::LengthUnit::Px,
                })
            } else {
                initial_inherited_value(css_property, viewport)
            };
            if let Some(value) = initial {
                let value = if unknown_sheets_apply {
                    sm::StyleValue::Unresolved {
                        text: format!("{css_property}: initial"),
                        reason: UNREADABLE_STYLESHEET_REASON.into(),
                        refinement: None,
                    }
                } else {
                    value
                };
                context.insert(
                    property,
                    (value, inherited_initial_source(css_property, tree)),
                );
            }
        }
    }
    let mut font_context = InheritedFontContext {
        base_initial_font_size,
        root_font_size: root_default_font_state,
        parent_font_size: root_default_font_state,
        font_minimums,
    };
    let document_body = tree
        .elements
        .iter()
        .position(|element| element.tag == "body")
        .or_else(|| (!tree.elements.is_empty()).then_some(0));
    // Walk the real ancestor chain of the component root (document shell and mount
    // ancestors), so the seed carries computed values exactly as the root's parent has them.
    let seed_parent = match root {
        sm::Node::Element(element) => match tree.by_id.get(&element.id).copied() {
            Some(index) => tree.element(index).parent,
            None => document_body,
        },
        sm::Node::Layer(_)
        | sm::Node::Fragment(_)
        | sm::Node::Instance(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::CreateElement(_)
        | sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => document_body,
    };
    let mut ancestors = Vec::new();
    let mut cursor = seed_parent;
    while let Some(index) = cursor {
        ancestors.push(index);
        if ancestors.len() > 32 {
            break;
        }
        cursor = tree.element(index).parent;
    }
    ancestors.reverse();
    // `documentStyle.root` and `documentStyle.body` are extraction-proven computed values
    // effective on exactly those document elements (CSS Cascade 5 §7.2 passes the computed
    // value down). Where the local cascade re-derivation cannot decide that same element,
    // the document proof is the inheritance input; a locally proven winner still wins.
    // An applicable unknown author sheet may redeclare any inherited property on the
    // document elements, so no extraction-time proof of their computed values can be
    // trusted while one applies.
    let document = source_model.document_style.as_ref();
    let document_proof_input = |style: Option<&sm::DocumentElementStyle>| {
        if unknown_sheets_apply {
            BTreeMap::new()
        } else {
            document_element_inherited_values(style, viewport, color_scheme)
        }
    };
    let root_proof = document_proof_input(document.and_then(|document| document.root.as_ref()));
    let body_proof = document_proof_input(document.and_then(|document| document.body.as_ref()));
    let empty_proof = BTreeMap::new();
    for ancestor in ancestors {
        let is_html =
            tree.element(ancestor).parent.is_none() && tree.element(ancestor).tag == "html";
        let level_proof = if is_html {
            &root_proof
        } else if tree.element(ancestor).tag.eq_ignore_ascii_case("body") {
            &body_proof
        } else {
            &empty_proof
        };
        let parent_font_size = if is_html {
            initial_font_state
        } else {
            font_context.parent_font_size
        };
        let ancestor_tag = tree.element(ancestor).tag.to_ascii_lowercase();
        let mut own_font_size = if is_html {
            font_context.root_font_size
        } else if user_agent_inherited_uncertainty(&ancestor_tag, sm::StyleProperty::FontSize) {
            None
        } else {
            font_context.parent_font_size
        };
        for property in inherited_properties() {
            let Some(css_property) = inherited_property_css(property) else {
                continue;
            };
            let font_env = FontInheritanceEnv {
                root_font_size: font_context.root_font_size,
                base_initial_font_size: font_context.base_initial_font_size,
                viewport,
                minimums: font_minimums,
                monospace: property == sm::StyleProperty::FontSize
                    && font_size::only_monospace(&context),
            };
            // A family of the other default size changes a size that counts from it.
            if property == sm::StyleProperty::FontSize
                && context.contains_key(&property)
                && let Some((value, state)) = font_size::refit_inherited(own_font_size, font_env)
                && let Some((inherited, _)) = context.get_mut(&property)
                && !matches!(inherited, sm::StyleValue::Unresolved { .. })
            {
                *inherited = value;
                own_font_size = Some(state);
            }
            let rule_ids = exact_rule_ids(table, tree.table_identity, css_property);
            let set = sm::BuiltCssCandidateSet {
                id: "inherited-value-candidates".into(),
                rule_ids: rule_ids.iter().cloned().collect(),
            };
            let decision = decide_simple(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: ancestor,
                    viewport,
                    color_scheme,
                },
                &set.rule_ids,
                &singleton(css_property),
                None,
                None,
                None,
            );
            let decision = resolve_custom_properties(
                decision,
                property,
                &singleton(css_property),
                ElementCascadeCtx {
                    table,
                    tree,
                    element: ancestor,
                    viewport,
                    color_scheme,
                },
            );
            let mut cascade_proven = false;
            let mut decision = decision;
            if let Decision::Winner { from, .. } = &mut decision
                && (from.syntax == sm::StyleSyntax::UserAgent || from.location.file.is_empty())
            {
                // Neither the style sheet of the browser nor a document element that no
                // source writes is in a file of the model.
                from.location = inherited_initial_source(css_property, tree).location;
            }
            match decision {
                Decision::Absent => {
                    if user_agent_inherited_uncertainty(&ancestor_tag, property) {
                        context.remove(&property);
                    }
                }
                Decision::Unresolved { .. } => {
                    context.remove(&property);
                    if property == sm::StyleProperty::FontSize {
                        own_font_size = None;
                    }
                }
                Decision::Winner { value, from, .. } => match value {
                    sm::StyleValue::Keyword { ref value }
                        if value.eq_ignore_ascii_case("inherit")
                            || value.eq_ignore_ascii_case("unset") => {}
                    sm::StyleValue::Keyword { ref value }
                        if value.eq_ignore_ascii_case("initial") =>
                    {
                        let initial = initial_inherited_value(css_property, viewport);
                        let initial_size = font_size::initial(font_env);
                        if let Some(mut initial) = initial {
                            if property == sm::StyleProperty::FontSize
                                && let Some(state) = initial_size
                            {
                                initial = font_size::pixels(state);
                            }
                            context.insert(property, (initial, from));
                            cascade_proven = true;
                        } else {
                            context.remove(&property);
                        }
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = initial_size;
                        }
                    }
                    value if accepts_style_value(property, &value) => {
                        let reference_font_size = if property == sm::StyleProperty::FontSize {
                            parent_font_size
                        } else {
                            own_font_size
                        };
                        let (computed, font_state) = if property == sm::StyleProperty::FontSize {
                            compute_font_size_inherited(
                                &value,
                                &from,
                                reference_font_size,
                                font_env,
                                0,
                            )
                        } else {
                            let (computed, _) = compute_inherited_value(
                                property,
                                &value,
                                &from,
                                reference_font_size,
                                font_env,
                                0,
                            );
                            (computed, None)
                        };
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = font_state;
                        }
                        // The style sheet of the browser gives the page its first font. What
                        // the page itself says about its document replaces it.
                        cascade_proven = from.syntax != sm::StyleSyntax::UserAgent;
                        context.insert(property, (computed, from));
                    }
                    _ => {
                        context.remove(&property);
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = None;
                        }
                    }
                },
            }
            if !cascade_proven && let Some((proof, from)) = level_proof.get(&property).cloned() {
                // The document evidence is the computed value on exactly this element,
                // so it decides the inherited input whenever the local cascade could not.
                let reference_font_size = if property == sm::StyleProperty::FontSize {
                    parent_font_size
                } else {
                    own_font_size
                };
                let (computed, font_state) = if property == sm::StyleProperty::FontSize {
                    compute_font_size_inherited(&proof, &from, reference_font_size, font_env, 0)
                } else {
                    let (computed, _) = compute_inherited_value(
                        property,
                        &proof,
                        &from,
                        reference_font_size,
                        font_env,
                        0,
                    );
                    (computed, None)
                };
                if matches!(computed, sm::StyleValue::Unresolved { .. }) {
                    context.remove(&property);
                    if property == sm::StyleProperty::FontSize {
                        own_font_size = None;
                    }
                } else {
                    if property == sm::StyleProperty::FontSize {
                        own_font_size = font_state.or(own_font_size);
                    }
                    context.insert(property, (computed, from));
                }
            }
            if property == sm::StyleProperty::FontSize && is_html {
                font_context.root_font_size = own_font_size;
            }
        }
        font_context.parent_font_size = own_font_size;
    }
    (context, font_context)
}

pub(in crate::cascade) enum InheritedSpecified {
    Absent,
    Value(usize, sm::StyleValue),
    MatchParent(usize),
    InheritParent(usize),
    Initial(usize),
    Unknown,
}

pub(in crate::cascade) fn inherited_specified_value(
    element: &sm::Element,
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> InheritedSpecified {
    let mut relevant = None;
    for (index, declaration) in element.style.iter().enumerate() {
        if declaration.property != property {
            continue;
        }
        let state = style_condition_state(declaration.when.as_ref(), viewport, color_scheme);
        if state == Tri::No {
            continue;
        }
        relevant = Some((index, state, declaration.value.clone()));
    }
    let Some((index, state, value)) = relevant else {
        return InheritedSpecified::Absent;
    };
    if state == Tri::Maybe {
        return InheritedSpecified::Unknown;
    }
    match value {
        sm::StyleValue::Unresolved { ref text, .. }
            if property == sm::StyleProperty::FontSize && is_css_math_expression(text) =>
        {
            InheritedSpecified::Value(index, value)
        }
        // An unsupported word-break still overrides an ancestor's break-all. Carry
        // that uncertainty through descendants until a known declaration resets it.
        sm::StyleValue::Unresolved { .. } if property == sm::StyleProperty::WordBreak => {
            InheritedSpecified::Value(index, value)
        }
        sm::StyleValue::Unresolved { .. } => InheritedSpecified::Unknown,
        sm::StyleValue::Keyword { ref value }
            if value.eq_ignore_ascii_case("inherit") || value.eq_ignore_ascii_case("unset") =>
        {
            InheritedSpecified::InheritParent(index)
        }
        sm::StyleValue::Keyword { ref value } if value.eq_ignore_ascii_case("initial") => {
            InheritedSpecified::Initial(index)
        }
        sm::StyleValue::Keyword { ref value }
            if property == sm::StyleProperty::TextAlign
                && value.eq_ignore_ascii_case("match-parent") =>
        {
            InheritedSpecified::MatchParent(index)
        }
        sm::StyleValue::Keyword { ref value }
            if value.eq_ignore_ascii_case("revert")
                || value.eq_ignore_ascii_case("revert-layer") =>
        {
            InheritedSpecified::Unknown
        }
        value if accepts_style_value(property, &value) => InheritedSpecified::Value(index, value),
        _ => InheritedSpecified::Unknown,
    }
}
