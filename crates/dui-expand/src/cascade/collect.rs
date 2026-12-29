//! Decides every modeled property of an element.

use super::candidates::Candidates;
use super::css_wide::unresolved_css_wide_decision;
use super::decide::{decide_declaration, fits_model, union_model_rejection_reason};
use super::element_ctx::{CascadePass, ElementCascadeCtx};
use super::evidence::{CandidateRuleIds, Decision, Tri};
use super::longhand::Longhand;
use super::media::style_condition_state;
use super::presentation::presentation_properties;
use super::report::{CASCADE_REASON, CascadeDecisionItem, DecisionLog};
use super::rule_lookup::{inferred_candidate_rule_ids, inferred_reference, singleton};
use super::touched::{TouchedOn, TouchedProperties};
use super::transform::{initial_grid_template_none_decision, initial_transform_none_decision};
use super::user_agent::{
    important_element_attached_challenger, user_agent_has_important_candidate,
    user_agent_properties, winner_is_important,
};
use super::value_text::css_wide_keyword_name;
use crate::cascade::settled_animation;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(super) struct DecisionCollector<'a> {
    pass: CascadePass<'a>,
    /// Properties some rule, attribute or animation may set on an element that does not
    /// declare them.
    completion_properties: &'a BTreeSet<sm::StyleProperty>,
    touched: TouchedProperties,
    pub(super) decisions: BTreeMap<String, Vec<CascadeDecisionItem>>,
    pub(super) log: DecisionLog,
}

impl<'a> DecisionCollector<'a> {
    pub(super) fn new(
        pass: CascadePass<'a>,
        completion_properties: &'a BTreeSet<sm::StyleProperty>,
    ) -> Self {
        Self {
            pass,
            completion_properties,
            touched: TouchedProperties::of(
                pass,
                completion_properties.iter().copied().chain(
                    user_agent_properties()
                        .iter()
                        .map(|(property, _)| *property),
                ),
            ),
            decisions: BTreeMap::new(),
            log: DecisionLog::default(),
        }
    }

    pub(super) fn collect(&mut self, node: &sm::Node) {
        if let sm::Node::Element(element) = node
            && let Some(ctx) = self.pass.of(element)
        {
            let presentation = presentation_properties(ctx.tree.element(ctx.element));
            let mut decided = Vec::new();
            self.decide_declared(element, ctx, &presentation, &mut decided);
            self.complete_undeclared(element, ctx, &presentation, &mut decided);
            if !decided.is_empty() {
                self.decisions.insert(element.id.clone(), decided);
            }
        }
        for child in node.children() {
            self.collect(child);
        }
    }

    fn decide_declared(
        &mut self,
        element: &sm::Element,
        ctx: ElementCascadeCtx<'_>,
        presentation: &BTreeSet<sm::StyleProperty>,
        decided: &mut Vec<CascadeDecisionItem>,
    ) {
        for (style_index, declaration) in element.style.iter().enumerate() {
            let Some((reference, rule_ids)) = undecided_reference(ctx, declaration, presentation)
            else {
                continue;
            };
            let mut decision = decide_declaration(
                ctx,
                declaration.property,
                &reference,
                rule_ids.clone(),
                self.pass.settled_execution,
            );
            // Transform longhands already followed their own inheritance chains.
            // Falling back here would inherit the parent's entire composed list.
            if matches!(decision, Decision::Absent)
                && declaration.property != sm::StyleProperty::Transform
                && declaration.from.syntax == sm::StyleSyntax::Stylesheet
                && css_wide_keyword_name(&declaration.value) == Some("inherit")
            {
                decision = inherit_as_written(ctx, declaration, &reference, rule_ids.as_deref());
            }
            self.log
                .record(&element.id, declaration.property, &reference, &decision);
            decided.push((
                style_index,
                declaration.property,
                reference.css_property,
                decision,
            ));
        }
    }

