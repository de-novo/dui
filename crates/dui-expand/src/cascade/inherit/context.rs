//! The inherited values of each element, from the document element down.

use super::element_values::ElementValues;
use super::font_size::is_css_math_expression;
use super::font_state::{
    FontInheritanceEnv, FontSizeState, InheritedContext, InheritedFontContext,
};
use super::initial::{
    document_element_inherited_values, inherited_initial_source, initial_inherited_value,
};
use super::properties::inherited_properties;
use super::user_agent::user_agent_inherited_uncertainty;
use crate::cascade::candidates::Candidates;
use crate::cascade::decide_simple::decide_simple;
use crate::cascade::element_ctx::{CascadePass, ElementCascadeCtx};
use crate::cascade::element_tree::{ElementRecord, ElementTree};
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

/// The default font sizes of the user agent.
#[derive(Clone, Copy)]
pub(in crate::cascade) struct UserAgentFonts {
    pub(in crate::cascade) base_initial_font_size: f64,
    pub(in crate::cascade) font_minimums: Option<sm::FontSizeMinimums>,
}

/// The inherited values the parent of `root` passes down, from walking the real ancestor
/// chain of the component root (document shell and mount ancestors).
pub(in crate::cascade) fn inherited_context(
    root: &sm::Node,
    source_model: &sm::SourceModel,
    pass: CascadePass<'_>,
    user_agent: UserAgentFonts,
) -> (InheritedContext, InheritedFontContext) {
    let UserAgentFonts {
        base_initial_font_size,
        font_minimums,
    } = user_agent;
    let root_size = initial_root_font_size(source_model, pass.viewport, base_initial_font_size);
    let root_font_size =
        FontSizeState::new(root_size, false, font_minimums).map(|state| FontSizeState {
            keyword: ((state.specified - 16.0).abs() <= 1e-9)
                .then_some(dui_core::font_size::MEDIUM),
            ..state
        });
    let mut fonts = InheritedFontContext {
        base_initial_font_size,
        root_font_size,
        parent_font_size: root_font_size,
        font_minimums,
    };
    // An applicable unknown author sheet may declare any inherited property on any
    // ancestor, so the initial value seeded at the root is not proven while one applies.
    let unknown_sheets_apply =
        !applicable_unknown_sheets(pass.table, pass.viewport, pass.color_scheme).is_empty();
    let mut context = initial_context(pass, root_font_size, unknown_sheets_apply);
    let document = (source_model.document_style.as_ref()).filter(|_| !unknown_sheets_apply);
    let proofs = DocumentProofs::new(document, pass);
    for ancestor in ancestors(root, pass.tree) {
        let element = pass.tree.element(ancestor);
        let is_html = element.parent.is_none() && element.tag == "html";
        let ancestor = Ancestor {
            ctx: pass.at(ancestor),
            tag: element.tag.to_ascii_lowercase(),
            proofs: proofs.on(element, is_html),
        };
        let mut values = ElementValues::new(&ancestor.tag, is_html, context, fonts, pass.viewport);
        for property in inherited_properties() {
            if let Some(css_property) = inherited_property_css(property) {
                ancestor.settle(property, css_property, &mut values);
            }
        }
        fonts = values.child_fonts();
        context = values.context;
    }
    (context, fonts)
}

/// Sparse inherited properties stay absent until a declaration supplies them. The vector
/// paint family is sparse because the initial fill and stroke behavior belongs to SVG
/// content, and seeding it at the document root would attach ten meaningless paint
/// declarations to every HTML element. Simple styles are sparse as a class: a table row says
/// nothing about where the initial value would be visible.
fn is_sparse(property: sm::StyleProperty, css_property: &str) -> bool {
    property.simple().is_some()
        || matches!(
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
}

/// The initial values the document element starts from.
fn initial_context(
    pass: CascadePass<'_>,
    root_font_size: Option<FontSizeState>,
    unknown_sheets_apply: bool,
) -> InheritedContext {
    let mut context = BTreeMap::new();
    for property in inherited_properties() {
        let Some(css_property) = inherited_property_css(property) else {
            continue;
        };
        if is_sparse(property, css_property) {
            continue;
        }
        let initial = if property == sm::StyleProperty::FontSize {
            root_font_size.map(font_size::pixels)
        } else {
            initial_inherited_value(css_property, pass.viewport)
        };
        let Some(mut value) = initial else {
            continue;
        };
        if unknown_sheets_apply {
            value = sm::StyleValue::Unresolved {
                text: format!("{css_property}: initial"),
                reason: UNREADABLE_STYLESHEET_REASON.into(),
                refinement: None,
            };
        }
        let source = inherited_initial_source(css_property, pass.tree);
        context.insert(property, (value, source));
    }
    context
}

/// The elements around `root`, outermost first.
fn ancestors(root: &sm::Node, tree: &ElementTree) -> Vec<usize> {
    let recorded = match root {
        sm::Node::Element(element) => tree.by_id.get(&element.id),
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
        | sm::Node::Placeholder(_) => None,
    };
    let parent = match recorded {
        Some(index) => tree.element(*index).parent,
        None => (tree.elements.iter())
            .position(|element| element.tag == "body")
            .or_else(|| (!tree.elements.is_empty()).then_some(0)),
    };
    let mut ancestors: Vec<usize> =
        std::iter::successors(parent, |index| tree.element(*index).parent)
            .take(33)
            .collect();
    ancestors.reverse();
    ancestors
}

type ProvenValues = BTreeMap<sm::StyleProperty, (sm::StyleValue, sm::StyleSource)>;

/// `documentStyle.root` and `documentStyle.body` are extraction-proven computed values
/// effective on exactly those document elements (CSS Cascade 5 §7.2 passes the computed
/// value down). Where the local cascade re-derivation cannot decide that same element, the
/// document proof is the inheritance input; a locally proven winner still wins. An applicable
/// unknown author sheet may redeclare any inherited property on the document elements, so no
/// extraction-time proof of their computed values can be trusted while one applies.
struct DocumentProofs {
    root: ProvenValues,
    body: ProvenValues,
    none: ProvenValues,
}

impl DocumentProofs {
    fn new(document: Option<&sm::DocumentStyle>, pass: CascadePass<'_>) -> Self {
        let values = |style: Option<&sm::DocumentElementStyle>| {
            document_element_inherited_values(style, pass.viewport, pass.color_scheme)
        };
        Self {
            root: values(document.and_then(|document| document.root.as_ref())),
            body: values(document.and_then(|document| document.body.as_ref())),
            none: BTreeMap::new(),
        }
    }

    fn on(&self, element: &ElementRecord, is_html: bool) -> &ProvenValues {
        if is_html {
            &self.root
        } else if element.tag.eq_ignore_ascii_case("body") {
            &self.body
        } else {
            &self.none
        }
    }
}

/// One element around the component root.
struct Ancestor<'a> {
    ctx: ElementCascadeCtx<'a>,
    tag: String,
    proofs: &'a ProvenValues,
}

