//! Inline styles of the values the model composes from several CSS properties.
//!
//! `transform`, `translate`, `rotate` and `scale` are one model transform, the five
//! border-image longhands are one border image, and the five `-webkit-mask-box-image`
//! longhands are one mask border. Each of those CSS properties cascades on
//! its own: an inline style that sets one of them leaves the others to the stylesheet
//! (CSS Cascade 5 §6). So the inline declarations and the rule winners meet here, one CSS
//! property at a time, before the value is composed.
//!
//! Extraction and style-object expansion keep the inline declarations in the source text of
//! the model declaration, in the order they were written.

use super::animation_override::{animation_uncertainty_decision, css_animation_may_override};
use super::background;
use super::contribution::contribution;
use super::css_wide::{Declared, css_initial_decision, explicit_inherit_decision};
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::rule_lookup::{exact_rule_ids, singleton};
use super::transform::{
    compose_transform_decisions, independent_transform_property_decision,
    initial_transform_none_decision, motion_path_present, resolve_transform_inherit,
};
use super::user_agent::{
    important_element_attached_challenger, winner_is_important, winner_is_user_agent_important,
};
use super::value_text::css_wide_keyword_name;
use crate::cascade::{border_image, composed};
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

const COMPOSED: [P; 3] = [P::Transform, P::BorderImage, P::MaskBorder];

/// Whether this pass composes the declaration. An inline style keeps its CSS text, which
/// ends in `;`, and knows its importance. The source text of an object literal is not CSS, a
/// presentation attribute is a rule of the cascade, and a value that is unresolved for a
/// reason of its own stays that way.
pub(super) fn settles(declaration: &sm::StyleDeclaration) -> bool {
    COMPOSED.contains(&declaration.property)
        && is_inline(declaration, declaration.property)
        && declaration.important.is_some()
        && declaration.from.text.trim_end().ends_with(';')
        && !matches!(
            &declaration.value,
            V::Unresolved { reason, .. }
                if reason == dui_css::border_image::UNORDERED_SHORTHAND
                    || reason == dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON
                    || reason == crate::runtime::style_input::UNKNOWN_INLINE_INPUT
        )
}

fn is_inline(declaration: &sm::StyleDeclaration, property: P) -> bool {
    declaration.property == property
        && declaration.from.syntax == sm::StyleSyntax::Inline
        && declaration.when.is_none()
}

/// The inline declarations as two rules, normal and important, which never share a rank.
#[derive(Clone, Debug, serde::Serialize)]
pub(super) struct InlineRules {
    normal: sm::BuiltCssRule,
    important: sm::BuiltCssRule,
    source: sm::StyleSource,
}

impl InlineRules {
    /// `None` when the element has no such inline declaration, or when its text does not
    /// tell what was declared in which order.
    fn read(element: &sm::Element, property: P) -> Option<Self> {
        let mut rules = Self {
            normal: empty_rule(false),
            important: empty_rule(true),
            source: sm::StyleSource {
                syntax: sm::StyleSyntax::Inline,
                text: String::new(),
                location: element.location.clone(),
            },
        };
        let mut found = false;
        // One `border` declaration can be on the element once per longhand it resets.
        let mut last: Option<&sm::StyleSource> = None;
        for declaration in element.style.iter().filter(|d| is_inline(d, property)) {
            if !settles(declaration) {
                return None;
            }
            if last == Some(&declaration.from) {
                continue;
            }
            last = Some(&declaration.from);
            found = true;
            for text in dui_css::split_declarations(&declaration.from.text) {
                let text = text.trim().trim_end_matches(';');
                if text.is_empty() {
                    continue;
                }
                let (name, value) = text.split_once(':')?;
                let name = dui_css::supports::declaration_property_name(name.trim())?;
                let (value, importance) =
                    dui_css::syntax::split_declaration_importance(value.trim());
                let important = importance == Some(true);
                let from = sm::StyleSource {
                    text: format!("{text};"),
                    ..declaration.from.clone()
                };
                let expanded = dui_css::expand_declaration(&name, value, important, from);
                if dui_css::properties::composition_input(&name) != Some(property) {
                    return None;
                }
                if !rules.source.text.is_empty() {
                    rules.source.text.push(' ');
                }
                rules.source.text.push_str(&format!("{text};"));
                rules.source.location = declaration.from.location.clone();
                if dui_css::legacy::invalid_declaration(&name, value) {
                    continue;
                }
                let rule = if important {
                    &mut rules.important
                } else {
                    &mut rules.normal
                };
                rule.declarations.push(expanded);
            }
        }
        found.then_some(rules)
    }

