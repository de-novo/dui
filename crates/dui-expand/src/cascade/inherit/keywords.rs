//! `inherit`, `initial` and `unset` in declarations written on the element.

use super::computed_math::{ComputedMathContext, evaluate_computed_math_value};
use super::context::{InheritedSpecified, inherited_specified_value};
use super::element_values::ElementValues;
use super::font_state::{FontSizeState, InheritedContext, InheritedFontContext};
use super::properties::{inherited_properties, is_inherited_property};
use super::user_agent::user_agent_inherited_uncertainty;
use crate::cascade::element_ctx::CascadePass;
use crate::cascade::evidence::Tri;
use crate::cascade::media::style_condition_state;
use crate::cascade::text_align::unresolved_match_parent;
use crate::cascade::vector_paint::resolve_vector_paint_current_color;
use crate::cascade::white_space::WrapCascade;
use crate::cascade::{font_size, vector_inheritance};
use dui_core::source_model as sm;
use sm::StyleProperty::{FontSize, Visibility};

/// Why a visibility is unknown, and the declaration that made it so.
type UnresolvedVisibility = (String, sm::StyleSource);

/// What a node inherits from the element around it.
#[derive(Clone, Copy)]
pub(in crate::cascade) struct ParentValues<'a> {
    pub(in crate::cascade) context: &'a InheritedContext,
    pub(in crate::cascade) unresolved_visibility: Option<&'a UnresolvedVisibility>,
    pub(in crate::cascade) fonts: InheritedFontContext,
}

pub(in crate::cascade) fn resolve_inherited_keywords_node(
    node: &mut sm::Node,
    parent: ParentValues<'_>,
    pass: CascadePass<'_>,
    wrapping: &mut WrapCascade<'_>,
) {
    let sm::Node::Element(element) = node else {
        for child in node.children_mut() {
            resolve_inherited_keywords_node(child, parent, pass, wrapping);
        }
        return;
    };
    let mut inheritance = KeywordInheritance::new(element, parent, pass);
    for property in inherited_properties() {
        inheritance.settle(element, property);
    }
    let KeywordInheritance {
        mut values,
        unresolved_visibility,
        ..
    } = inheritance;
    resolve_vector_paint_current_color(element, &values.context);
    wrapping.apply(element, &mut values.context, parent.context);
    compute_calculations(element, &values, pass);
    let own = ParentValues {
        context: &values.context,
        unresolved_visibility: unresolved_visibility.as_ref(),
        fonts: values.child_fonts(),
    };
    for child in &mut element.children {
        resolve_inherited_keywords_node(child, own, pass, wrapping);
    }
}

/// CSS Values and Units 4 §10.11: a calculation computes as far as possible at
/// computed-value time. With the element's font size now final, evaluate length
/// calculations on every non-inherited length property: `em` against the element's own
/// font, `rem` against the root font, viewport units against the proven viewport. A
/// percentage stays symbolic because its basis is layout information.
fn compute_calculations(element: &mut sm::Element, values: &ElementValues, pass: CascadePass<'_>) {
    let context = ComputedMathContext {
        em_px: values.own_font_size.map(|font| font.specified),
        percent_px: None,
        root_px: values.root_font_size.map(|root| root.specified),
        viewport: pass.tree.length_viewport(pass.viewport),
    };
    for declaration in &mut element.style {
        let applies = || {
            style_condition_state(declaration.when.as_ref(), pass.viewport, pass.color_scheme)
                != Tri::No
        };
        if !is_inherited_property(declaration.property) && applies() {
            evaluate_computed_math_value(&mut declaration.value, &context);
        }
    }
}

fn inherit_unresolved(reason: &str) -> sm::StyleValue {
    sm::StyleValue::Unresolved {
        text: "inherit".into(),
        reason: reason.into(),
        refinement: None,
    }
}

fn inherited_declaration(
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

/// One element whose inherited properties are settled in turn.
struct KeywordInheritance<'a> {
    parent: ParentValues<'a>,
    pass: CascadePass<'a>,
    values: ElementValues,
    unresolved_visibility: Option<UnresolvedVisibility>,
    in_drawing: bool,
}

impl<'a> KeywordInheritance<'a> {
    fn new(element: &sm::Element, parent: ParentValues<'a>, pass: CascadePass<'a>) -> Self {
        let tag = element.tag.to_ascii_lowercase();
        let mut context = parent.context.clone();
        for property in inherited_properties() {
            if user_agent_inherited_uncertainty(&tag, property) {
                context.remove(&property);
            }
        }
        Self {
            parent,
            pass,
            values: ElementValues::new(&tag, tag == "html", context, parent.fonts, pass),
            unresolved_visibility: parent.unresolved_visibility.cloned(),
            in_drawing: pass
                .of(element)
                .is_some_and(|ctx| ctx.tree.element(ctx.element).namespace.is_svg()),
        }
    }

    fn settle(&mut self, element: &mut sm::Element, property: sm::StyleProperty) {
        let CascadePass {
            viewport,
            color_scheme,
            ..
        } = self.pass;
        match inherited_specified_value(element, property, viewport, color_scheme) {
            InheritedSpecified::Absent => self.absent(element, property),
            InheritedSpecified::Unknown => {
                self.values.forget(property);
                if property == Visibility {
                    self.unresolved_visibility = self.unresolved_visibility_of(element);
                }
            }
            InheritedSpecified::MatchParent(index) => {
                element.style[index].value = unresolved_match_parent();
                self.values.context.remove(&property);
            }
            InheritedSpecified::Value(index, value) => {
                self.declared(&mut element.style[index], value);
            }
            InheritedSpecified::InheritParent(index) => self.inherit(&mut element.style[index]),
            InheritedSpecified::Initial(index) => self.initial(&mut element.style[index]),
        }
    }