impl Ancestor<'_> {
    fn settle(
        &self,
        property: sm::StyleProperty,
        css_property: &'static str,
        values: &mut ElementValues,
    ) {
        let env = values.env(property);
        if property == sm::StyleProperty::FontSize {
            refit_font_size(values, env);
        }
        let decision = self.decide(property, css_property);
        if self.apply(decision, property, values, env) {
            return;
        }
        if let Some((proof, from)) = self.proofs.get(&property) {
            // The document evidence is the computed value on exactly this element,
            // so it decides the inherited input whenever the local cascade could not.
            let (computed, font_size) = values.computed(property, proof, from, env);
            if matches!(computed, sm::StyleValue::Unresolved { .. }) {
                values.forget(property);
                return;
            }
            if property == sm::StyleProperty::FontSize {
                values.set_font_size(font_size.or(values.own_font_size));
            }
            values.context.insert(property, (computed, from.clone()));
        }
    }

    fn decide(&self, property: sm::StyleProperty, css_property: &'static str) -> Decision {
        let ctx = self.ctx;
        let rule_ids = exact_rule_ids(ctx.table, ctx.tree.table_identity, css_property);
        let set = sm::BuiltCssCandidateSet {
            id: "inherited-value-candidates".into(),
            rule_ids: rule_ids.iter().cloned().collect(),
        };
        let names = singleton(css_property);
        let decision = decide_simple(ctx, Candidates::listed(&set.rule_ids, &names));
        let mut decision = resolve_custom_properties(decision, property, &names, ctx);
        if let Decision::Winner { from, .. } = &mut decision
            && (from.syntax == sm::StyleSyntax::UserAgent || from.location.file.is_empty())
        {
            // Neither the style sheet of the browser nor a document element that no
            // source writes is in a file of the model.
            from.location = inherited_initial_source(css_property, ctx.tree).location;
        }
        decision
    }

    /// Whether the page's own cascade proves the value.
    fn apply(
        &self,
        decision: Decision,
        property: sm::StyleProperty,
        values: &mut ElementValues,
        env: FontInheritanceEnv,
    ) -> bool {
        let (value, from) = match decision {
            Decision::Winner { value, from, .. } => (value, from),
            Decision::Unresolved { .. } => {
                values.forget(property);
                return false;
            }
            Decision::Absent => {
                if user_agent_inherited_uncertainty(&self.tag, property) {
                    values.context.remove(&property);
                }
                return false;
            }
        };
        let is_keyword = |name: &str| matches!(&value, sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case(name));
        if is_keyword("inherit") || is_keyword("unset") {
            return false;
        }
        if is_keyword("initial") {
            return values.set_initial(property, &from, env).is_some();
        }
        if !accepts_style_value(property, &value) {
            values.forget(property);
            return false;
        }
        let (computed, font_size) = values.computed(property, &value, &from, env);
        if property == sm::StyleProperty::FontSize {
            values.set_font_size(font_size);
        }
        // The style sheet of the browser gives the page its first font. What the page
        // itself says about its document replaces it.
        let proven = from.syntax != sm::StyleSyntax::UserAgent;
        values.context.insert(property, (computed, from));
        proven
    }
}

/// A family of the other default size changes a size that counts from it.
fn refit_font_size(values: &mut ElementValues, env: FontInheritanceEnv) {
    let property = sm::StyleProperty::FontSize;
    if let Some((inherited, _)) = values.context.get_mut(&property)
        && !matches!(inherited, sm::StyleValue::Unresolved { .. })
        && let Some((value, state)) = font_size::refit_inherited(values.own_font_size, env)
    {
        *inherited = value;
        values.set_font_size(Some(state));
    }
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
