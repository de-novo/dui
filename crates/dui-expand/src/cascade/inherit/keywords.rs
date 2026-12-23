//! `inherit`, `initial` and `unset` in declarations written on the element.

use super::computed_math::{ComputedMathContext, evaluate_computed_math_value};
use super::context::{InheritedSpecified, inherited_specified_value};
use super::font_size::compute_font_size_inherited;
use super::font_state::{
    FontInheritanceEnv, FontSizeState, InheritedContext, InheritedFontContext,
};
use super::initial::initial_inherited_value;
use super::properties::{inherited_properties, is_inherited_property};
use super::user_agent::user_agent_inherited_uncertainty;
use super::value::compute_inherited_value;
use crate::cascade::evidence::Tri;
use crate::cascade::media::style_condition_state;
use crate::cascade::property_names::inherited_property_css;
use crate::cascade::text_align::unresolved_match_parent;
use crate::cascade::vector_paint::resolve_vector_paint_current_color;
use crate::cascade::white_space::WrapCascade;
use crate::cascade::{font_size, vector_inheritance};
use crate::options::Viewport;
use dui_core::source_model as sm;

pub(in crate::cascade) fn resolve_inherited_keywords_node(
    node: &mut sm::Node,
    parent_context: &InheritedContext,
    parent_unresolved_visibility: Option<&(String, sm::StyleSource)>,
    font_context: InheritedFontContext,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    wrapping: &mut WrapCascade,
) {
    match node {
        sm::Node::Element(element) => {
            let mut context = parent_context.clone();
            let mut child_unresolved_visibility = parent_unresolved_visibility.cloned();
            let tag_lower = element.tag.to_ascii_lowercase();
            let is_html = tag_lower == "html";
            let initial_font_state = font_size::initial(FontInheritanceEnv {
                root_font_size: font_context.root_font_size,
                base_initial_font_size: font_context.base_initial_font_size,
                viewport,
                minimums: font_context.font_minimums,
                monospace: false,
            });
            for property in inherited_properties() {
                if user_agent_inherited_uncertainty(&tag_lower, property) {
                    context.remove(&property);
                }
            }
            let parent_font_size = if is_html {
                initial_font_state
            } else {
                font_context.parent_font_size
            };
            let mut root_font_size = font_context.root_font_size;
            let mut own_font_size = if is_html {
                font_context.root_font_size
            } else if user_agent_inherited_uncertainty(&tag_lower, sm::StyleProperty::FontSize) {
                None
            } else {
                font_context.parent_font_size
            };
            for property in inherited_properties() {
                let font_env = FontInheritanceEnv {
                    root_font_size,
                    base_initial_font_size: font_context.base_initial_font_size,
                    viewport,
                    minimums: font_context.font_minimums,
                    monospace: property == sm::StyleProperty::FontSize
                        && font_size::only_monospace(&context),
                };
                match inherited_specified_value(element, property, viewport, color_scheme) {
                    InheritedSpecified::Absent => {
                        // Inherited properties have the parent's computed value when no
                        // declaration applies to this element (CSS Cascade inherit-
                        // defaulting). Materialize only a concretely proven parent value,
                        // or an unresolved value when a parent's relative length could not
                        // be resolved.
                        if let Some((mut value, from)) = context.get(&property).cloned() {
                            if font_size::computed_by_layout(property, &value) {
                                continue;
                            }
                            if property == sm::StyleProperty::FontSize {
                                if matches!(value, sm::StyleValue::Unresolved { .. }) {
                                    own_font_size = None;
                                } else if let Some((refitted, state)) =
                                    font_size::refit_inherited(own_font_size, font_env)
                                {
                                    value = refitted;
                                    own_font_size = Some(state);
                                }
                            }
                            element.style.push(sm::StyleDeclaration {
                                important: None,
                                property,
                                value: value.clone(),
                                when: None,
                                provenance: vector_inheritance::recorded(property)
                                    .then_some(sm::StyleDeclarationProvenance::Inherited),
                                cascade: None,
                                font_size_evidence: (property == sm::StyleProperty::FontSize)
                                    .then(|| own_font_size.map(FontSizeState::evidence))
                                    .flatten(),
                                from: from.clone(),
                            });
                            context.insert(property, (value, from));
                        } else if property == sm::StyleProperty::Visibility
                            && let Some((reason, from)) = parent_unresolved_visibility
                        {
                            element.style.push(sm::StyleDeclaration {
                                important: None,
                                property,
                                value: sm::StyleValue::Unresolved {
                                    text: "inherit".into(),
                                    reason: reason.clone(),
                                    refinement: None,
                                },
                                when: None,
                                provenance: None,
                                cascade: None,
                                font_size_evidence: None,
                                from: from.clone(),
                            });
                        }
                    }
                    InheritedSpecified::Unknown => {
                        context.remove(&property);
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = None;
                        }
                        if property == sm::StyleProperty::Visibility {
                            child_unresolved_visibility = element
                                .style
                                .iter()
                                .rev()
                                .find(|declaration| {
                                    declaration.property == sm::StyleProperty::Visibility
                                        && style_condition_state(
                                            declaration.when.as_ref(),
                                            viewport,
                                            color_scheme,
                                        ) != Tri::No
                                })
                                .map(|declaration| {
                                    let reason = match &declaration.value {
                                        sm::StyleValue::Unresolved { reason, .. } => reason.clone(),
                                        _ => "Inherited visibility is unresolved".into(),
                                    };
                                    (reason, declaration.from.clone())
                                });
                        }
                    }
                    InheritedSpecified::MatchParent(index) => {
                        if let Some(declaration) = element.style.get_mut(index) {
                            declaration.value = unresolved_match_parent();
                        }
                        context.remove(&property);
                    }
                    InheritedSpecified::Value(index, value) => {
                        let from = element.style[index].from.clone();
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
                        if matches!(
                            property,
                            sm::StyleProperty::BorderSpacing | sm::StyleProperty::TextShadow
                        ) && computed != value
                            && !matches!(computed, sm::StyleValue::Unresolved { .. })
                            && let Some(declaration) = element.style.get_mut(index)
                        {
                            declaration.value = computed.clone();
                        }
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = font_state;
                            // Font-size keywords have no independent meaning in the layout
                            // engine. CSS Fonts computes them to absolute lengths, so keep
                            // that computed length in the winning declaration as well as in
                            // the inheritance context. Relative length forms stay as written
                            // here; the audit reads their specified/computed evidence.
                            if let Some(declaration) = element.style.get_mut(index) {
                                // A length calculation computes to an absolute length
                                // at computed-value time as far as its references are
                                // proven (CSS Values 4 §10.11), so keep that computed
                                // form in the winning declaration just like a keyword's.
                                if matches!(
                                    value,
                                    sm::StyleValue::Keyword { .. }
                                        | sm::StyleValue::LengthExpression { .. }
                                ) {
                                    declaration.value = computed.clone();
                                }
                                declaration.font_size_evidence =
                                    font_state.map(FontSizeState::evidence);
                            }
                        }
                        context.insert(property, (computed, from));
                        if property == sm::StyleProperty::Visibility {
                            child_unresolved_visibility = None;
                        }
                    }
                    InheritedSpecified::InheritParent(index) => {
                        if let Some((mut value, from)) = parent_context.get(&property).cloned() {
                            if font_size::computed_by_layout(property, &value) {
                                // Layout reads `inherit` from the parent's computed value.
                                if property == sm::StyleProperty::FontSize {
                                    own_font_size = None;
                                }
                                context.insert(property, (value, from));
                                continue;
                            }
                            if property == sm::StyleProperty::FontSize {
                                own_font_size =
                                    if matches!(value, sm::StyleValue::Unresolved { .. }) {
                                        None
                                    } else if let Some((refitted, state)) =
                                        font_size::refit_inherited(parent_font_size, font_env)
                                    {
                                        value = refitted;
                                        Some(state)
                                    } else {
                                        parent_font_size
                                    };
                            }
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.value = value.clone();
                                if property == sm::StyleProperty::FontSize {
                                    declaration.font_size_evidence =
                                        own_font_size.map(FontSizeState::evidence);
                                }
                            }
                            context.insert(property, (value, from));
                            if property == sm::StyleProperty::Visibility {
                                child_unresolved_visibility = None;
                            }
                        } else if property == sm::StyleProperty::Visibility
                            && let Some((reason, _)) = parent_unresolved_visibility
                        {
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.value = sm::StyleValue::Unresolved {
                                    text: "inherit".into(),
                                    reason: reason.clone(),
                                    refinement: None,
                                };
                            }
                            context.remove(&property);
                        } else {
                            context.remove(&property);
                            if property == sm::StyleProperty::FontSize {
                                own_font_size = None;
                            }
                        }
                    }
                    InheritedSpecified::Initial(index) => {
                        let initial = inherited_property_css(property).and_then(|css_property| {
                            initial_inherited_value(css_property, viewport)
                        });
                        let initial_size = font_size::initial(font_env);
                        let initial = match initial_size {
                            Some(state) if property == sm::StyleProperty::FontSize => {
                                initial.map(|_| font_size::pixels(state))
                            }
                            _ => initial,
                        };
                        if let Some(value) = initial {
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.value = value.clone();
                                context.insert(property, (value, declaration.from.clone()));
                            }
                            if property == sm::StyleProperty::Visibility {
                                child_unresolved_visibility = None;
                            }
                        } else {
                            context.remove(&property);
                        }
                        if property == sm::StyleProperty::FontSize {
                            own_font_size = initial_size;
                            if let Some(declaration) = element.style.get_mut(index) {
                                declaration.font_size_evidence =
                                    initial_size.map(FontSizeState::evidence);
                            }
                        }
                    }
                }
                if property == sm::StyleProperty::FontSize && is_html {
                    root_font_size = own_font_size;
                }
            }
            resolve_vector_paint_current_color(element, &context);
            wrapping.apply(
                element,
                &mut context,
                parent_context,
                viewport,
                color_scheme,
            );
            // CSS Values and Units 4 §10.11: a calculation computes as far as
            // possible at computed-value time. With the element's font size now
            // final, evaluate length calculations on every non-inherited length
            // property: `em` against the element's own font, `rem` against the
            // root font, viewport units against the proven viewport. A percentage
            // stays symbolic because its basis is layout information.
            let math_context = ComputedMathContext {
                em_px: own_font_size.map(|font| font.specified),
                percent_px: None,
                root_px: root_font_size.map(|root| root.specified),
                viewport,
            };
            for declaration in &mut element.style {
                if is_inherited_property(declaration.property)
                    || style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                        == Tri::No
                {
                    continue;
                }
                evaluate_computed_math_value(&mut declaration.value, &math_context);
            }
            let child_font_context = InheritedFontContext {
                base_initial_font_size: font_context.base_initial_font_size,
                root_font_size,
                parent_font_size: own_font_size,
                font_minimums: font_context.font_minimums,
            };
            for child in &mut element.children {
                resolve_inherited_keywords_node(
                    child,
                    &context,
                    child_unresolved_visibility.as_ref(),
                    child_font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    resolve_inherited_keywords_node(
                        child,
                        parent_context,
                        parent_unresolved_visibility,
                        font_context,
                        viewport,
                        color_scheme,
                        wrapping,
                    );
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                resolve_inherited_keywords_node(
                    child,
                    parent_context,
                    parent_unresolved_visibility,
                    font_context,
                    viewport,
                    color_scheme,
                    wrapping,
                );
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}