    /// Inherited properties have the parent's computed value when no declaration applies to
    /// this element (CSS Cascade inherit-defaulting). Materialize only a concretely proven
    /// parent value, or an unresolved value when a parent's relative length could not be
    /// resolved.
    fn absent(&mut self, element: &mut sm::Element, property: sm::StyleProperty) {
        let Some((mut value, from)) = self.values.context.get(&property).cloned() else {
            if property == Visibility
                && let Some((reason, from)) = self.parent.unresolved_visibility
            {
                let value = inherit_unresolved(reason);
                let declaration = inherited_declaration(property, value, from.clone());
                element.style.push(declaration);
            }
            return;
        };
        if font_size::computed_by_layout(property, &value) {
            return;
        }
        let mut declaration = inherited_declaration(property, value.clone(), from.clone());
        if property == FontSize {
            if matches!(value, sm::StyleValue::Unresolved { .. }) {
                self.values.set_font_size(None);
            } else if let Some((refitted, size)) =
                font_size::refit_inherited(self.values.own_font_size, self.values.env(property))
            {
                value = refitted;
                declaration.value = value.clone();
                self.values.set_font_size(Some(size));
            }
            declaration.font_size_evidence = self.font_size_evidence();
        }
        declaration.provenance = vector_inheritance::recorded(property, self.in_drawing)
            .then_some(sm::StyleDeclarationProvenance::Inherited);
        element.style.push(declaration);
        self.values.context.insert(property, (value, from));
    }

    fn font_size_evidence(&self) -> Option<sm::FontSizeEvidence> {
        self.values.own_font_size.map(FontSizeState::evidence)
    }

    fn unresolved_visibility_of(&self, element: &sm::Element) -> Option<UnresolvedVisibility> {
        let CascadePass {
            viewport,
            color_scheme,
            ..
        } = self.pass;
        let declaration = element.style.iter().rev().find(|declaration| {
            declaration.property == Visibility
                && style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                    != Tri::No
        })?;
        let reason = match &declaration.value {
            sm::StyleValue::Unresolved { reason, .. } => reason.clone(),
            _ => "Inherited visibility is unresolved".into(),
        };
        Some((reason, declaration.from.clone()))
    }

    fn declared(&mut self, declaration: &mut sm::StyleDeclaration, value: sm::StyleValue) {
        let property = declaration.property;
        let env = self.values.env(property);
        let (computed, font_size) =
            (self.values).computed(property, &value, &declaration.from, env);
        let absolute = matches!(
            property,
            sm::StyleProperty::BorderSpacing | sm::StyleProperty::TextShadow
        ) && computed != value
            && !matches!(computed, sm::StyleValue::Unresolved { .. });
        // Font-size keywords have no independent meaning in the layout engine. CSS Fonts
        // computes them to absolute lengths, and a length calculation computes to one as far
        // as its references are proven (CSS Values 4 §10.11), so keep that computed length
        // in the winning declaration as well as in the inheritance context. Relative length
        // forms stay as written here; the audit reads their specified/computed evidence.
        let computed_size = property == FontSize
            && matches!(
                value,
                sm::StyleValue::Keyword { .. } | sm::StyleValue::LengthExpression { .. }
            );
        // A computed stroke length applies to the declaring drawing too.
        // Leave a percentage or other symbolic term for its layout context.
        let stroke_math = matches!(
            property,
            sm::StyleProperty::StrokeWidth | sm::StyleProperty::StrokeDashOffset
        ) && matches!(value, sm::StyleValue::LengthExpression { .. })
            && matches!(
                computed,
                sm::StyleValue::Length {
                    unit: sm::LengthUnit::Px,
                    ..
                }
            );
        if absolute || computed_size || stroke_math {
            declaration.value = computed.clone();
        }
        if property == FontSize {
            self.values.set_font_size(font_size);
            declaration.font_size_evidence = self.font_size_evidence();
        }
        let from = declaration.from.clone();
        self.values.context.insert(property, (computed, from));
        self.visibility_is_known(property);
    }

    fn visibility_is_known(&mut self, property: sm::StyleProperty) {
        if property == Visibility {
            self.unresolved_visibility = None;
        }
    }

    fn inherit(&mut self, declaration: &mut sm::StyleDeclaration) {
        let property = declaration.property;
        let Some((mut value, from)) = self.parent.context.get(&property).cloned() else {
            if property == Visibility
                && let Some((reason, _)) = self.parent.unresolved_visibility
            {
                declaration.value = inherit_unresolved(reason);
            }
            return self.values.forget(property);
        };
        if font_size::computed_by_layout(property, &value) {
            // Layout reads `inherit` from the parent's computed value.
            if property == FontSize {
                self.values.own_font_size = None;
            }
            self.values.context.insert(property, (value, from));
            return;
        }
        if property == FontSize {
            let parent = self.values.parent_font_size;
            let size = if matches!(value, sm::StyleValue::Unresolved { .. }) {
                None
            } else if let Some((refitted, size)) =
                font_size::refit_inherited(parent, self.values.env(property))
            {
                value = refitted;
                Some(size)
            } else {
                parent
            };
            self.values.set_font_size(size);
            declaration.font_size_evidence = self.font_size_evidence();
        }
        declaration.value = value.clone();
        self.values.context.insert(property, (value, from));
        self.visibility_is_known(property);
    }

    fn initial(&mut self, declaration: &mut sm::StyleDeclaration) {
        let property = declaration.property;
        let env = self.values.env(property);
        if let Some(value) = self.values.set_initial(property, &declaration.from, env) {
            declaration.value = value;
            self.visibility_is_known(property);
        }
        if property == FontSize {
            declaration.font_size_evidence = self.font_size_evidence();
        }
    }
}
