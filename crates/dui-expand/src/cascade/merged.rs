//! Decides a screen against all of its stylesheets merged into one table.

use super::animation_values::execution_quiet_ms;
use super::apply::apply_decisions;
use super::build_tree::build_tree;
use super::cache::{LAST_DECISION_ENVIRONMENT, LAST_DECISION_TREE};
use super::collect::{CollectDecisionsCtx, collect_decisions, collect_user_agent_decisions};
use super::contribution::contribution;
use super::custom_properties::clear_custom_value_cache;
use super::decide::decide_declaration;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::{ElementTree, SubjectIndex};
use super::evidence::{CandidateRuleIds, Decision, Tri};
use super::fingerprint::{cascade_relevant_attribute_names, tree_cascade_fingerprint};
use super::grid_placement::compose_grid_placement_node;
use super::identity::{
    cascade_environment_key, cascade_table_identity, next_evaluation_scope, next_table_identity,
    reset_identity_interns,
};
use super::inline_competition::{InlineCascadeCompetitionCtx, apply_inline_cascade_competition};
use super::line_widths::{
    border_width_keyword_value, compute_border_widths_node, compute_outline_widths_node,
    outline_width_keyword_value,
};
use super::presentation::tree_presentation_properties;
use super::property_names::{cascade_model_properties, style_css_property};
use super::rendered_state::compute_rendered_states;
use super::report::{BuiltCssCascadeReport, BuiltCssCascadeRowReport};
use super::rule_lookup::{
    exact_rule_ids, inferred_candidate_rule_ids, inferred_reference, singleton_cached,
};
use super::rule_state::rule_state_uncached;
use super::source_index::index_source_nodes;
use super::style_evidence::web_document_input;
use super::text_align::{direction_contexts, resolve_text_align_match_parent_node};
use super::unknown_sheets::{applicable_unknown_sheets, unknown_sheet_unresolved};
use super::unmodeled::{
    apply_unmodeled_decisions, collect_unmodeled_decisions, unmodeled_candidate_rule_ids,
    unmodeled_css_properties,
};
use super::white_space::WrapCascade;
use crate::cascade::container::condition::collect_undecided_container_rules;
use crate::cascade::font_shaping::evidence::collect_font_inline_evidence;
use crate::cascade::font_shaping::resolve::{
    apply_font_shaping_resolution_node, initial_font_scalars,
};
use crate::cascade::font_shaping::states::compute_font_input_states;
use crate::cascade::inherit::context::{CascadeEnv, inherited_context, initial_root_font_size};
use crate::cascade::inherit::explicit::resolve_explicit_inherit_node;
use crate::cascade::inherit::initial::{ComputedValueProjection, spec_initial_model_projection};
use crate::cascade::inherit::keywords::resolve_inherited_keywords_node;
use crate::cascade::{
    composed, generated, line_clamp, marker, prefixed_axes, settled_animation, writing_pass,
};
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(super) struct MergedTableCascadeOptions<'a> {
    pub(super) complete_web_input: bool,
    pub(super) viewport: Option<Viewport>,
    pub(super) base_initial_font_size: f64,
    pub(super) color_scheme: Option<sm::ColorScheme>,
    pub(super) dom_facts: &'a BTreeMap<String, crate::dom_facts::DomFacts>,
    pub(super) settled_execution: bool,
    pub(super) font_minimums: Option<sm::FontSizeMinimums>,
    pub(super) scrollbar: Option<sm::ScrollbarEnvironment>,
    pub(super) proven_container_inline_sizes: &'a BTreeMap<String, f64>,
}