    fn all_important(&self) -> bool {
        self.normal.declarations.is_empty() && !self.important.declarations.is_empty()
    }

    /// The inline winner of one longhand, with its importance.
    fn winner(&self, css_property: &str) -> Option<(Decision, bool)> {
        let properties = singleton(css_property);
        [(&self.important, true), (&self.normal, false)]
            .into_iter()
            .find_map(|(rule, important)| {
                let found = contribution(rule, &properties, None)?;
                Some((
                    Decision::Winner {
                        value: found.value.into_owned(),
                        from: found.from.clone(),
                        rule_id: rule.id.clone(),
                        declaration_css_property: found.declaration_css_property.to_owned(),
                    },
                    important,
                ))
            })
    }
}

/// Inline transform evidence used by descendants. A composed model list cannot
/// tell us which operations came from which CSS property.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub(super) enum TransformInput {
    #[default]
    Absent,
    Unknown,
    Rules(Box<InlineRules>),
}

impl TransformInput {
    pub(super) fn read(element: &sm::Element) -> Self {
        let mut properties = element
            .style
            .iter()
            .filter(|entry| {
                entry.property == P::Transform && entry.from.syntax == sm::StyleSyntax::Inline
            })
            .peekable();
        if properties.peek().is_none() {
            return Self::Absent;
        }
        if properties.any(|entry| !settles(entry)) {
            return Self::Unknown;
        }
        InlineRules::read(element, P::Transform)
            .map_or(Self::Unknown, |rules| Self::Rules(Box::new(rules)))
    }

    /// The ordered declarations include their names and importance. Unknown
    /// input differs from a proven absence, even for the same matched rules.
    pub(super) fn signature(&self) -> Option<&str> {
        match self {
            Self::Absent => None,
            Self::Unknown => Some(""),
            Self::Rules(rules) => Some(&rules.source.text),
        }
    }

    pub(super) fn part(&self, sheets: Sheets<'_>, name: &str) -> Decision {
        let inline = match self {
            Self::Absent => None,
            Self::Unknown => {
                return super::evidence::unproven("unproven inline transform declarations");
            }
            Self::Rules(rules) => Some(rules.as_ref()),
        };
        decide(inline, P::Transform, name, Some(sheets))
    }
}

const INLINE_RULE: &str = "inline-style";

fn empty_rule(important: bool) -> sm::BuiltCssRule {
    sm::BuiltCssRule {
        id: INLINE_RULE.into(),
        selector: String::new(),
        selector_ast: sm::CssSelectorAst::default(),
        specificity: [0, 0, 0],
        source_order: 0,
        layer: None,
        important,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: Vec::new(),
        declarations: Vec::new(),
    }
}

/// The rule table around the element, when there is one.
#[derive(Clone, Copy)]
pub(super) struct Sheets<'a> {
    pub(super) ctx: ElementCascadeCtx<'a>,
    pub(super) settled_execution: bool,
}

/// Whether an element-attached declaration beats the decision of the rule table
/// (CSS Cascade 5 §6.1).
pub(super) fn inline_wins(
    ctx: ElementCascadeCtx<'_>,
    decision: &Decision,
    candidates: &super::evidence::CandidateRuleIds,
    css_property: &str,
    inline_important: bool,
) -> bool {
    let (table, table_id) = (ctx.table, ctx.tree.table_identity);
    match decision {
        Decision::Absent => true,
        Decision::Winner { .. } => {
            !winner_is_important(table, table_id, decision)
                || (inline_important && !winner_is_user_agent_important(table, table_id, decision))
        }
        Decision::Unresolved { .. } => {
            !important_element_attached_challenger(ctx, candidates, css_property, inline_important)
        }
    }
}