    /// The cascade applies to every element, not only to declarations extraction
    /// happened to attach locally. Complete absent properties from the shared rule
    /// table. Only proven winners are added: uncertainty remains absent rather
    /// than manufacturing a value or hiding inheritance and initial values.
    fn complete_undeclared(
        &mut self,
        element: &sm::Element,
        ctx: ElementCascadeCtx<'_>,
        presentation: &BTreeSet<sm::StyleProperty>,
        decided: &mut Vec<CascadeDecisionItem>,
    ) {
        let touched = self.touched.on(ctx);
        for property in self.completion_properties.iter().copied() {
            if is_untouched(touched.as_ref(), property) && !presentation.contains(&property) {
                // A debug build asks the cascade all the same.
                debug_assert!(
                    matches!(
                        decide_undeclared(ctx, property, self.pass.settled_execution),
                        Decision::Absent
                    ),
                    "{property:?} of {} is decided by a rule that was not seen",
                    element.id
                );
                continue;
            }
            let already_decided = decided
                .iter()
                .any(|(_, existing, ..)| *existing == property);
            if already_decided || may_be_declared(element, property, ctx) {
                continue;
            }
            let Some((reference, css_property)) = inferred_reference(property) else {
                continue;
            };
            let rule_ids =
                inferred_candidate_rule_ids(ctx.table, ctx.tree.table_identity, &css_property);
            // Transform and clip shapes compose several independent CSS properties
            // (translate/rotate/scale, clip-path/clip): the reference property alone
            // cannot prove that no contributing rule exists.
            if rule_ids.is_empty()
                && property != sm::StyleProperty::Transform
                && property != sm::StyleProperty::ClipShape
                && !presentation.contains(&property)
                && !(self.pass.settled_execution
                    && settled_animation::may_supply(
                        ctx.table,
                        ctx.tree.table_identity,
                        &css_property,
                    ))
            {
                continue;
            }
            if inline_grid_form_wins(element, ctx, property, &css_property, &rule_ids) {
                continue;
            }
            let decision = decide_declaration(
                ctx,
                property,
                &reference,
                Some(rule_ids),
                self.pass.settled_execution,
            );
            let says_nothing = match &decision {
                Decision::Winner { .. } => false,
                Decision::Absent => true,
                Decision::Unresolved { reason, .. } => matches!(
                    reason.as_str(),
                    "constituent longhands do not all have proven cascade values"
                        | "constituent longhands resolve to different values"
                ),
            };
            if says_nothing {
                continue;
            }
            self.log
                .record(&element.id, property, &reference, &decision);
            decided.push((usize::MAX, property, reference.css_property, decision));
        }
    }

    /// Add the user-agent winners an element's own declarations do not rule out.
    pub(super) fn collect_user_agent(&mut self, node: &sm::Node) {
        if let sm::Node::Element(element) = node
            && let Some(ctx) = self.pass.of(element)
        {
            let decided = self.decisions.entry(element.id.clone()).or_default();
            let touched = self.touched.on(ctx);
            for &(property, ref css_property) in user_agent_properties() {
                if is_untouched(touched.as_ref(), property) {
                    debug_assert!(
                        !is_from_user_agent(&decide_undeclared(
                            ctx,
                            property,
                            self.pass.settled_execution
                        )),
                        "{property:?} of {} is decided by a rule that was not seen",
                        element.id
                    );
                    continue;
                }
                let declared = element
                    .style
                    .iter()
                    .enumerate()
                    .any(|(index, declaration)| {
                        declaration.property == property
                            && condition_may_hold(declaration, ctx)
                            && !decided.iter().any(|(decision_index, _, _, decision)| {
                                *decision_index == index && matches!(decision, Decision::Absent)
                            })
                    });
                if declared && !user_agent_has_important_candidate(css_property) {
                    continue;
                }
                let table_id = ctx.tree.table_identity;
                let rule_ids = inferred_candidate_rule_ids(ctx.table, table_id, css_property);
                if rule_ids.is_empty() {
                    continue;
                }
                let Some((reference, _)) = inferred_reference(property) else {
                    continue;
                };
                let decision = decide_declaration(
                    ctx,
                    property,
                    &reference,
                    Some(rule_ids),
                    self.pass.settled_execution,
                );
                if declared && !winner_is_important(ctx.table, table_id, &decision) {
                    continue;
                }
                if is_from_user_agent(&decision) {
                    self.log
                        .record(&element.id, property, &reference, &decision);
                    decided.push((usize::MAX, property, reference.css_property, decision));
                }
            }
        }
        for child in node.children() {
            self.collect_user_agent(child);
        }
    }
}