pub(super) fn decide_with_merged_table(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    merged_table: sm::BuiltCssCascade,
    options: MergedTableCascadeOptions<'_>,
) -> BuiltCssCascadeReport {
    let MergedTableCascadeOptions {
        complete_web_input,
        viewport,
        base_initial_font_size,
        color_scheme,
        dom_facts,
        settled_execution,
        font_minimums,
        scrollbar,
        proven_container_inline_sizes,
    } = options;
    let mut report = BuiltCssCascadeReport::default();
    let mut merged_table = merged_table;
    let generates_boxes = complete_web_input
        && applicable_unknown_sheets(&merged_table, viewport, color_scheme).is_empty()
        && generated::extend_table(&mut merged_table, root);
    let table = &merged_table;
    let source_index = index_source_nodes(source_model);
    let (table_id, table_digest) = cascade_table_identity(&merged_table);
    let environment_key = cascade_environment_key(
        viewport,
        color_scheme,
        scrollbar.as_ref(),
        proven_container_inline_sizes,
    );
    let preserve_cross_round_decisions = LAST_DECISION_ENVIRONMENT.with(|environment| {
        environment.borrow().as_ref() == Some(&(table_id, environment_key.clone()))
    });
    let mount_ancestors = source_model
        .document_style
        .as_ref()
        .map(|document| document.mount_ancestors.as_slice())
        .unwrap_or(&[]);
    let prepared_tree = |root: &sm::Node, scrollbar: Option<sm::ScrollbarEnvironment>| {
        let mut tree = build_tree(
            root,
            &source_index,
            color_scheme,
            dom_facts,
            mount_ancestors,
            font_minimums,
            scrollbar,
        );
        tree.subject_index = Some(SubjectIndex::new(table));
        tree.table_identity = table_id;
        tree.evaluation_scope = next_evaluation_scope();
        tree.container_inline_sizes = proven_container_inline_sizes
            .iter()
            .filter_map(|(id, width)| {
                if width.is_finite() && *width >= 0.0 {
                    tree.by_id.get(id).copied().map(|index| (index, *width))
                } else {
                    None
                }
            })
            .collect();
        tree.execution_quiet_ms = settled_execution
            .then(|| {
                source_model
                    .executed_document
                    .as_ref()
                    .and_then(|document| document.time.as_ref())
                    .and_then(execution_quiet_ms)
            })
            .flatten();
        tree
    };
    let mut tree = prepared_tree(root, scrollbar);
    if generates_boxes {
        // Matching originating elements must not leave proofs behind for the
        // tree that also holds the generated boxes.
        tree.table_identity = next_table_identity();
        if generated::insert_candidates(root, table, &tree, viewport, color_scheme) {
            tree = prepared_tree(root, scrollbar);
        } else {
            tree.table_identity = table_id;
            tree.evaluation_scope = next_evaluation_scope();
        }
    }
    let relevant_attrs = cascade_relevant_attribute_names(table);
    let tree_key = tree_cascade_fingerprint(&tree, &relevant_attrs);
    let preserve_tree_caches = LAST_DECISION_TREE.with(|cached| {
        cached.borrow().as_ref() == Some(&(table_id, environment_key.clone(), tree_key.clone()))
    });
    clear_custom_value_cache(preserve_cross_round_decisions, preserve_tree_caches);
    if !preserve_cross_round_decisions {
        reset_identity_interns(table_digest.map(|digest| (digest, table_id)));
    }
    LAST_DECISION_ENVIRONMENT.with(|environment| {
        *environment.borrow_mut() = Some((table_id, environment_key.clone()));
    });
    LAST_DECISION_TREE.with(|cached| {
        *cached.borrow_mut() = Some((table_id, environment_key, tree_key));
    });
    if generates_boxes {
        generated::resolve_content(root, table, &tree, viewport, color_scheme);
    }
    compute_rendered_states(table, &mut tree, viewport, color_scheme);
    let direction_rule_ids: BTreeSet<String> = exact_rule_ids(table, table_id, "direction")
        .iter()
        .cloned()
        .collect();
    let writing_mode_rule_ids: BTreeSet<String> = exact_rule_ids(table, table_id, "writing-mode")
        .iter()
        .cloned()
        .collect();
    writing_pass::remap_inline_sides(
        root,
        &InlineCascadeCompetitionCtx {
            table,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            settled_execution,
        },
    );
    let mut decisions = BTreeMap::new();
    let mut counts = (0, 0, 0);
    let mut residue = BTreeMap::new();
    let mut completion_properties = cascade_model_properties(table);
    completion_properties.extend(tree_presentation_properties(&tree));
    if settled_execution {
        completion_properties.extend(settled_animation::completion_properties(table));
    }
    collect_decisions(
        root,
        &mut CollectDecisionsCtx {
            table,
            completion_properties: &completion_properties,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            decisions: &mut decisions,
            rows: &mut report.rows,
            counts: &mut counts,
            residue: &mut residue,
            settled_execution,
        },
    );
    collect_user_agent_decisions(
        root,
        table,
        direction_rule_ids.clone(),
        writing_mode_rule_ids.clone(),
        &tree,
        viewport,
        color_scheme,
        &mut decisions,
        &mut report.rows,
        &mut counts,
        settled_execution,
    );
    apply_decisions(root, &decisions);
    apply_inline_cascade_competition(
        root,
        &InlineCascadeCompetitionCtx {
            table,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            settled_execution,
        },
    );
    writing_pass::apply_writing_modes(
        root,
        &InlineCascadeCompetitionCtx {
            table,
            direction_rule_ids: direction_rule_ids.clone(),
            writing_mode_rule_ids: writing_mode_rule_ids.clone(),
            tree: &tree,
            viewport,
            color_scheme,
            settled_execution,
        },
    );
    prefixed_axes::guard_inline_prefixed_axes(root);
    let unmodeled_props: Vec<(String, Rc<CandidateRuleIds>, Rc<BTreeSet<String>>)> =
        unmodeled_css_properties(table)
            .into_iter()
            .filter_map(|css_property| {
                let rule_ids =
                    unmodeled_candidate_rule_ids(table, tree.table_identity, &css_property);
                if rule_ids.is_empty() {
                    return None;
                }
                let props = singleton_cached(&css_property);
                Some((css_property, rule_ids, props))
            })
            .collect();
    let mut unmodeled_decisions = BTreeMap::new();
    let mut unresolved_unmodeled_decisions = BTreeMap::new();
    if !unmodeled_props.is_empty() {
        collect_unmodeled_decisions(
            root,
            table,
            &unmodeled_props,
            &tree,
            viewport,
            color_scheme,
            &mut unmodeled_decisions,
            &mut unresolved_unmodeled_decisions,
        );
    }
    let (direction_contexts, initial_direction) = direction_contexts(
        table,
        direction_rule_ids.clone(),
        &tree,
        viewport,
        color_scheme,
    );
    let (inherited, font_context) = inherited_context(
        root,
        table,
        &tree,
        source_model,
        CascadeEnv {
            viewport,
            base_initial_font_size,
            color_scheme,
            font_minimums,
        },
    );
    let initial_text_align = inherited
        .get(&sm::StyleProperty::TextAlign)
        .map(|(value, _)| value.clone());
    resolve_text_align_match_parent_node(
        root,
        initial_text_align,
        initial_direction.as_deref(),
        &direction_contexts,
        viewport,
        color_scheme,
    );
    let mut wrapping = WrapCascade {
        table,
        tree: &tree,
        settled: settled_execution,
        pending: &mut unmodeled_decisions,
    };
    resolve_inherited_keywords_node(
        root,
        &inherited,
        None,
        font_context,
        viewport,
        color_scheme,
        &mut wrapping,
    );
    apply_unmodeled_decisions(
        root,
        &unmodeled_decisions,
        &unresolved_unmodeled_decisions,
        &mut report.unmodeled_winners_by_property,
        &mut report.elements_degraded_by_unmodeled,
    );
    if web_document_input(source_model) {
        let font_inline_evidence = collect_font_inline_evidence(root, &tree);
        let font_states = compute_font_input_states(
            table,
            &tree,
            &font_inline_evidence,
            viewport,
            color_scheme,
            settled_execution,
            complete_web_input
                && applicable_unknown_sheets(table, viewport, color_scheme).is_empty(),
        );
        let initial_scalars = initial_font_scalars(
            &tree,
            initial_root_font_size(source_model, viewport, base_initial_font_size),
        );
        apply_font_shaping_resolution_node(
            root,
            &font_states,
            &tree,
            &initial_scalars,
            &initial_scalars,
            viewport,
            color_scheme,
        );
    }
    // CSS Overflow 4 §webkit-line-clamp: a proven vertical legacy clamp becomes a
    // block container with `maxLines`; every other legacy box stays unresolved.
    line_clamp::apply(root, false);
    composed::apply(root);
    // Completion can omit both absent and undecidable properties. Ask the
    // merged author + user-agent cascade which it was, only on demand.
    let proven_default = |id: &str, property: sm::StyleProperty| {
        if !complete_web_input || !table.unknown_sheets.is_empty() {
            return ComputedValueProjection::Unknown;
        }
        let Some(index) = tree.by_id.get(id).copied() else {
            return ComputedValueProjection::Unknown;
        };
        let record = tree.element(index);
        if record.attrs_open
            || record.opaque_component
            || record.inline_style_possible
            || record.svg_namespace
        {
            return ComputedValueProjection::Unknown;
        }
        let Some((reference, css)) = inferred_reference(property) else {
            return ComputedValueProjection::Unknown;
        };
        let candidates = inferred_candidate_rule_ids(table, tree.table_identity, &css);
        let decision = decide_declaration(
            ElementCascadeCtx {
                table,
                tree: &tree,
                element: index,
                viewport,
                color_scheme,
            },
            direction_rule_ids.clone(),
            writing_mode_rule_ids.clone(),
            property,
            &reference,
            Some(candidates),
            settled_execution,
        );
        match decision {
            Decision::Winner { value, .. }
                if accepts_style_value(property, &value)
                    || border_width_keyword_value(property, &value)
                    || outline_width_keyword_value(property, &value) =>
            {
                ComputedValueProjection::Value(value)
            }
            Decision::Absent => spec_initial_model_projection(property, viewport),
            _ => ComputedValueProjection::Unknown,
        }
    };
    resolve_explicit_inherit_node(root, None, &proven_default, viewport, color_scheme);
    compose_grid_placement_node(root);
    compute_border_widths_node(root, viewport, color_scheme);
    compute_outline_widths_node(root);
    let unknown_sheets = applicable_unknown_sheets(table, viewport, color_scheme);
    if !unknown_sheets.is_empty() {
        degrade_element_attached_declarations(
            root,
            &mut DegradeAttachedCtx {
                sheets: &unknown_sheets,
                table,
                tree: &tree,
                viewport,
                color_scheme,
                rows: &mut report.rows,
                counts: &mut counts,
                residue: &mut residue,
            },
        );
    }
    if complete_web_input && unknown_sheets.is_empty() {
        let (quote_elements, quote_unknown) =
            generated::apply(root, table, &tree, viewport, color_scheme);
        report.possible_quote_content_elements = quote_elements;
        report.quote_content_unknown = quote_unknown;
        marker::apply(root, table, &tree, viewport, color_scheme);
    } else {
        report.quote_content_unknown = true;
    }
    report.decided_winner = counts.0;
    report.decided_absent = counts.1;
    report.still_unresolved = counts.2;
    report.still_unresolved_by_reason = residue;
    report.undecided_container_rules =
        collect_undecided_container_rules(table, &tree, viewport, color_scheme);
    if generates_boxes {
        generated::restore_rule_ids(&mut report);
    }
    // Only cross-round proof and context caches can be reused after this pass.
    clear_custom_value_cache(true, true);
    report
}