fn sheet_decision(property: P, css_property: &str, ctx: ElementCascadeCtx<'_>) -> Decision {
    if property == P::BorderImage {
        border_image::part_decision(css_property, ctx)
    } else if property == P::MaskBorder {
        border_image::mask_part_decision(css_property, ctx)
    } else {
        independent_transform_property_decision(ctx, css_property)
    }
}

/// The winner of one longhand among the inline declarations and the rule table.
fn decide(
    inline: Option<&InlineRules>,
    property: P,
    css_property: &str,
    sheets: Option<Sheets<'_>>,
) -> Decision {
    let sheet = || {
        sheets.map_or(Decision::Absent, |sheets| {
            sheet_decision(property, css_property, sheets.ctx)
        })
    };
    let Some((winner, important)) = inline.and_then(|inline| inline.winner(css_property)) else {
        return sheet();
    };
    if let Some(sheets) = sheets {
        let decision = sheet();
        let candidates = exact_rule_ids(
            sheets.ctx.table,
            sheets.ctx.tree.table_identity,
            css_property,
        );
        if !inline_wins(sheets.ctx, &decision, &candidates, css_property, important) {
            return decision;
        }
    }
    let winner = match sheets {
        Some(sheets) => {
            sheets
                .ctx
                .resolve_custom_properties(winner, property, &singleton(css_property))
        }
        None => winner,
    };
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = &winner
    else {
        return winner;
    };
    let declared = Declared {
        from,
        rule_id,
        css_property: declaration_css_property,
    };
    // None of these properties inherits. No user-agent rule sets them, so `revert` leaves
    // the initial value; `revert-layer` rolls the style attribute back to the rules
    // (CSS Cascade 5 §7.3).
    let has_parent =
        sheets.is_none_or(|sheets| sheets.ctx.tree.element(sheets.ctx.element).parent.is_some());
    match css_wide_keyword_name(value) {
        None => winner,
        Some("revert-layer") => sheet(),
        Some("inherit") if has_parent => explicit_inherit_decision(declared),
        Some(_) => css_initial_decision(css_property, "initial", declared),
    }
}

fn transform_decision(
    element: &sm::Element,
    inline: Option<&InlineRules>,
    sheets: Option<Sheets<'_>>,
) -> Decision {
    let decide = |css_property| {
        let decision = decide(inline, P::Transform, css_property, sheets);
        let decision = match sheets {
            Some(sheets) => resolve_transform_inherit(sheets, css_property, decision),
            None => decision,
        };
        initial_transform_none_decision(decision)
    };
    let parts = ["transform", "scale", "translate", "rotate"].map(decide);
    // A keyframe effect replaces a rule winner. The inline winners stay as declared.
    if let Some(sheets) = sheets
        && parts
            .iter()
            .any(|part| matches!(part, Decision::Winner { rule_id, .. } if rule_id != INLINE_RULE))
        && animated(sheets, "transform")
    {
        return animation_uncertainty_decision();
    }
    let [transform, scale, translate, rotate] = parts;
    let motion = composed::inline_motion_path(element).unwrap_or_else(|| {
        sheets.is_some_and(|sheets| {
            motion_path_present(&sheet_decision(P::Transform, "offset-path", sheets.ctx))
        })
    });
    compose_transform_decisions(transform, scale, translate, rotate, motion)
}

fn animated(sheets: Sheets<'_>, css_property: &str) -> bool {
    css_animation_may_override(sheets.ctx, sheets.settled_execution, css_property)
}

fn mask_border_decision(inline: &InlineRules, sheets: Option<Sheets<'_>>) -> Decision {
    let decide = |css_property: &str| decide(Some(inline), P::MaskBorder, css_property, sheets);
    let decision = border_image::compose_mask_parts(decide(border_image::MASK_SOURCE), &decide);
    // A keyframe effect outranks an inline declaration (CSS Cascade 5 §6.1).
    if matches!(decision, Decision::Winner { .. })
        && sheets.is_some_and(|sheets| {
            animated(sheets, border_image::MASK_SOURCE)
                || border_image::reads_parts(&decision)
                    && border_image::MASK_PARTS
                        .iter()
                        .any(|part| animated(sheets, part))
        })
    {
        return animation_uncertainty_decision();
    }
    decision
}