/// Whether no rule or keyframe of the page sets this property on the element.
fn is_untouched(touched: Option<&TouchedOn<'_>>, property: sm::StyleProperty) -> bool {
    touched.is_some_and(|touched| !touched.contains(property))
}

fn is_from_user_agent(decision: &Decision) -> bool {
    matches!(decision, Decision::Winner { from, .. } if from.syntax == sm::StyleSyntax::UserAgent)
}

/// What the cascade says of a property that the element does not declare.
fn decide_undeclared(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    settled_execution: bool,
) -> Decision {
    inferred_reference(property).map_or(Decision::Absent, |(reference, css_property)| {
        let table_id = ctx.tree.table_identity;
        let rule_ids = inferred_candidate_rule_ids(ctx.table, table_id, &css_property);
        decide_declaration(ctx, property, &reference, Some(rule_ids), settled_execution)
    })
}

fn condition_may_hold(declaration: &sm::StyleDeclaration, ctx: ElementCascadeCtx<'_>) -> bool {
    style_condition_state(declaration.when.as_ref(), ctx.viewport, ctx.color_scheme) != Tri::No
}

fn may_be_declared(
    element: &sm::Element,
    property: sm::StyleProperty,
    ctx: ElementCascadeCtx<'_>,
) -> bool {
    element
        .style
        .iter()
        .any(|declaration| declaration.property == property && condition_may_hold(declaration, ctx))
}

/// The cascade question an attached declaration leaves open, with the rules that may answer
/// it. `None` when extraction already proved the value.
fn undecided_reference(
    ctx: ElementCascadeCtx<'_>,
    declaration: &sm::StyleDeclaration,
    presentation: &BTreeSet<sm::StyleProperty>,
) -> Option<(sm::BuiltCssCascadeReference, Option<Rc<CandidateRuleIds>>)> {
    let table_id = ctx.tree.table_identity;
    let reason = if let sm::StyleValue::Unresolved { reason, .. } = &declaration.value {
        Some(reason.as_str())
    } else {
        None
    };
    if reason == Some(CASCADE_REASON) {
        let reference = declaration.cascade.clone()?;
        let rule_ids = inferred_candidate_rule_ids(ctx.table, table_id, &reference.css_property);
        return Some((reference, (!rule_ids.is_empty()).then_some(rule_ids)));
    }
    if declaration.from.syntax != sm::StyleSyntax::Stylesheet {
        return None;
    }
    let value_incomplete = matches!(
        reason,
        Some(
            "Cannot determine style value from built CSS"
                | "Unsupported CSS value"
                | "CSS custom property depends on the element cascade environment"
                | "Viewport width is unknown; media-dependent built CSS cannot be proven"
        )
    );
    // A CSS-wide keyword is never a computed value, so extraction cannot
    // prove it final locally: it needs the cascade environment (inheritance,
    // origins, layers) before model mapping. Extraction either types it as
    // a pass-through keyword or as unresolved text inside a property-specific
    // parser; both forms re-enter the cascade decision here, generically.
    let css_wide_keyword = css_wide_keyword_name(&declaration.value).is_some();
    // Class-dependent extraction is hypothetical whenever the source class
    // expression is dynamic, including when execution-independent proof can
    // only enumerate part of the class set. Rechecking with tri-state evidence
    // either proves the same winner again or degrades the declaration to unknown;
    // it must not preserve a merely guessed concrete value.
    let guessed_from_dynamic_class = ctx.tree.element(ctx.element).dynamic_class
        && declaration.when.is_none()
        && reason.is_none();
    let viewport_conditional = declaration.when.as_ref().is_some_and(|condition| {
        condition.interaction.is_none()
            && condition.expr.is_none()
            && condition.equals.is_none()
            && condition.highlight.is_none()
            && (condition.min_width.is_some() || condition.max_width.is_some())
    });
    if !value_incomplete
        && !css_wide_keyword
        && !guessed_from_dynamic_class
        && !viewport_conditional
    {
        return None;
    }
    let (reference, css_property) = inferred_reference(declaration.property)?;
    let rule_ids = inferred_candidate_rule_ids(ctx.table, table_id, &css_property);
    if rule_ids.is_empty()
        && declaration.property != sm::StyleProperty::Transform
        && !presentation.contains(&declaration.property)
        && !css_wide_keyword
    {
        return None;
    }
    Some((reference, Some(rule_ids)))
}