fn user_agent_important_could_apply(
    table: &sm::BuiltCssCascade,
    property: sm::StyleProperty,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    let Some(css_property) = style_css_property(property) else {
        return true;
    };
    let css_properties = BTreeSet::from([css_property.to_owned()]);
    table.rules.iter().enumerate().any(|(rule_index, rule)| {
        rule.important
            && contribution(rule, &css_properties, None)
                .is_some_and(|candidate| candidate.from.syntax == sm::StyleSyntax::UserAgent)
            && rule_state_uncached(
                rule,
                rule_index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            )
            .0 != Tri::No
    })
}

struct DegradeAttachedCtx<'a> {
    sheets: &'a [&'a sm::BuiltCssUnknownSheet],
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) tree: &'a ElementTree,
    pub(super) viewport: Option<Viewport>,
    pub(super) color_scheme: Option<sm::ColorScheme>,
    pub(super) rows: &'a mut Vec<BuiltCssCascadeRowReport>,
    counts: &'a mut (u64, u64, u64),
    residue: &'a mut BTreeMap<String, u64>,
}

/// Element-attached declarations (the `style` attribute) and presentation hints never
/// pass through the rule-table proof, but an unknown sheet's `!important` rules
/// outrank element-attached normal declarations. An element-attached important
/// declaration outranks every author declaration, so only a user-agent important
/// candidate that cannot be ruled out keeps it unresolved (CSS Cascade 5 §6.1).
fn degrade_element_attached_declarations(node: &mut sm::Node, ctx: &mut DegradeAttachedCtx<'_>) {
    let DegradeAttachedCtx {
        sheets,
        table,
        tree,
        viewport,
        color_scheme,
        rows,
        counts,
        residue,
    } = ctx;
    let (sheets, table, tree, viewport, color_scheme) =
        (*sheets, *table, *tree, *viewport, *color_scheme);
    if let sm::Node::Element(element) = node {
        let element_index = tree.by_id.get(&element.id).copied();
        for declaration in &mut element.style {
            if declaration.from.syntax != sm::StyleSyntax::Inline
                || matches!(declaration.value, sm::StyleValue::Unresolved { .. })
            {
                continue;
            }
            if declaration.important == Some(true)
                && element_index.is_some_and(|index| {
                    !user_agent_important_could_apply(
                        table,
                        declaration.property,
                        tree,
                        index,
                        viewport,
                        color_scheme,
                    )
                })
            {
                continue;
            }
            let Decision::Unresolved {
                reason, reasons, ..
            } = unknown_sheet_unresolved(sheets)
            else {
                continue;
            };
            declaration.value = sm::StyleValue::Unresolved {
                text: declaration.from.text.clone(),
                reason: reason.clone(),
                refinement: None,
            };
            counts.2 += 1;
            *residue.entry(reason).or_insert(0) += 1;
            rows.push(BuiltCssCascadeRowReport {
                node_id: element.id.clone(),
                property: declaration.property,
                css_property: style_css_property(declaration.property)
                    .unwrap_or_default()
                    .to_owned(),
                outcome: "unresolved".to_owned(),
                rule_id: None,
                reasons,
                incompleteness: Vec::new(),
            });
        }
    }
    for child in node.children_mut() {
        degrade_element_attached_declarations(child, ctx);
    }
}