fn border_image_decision(inline: &InlineRules, sheets: Option<Sheets<'_>>) -> Decision {
    let decide = |css_property: &str| decide(Some(inline), P::BorderImage, css_property, sheets);
    let decision = border_image::compose_parts(decide(border_image::SOURCE), &decide);
    // A keyframe effect outranks an inline declaration (CSS Cascade 5 §6.1).
    if matches!(decision, Decision::Winner { .. })
        && sheets.is_some_and(|sheets| {
            animated(sheets, border_image::SOURCE)
                || border_image::reads_parts(&decision)
                    && super::property_names::BORDER_IMAGE_PARTS
                        .iter()
                        .any(|part| animated(sheets, part))
        })
    {
        return animation_uncertainty_decision();
    }
    // `border` alone only takes a border image away.
    let resets = inline
        .normal
        .declarations
        .iter()
        .chain(&inline.important.declarations)
        .all(|declaration| declaration.css_property == "border");
    match &decision {
        Decision::Winner {
            value: V::Keyword { value },
            ..
        } if resets && value == "none" => Decision::Absent,
        Decision::Winner { .. } | Decision::Absent | Decision::Unresolved { .. } => decision,
    }
}

/// Composes the element's inline transform, border image and mask border with the rule
/// winners.
pub(super) fn settle(element: &mut sm::Element, sheets: Option<Sheets<'_>>) {
    for property in COMPOSED {
        let inline = InlineRules::read(element, property);
        let decision = match (property, &inline) {
            (P::BorderImage, Some(inline)) => border_image_decision(inline, sheets),
            (P::MaskBorder, Some(inline)) => mask_border_decision(inline, sheets),
            (P::Transform, Some(_)) => transform_decision(element, inline.as_ref(), sheets),
            // An inline motion path only gives the rule winner a place for its offset.
            (P::Transform, None)
                if sheets.is_some()
                    && composed::inline_motion_path(element).is_some()
                    && !element.style.iter().any(|d| is_inline(d, property)) =>
            {
                transform_decision(element, None, sheets)
            }
            _ => continue,
        };
        let source = |from: sm::StyleSource| match &inline {
            Some(inline) => inline.source.clone(),
            None => from,
        };
        let (value, from) = match decision {
            Decision::Absent => {
                element
                    .style
                    .retain(|d| d.property != property || d.when.is_some());
                continue;
            }
            Decision::Winner { value, from, .. } => {
                let usable = accepts_style_value(property, &value)
                    || matches!(property, P::BorderImage | P::MaskBorder)
                        && css_wide_keyword_name(&value).is_some();
                let value = if usable {
                    value
                } else {
                    V::Unresolved {
                        text: from.text.clone(),
                        reason: format!(
                            "an inline {} value has no model form",
                            from.text.split(':').next().unwrap_or_default()
                        ),
                        refinement: None,
                    }
                };
                (value, source(from))
            }
            Decision::Unresolved {
                reason,
                winner_from,
                ..
            } => {
                let from = winner_from.unwrap_or_else(|| sm::StyleSource {
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: format!(
                        "{}: unproven cascade winner",
                        if property == P::Transform {
                            "transform"
                        } else if property == P::MaskBorder {
                            "-webkit-mask-box-image"
                        } else {
                            "border-image"
                        }
                    ),
                    location: element.location.clone(),
                });
                let from = source(from);
                let value = V::Unresolved {
                    text: from.text.clone(),
                    reason,
                    refinement: None,
                };
                (value, from)
            }
        };
        let position = element
            .style
            .iter()
            .position(|d| d.property == property && d.when.is_none())
            .unwrap_or(element.style.len());
        element
            .style
            .retain(|d| d.property != property || d.when.is_some());
        element.style.insert(
            position.min(element.style.len()),
            sm::StyleDeclaration {
                important: inline.as_ref().map(InlineRules::all_important),
                property,
                value,
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from,
            },
        );
    }
}

/// [`settle`] for a tree without a rule table.
pub(super) fn settle_without_sheets(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node {
        settle(element, None);
        background::settle_without_sheets(element);
    }
    for child in node.children_mut() {
        settle_without_sheets(child);
    }
}