/// An element-attached explicit-inherit entry is itself declaration evidence.
/// When no cascade rule corroborates a winner for this element, the keyword
/// still stands as written and the inheritance passes resolve it against the
/// parent context; dropping it would erase the evidence. A corroborating rule
/// winner always takes priority, which is what corrects an extraction-time
/// guess between competing rules. The fallback is limited to `inherit`: every
/// other keyword can resolve to an absence-mapping value (for example the
/// transform initial `none`), where the absent decision is the correct end.
fn inherit_as_written(
    ctx: ElementCascadeCtx<'_>,
    declaration: &sm::StyleDeclaration,
    reference: &sm::BuiltCssCascadeReference,
    rule_ids: Option<&CandidateRuleIds>,
) -> Decision {
    let property = declaration.property;
    let css_properties = singleton(&reference.css_property);
    let resolved = Longhand {
        ctx,
        candidates: match rule_ids {
            Some(rule_ids) => Candidates::interned(rule_ids, &css_properties),
            None => Candidates::listed(&[], &css_properties),
        },
        property,
        css_property: &reference.css_property,
    }
    .resolve_keyword(Decision::Winner {
        value: declaration.value.clone(),
        from: declaration.from.clone(),
        rule_id: String::new(),
        declaration_css_property: reference.css_property.clone(),
    });
    // The fallback bypasses the shared decision pipeline, so apply its two
    // terminal obligations here: a `none` initial value for a transform is
    // absence, and a winner outside the union model vocabulary stays
    // unresolved with the precise value class rather than entering the model.
    let resolved = initial_transform_none_decision(resolved);
    let resolved = initial_grid_template_none_decision(resolved, property);
    if let Decision::Winner { value, from, .. } = &resolved
        && !matches!(value, sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inherit"))
        && !fits_model(property, value)
    {
        let reason = union_model_rejection_reason(property, &reference.css_property, value);
        return unresolved_css_wide_decision(reason, from.clone());
    }
    resolved
}

/// A losing rule must not populate the alternate grid form when the inline value wins.
/// Possible important rivals keep the property open.
fn inline_grid_form_wins(
    element: &sm::Element,
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
    css_property: &str,
    rule_ids: &CandidateRuleIds,
) -> bool {
    if css_property != "grid-template-columns" {
        return false;
    }
    let inline = element.style.iter().rev().find(|declaration| {
        matches!(
            declaration.property,
            sm::StyleProperty::GridTemplateColumns | sm::StyleProperty::GridColumnMinimum
        ) && declaration.from.syntax == sm::StyleSyntax::Inline
    });
    inline.is_some_and(|inline| {
        inline.when.is_none()
            && inline.property != property
            && dui_css::properties::grid_column_projection(&inline.value) == Some(inline.property)
            && !important_element_attached_challenger(
                ctx,
                rule_ids,
                css_property,
                inline.important == Some(true),
            )
    })
}
