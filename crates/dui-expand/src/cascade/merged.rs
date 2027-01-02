//! Decides a screen against all of its stylesheets merged into one table.

use super::animation_values::execution_quiet_ms;
use super::apply::apply_decisions;
use super::build_tree::build_tree;
use super::cache::{LAST_DECISION_ENVIRONMENT, LAST_DECISION_TREE, hand_over_state_rows};
use super::collect::DecisionCollector;
use super::contribution::contribution;
use super::custom_properties::clear_custom_value_cache;
use super::decide::{decide_declaration, fits_model};
use super::element_ctx::{CascadePass, ElementCascadeCtx};
use super::element_tree::{ElementTree, SubjectIndex};
use super::evidence::{Decision, Tri};
use super::fingerprint::{cascade_relevant_attribute_names, tree_cascade_fingerprint};
use super::grid_placement::compose_grid_placement_node;
use super::identity::{
    cascade_environment_key, cascade_table_identity, next_evaluation_scope, next_table_identity,
    reset_identity_interns,
};
use super::inline_competition::apply_inline_cascade_competition;
use super::line_widths::{compute_border_widths_node, compute_outline_widths_node};
use super::page_gutter;
use super::page_initial::PageInitials;
use super::presentation::tree_presentation_properties;
use super::property_names::{cascade_model_properties, properties_all_resets, style_css_property};
use super::rendered_state::compute_rendered_states;
use super::report::{BuiltCssCascadeReport, BuiltCssCascadeRowReport, DecisionLog};
use super::rule_lookup::{inferred_candidate_rule_ids, inferred_reference};
use super::rule_state::rule_state_uncached;
use super::scroll_marker_groups;
use super::source_index::index_source_nodes;
use super::style_evidence::web_document_input;
use super::text_align::{MatchParent, ParentText, direction_contexts};
use super::unknown_sheets::{applicable_unknown_sheets, unknown_sheet_unresolved};
use super::unmodeled::{UnmodeledDecisions, apply_unmodeled_decisions, collect_unmodeled};
use super::white_space::WrapCascade;
use crate::cascade::container::condition::collect_undecided_container_rules;
use crate::cascade::font_shaping::evidence::collect_font_inline_evidence;
use crate::cascade::font_shaping::resolve::{
    apply_font_shaping_resolution_node, initial_font_scalars,
};
use crate::cascade::font_shaping::states::compute_font_input_states;
use crate::cascade::inherit::context::inherited_context;
use crate::cascade::inherit::explicit::resolve_explicit_inherit_node;
use crate::cascade::inherit::initial::{ComputedValueProjection, spec_initial_model_projection};
use crate::cascade::inherit::keywords::{ParentValues, resolve_inherited_keywords_node};
use crate::cascade::{
    composed, generated, line_clamp, marker, prefixed_axes, settled_animation, writing_pass,
};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct MergedTableCascadeOptions<'a> {
    pub(super) complete_web_input: bool,
    pub(super) viewport: Option<Viewport>,
    pub(super) fonts: super::FontDefaults,
    pub(super) color_scheme: Option<sm::ColorScheme>,
    pub(super) dom_facts: &'a BTreeMap<String, crate::dom_facts::DomFacts>,
    pub(super) settled_execution: bool,
    pub(super) scrollbar: Option<sm::ScrollbarEnvironment>,
    pub(super) proven_container_inline_sizes: &'a BTreeMap<String, f64>,
}

pub(super) fn decide_with_merged_table(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    mut table: sm::BuiltCssCascade,
    options: MergedTableCascadeOptions<'_>,
) -> super::DecidedPage {
    let MergedTableCascadeOptions {
        complete_web_input,
        viewport,
        color_scheme,
        settled_execution,
        ..
    } = options;
    let generates_boxes = complete_web_input
        && applicable_unknown_sheets(&table, viewport, color_scheme).is_empty()
        && generated::extend_table(&mut table, root);
    let table = &table;
    let mut tree = decision_tree(root, source_model, table, generates_boxes, &options);
    let counter_inputs = generates_boxes
        .then(|| generated::resolve_content(root, table, &tree, viewport, color_scheme));
    compute_rendered_states(table, &mut tree, viewport, color_scheme);
    let pass = CascadePass {
        table,
        tree: &tree,
        viewport,
        color_scheme,
        settled_execution,
    };
    let mut log = apply_rules(root, pass);
    let mut unmodeled = collect_unmodeled(root, pass);
    if let Some(inputs) = counter_inputs {
        inputs.settle(&tree, &mut unmodeled);
    }
    let declared = (settled_execution && complete_web_input)
        .then(|| super::DocumentFont::declaration(root))
        .flatten();
    apply_inheritance(root, source_model, pass, &options, &mut unmodeled);
    let document_font = declared.and_then(|value| super::DocumentFont::measured(root, value));
    let mut report = BuiltCssCascadeReport::default();
    apply_unmodeled_decisions(
        root,
        &BTreeSet::new(),
        &unmodeled.winners,
        &unmodeled.unresolved,
        &mut report.unmodeled_winners_by_property,
        &mut report.elements_degraded_by_unmodeled,
    );
    if web_document_input(source_model) {
        shape_fonts(root, pass, &options);
    }
    // CSS Overflow 4 §webkit-line-clamp: a proven vertical legacy clamp becomes a
    // block container with `maxLines`; every other legacy box stays unresolved.
    line_clamp::apply(root, false);
    let page_initials = if complete_web_input && table.unknown_sheets.is_empty() {
        PageInitials::of(root, table, source_model.document_style.as_ref())
    } else {
        PageInitials::default()
    };
    composed::apply(root, &page_initials);
    // Completion can omit both absent and undecidable properties. Ask the
    // merged author + user-agent cascade which it was, only on demand.
    let proven_default = |id: &str, property: sm::StyleProperty| {
        if complete_web_input && table.unknown_sheets.is_empty() {
            proven_default(pass, id, property)
        } else {
            ComputedValueProjection::Unknown
        }
    };
    resolve_explicit_inherit_node(root, None, &proven_default, viewport, color_scheme);
    compose_grid_placement_node(root);
    compute_border_widths_node(root, viewport, color_scheme);
    compute_outline_widths_node(root);
    let unknown_sheets = applicable_unknown_sheets(table, viewport, color_scheme);
    if !unknown_sheets.is_empty() {
        degrade_element_attached_declarations(root, pass, &unknown_sheets, &mut log);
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
    report.rows = log.rows;
    report.decided_winner = log.winners;
    report.decided_absent = log.absent;
    report.still_unresolved = log.unresolved;
    report.still_unresolved_by_reason = log.unresolved_by_reason;
    report.undecided_container_rules = collect_undecided_container_rules(pass);
    if generates_boxes {
        generated::restore_rule_ids(&mut report);
    }
    // Only cross-round proof and what holds for the same tree can be reused after this pass.
    clear_custom_value_cache(tree.table_identity, true, Some(tree.evaluation_scope));
    super::DecidedPage {
        report,
        font: document_font,
        viewport_gutter: tree.viewport_gutter,
    }
}

/// The tree every decision of the pass reads, with the boxes `::before` and `::after` rules
/// generate. Caches of an earlier pass survive only when they are still true for it.
fn decision_tree(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    table: &sm::BuiltCssCascade,
    generates_boxes: bool,
    options: &MergedTableCascadeOptions<'_>,
) -> ElementTree {
    let source_index = index_source_nodes(source_model);
    let (table_id, table_digest) = cascade_table_identity(table);
    let mount_ancestors = source_model
        .document_style
        .as_ref()
        .map(|document| document.mount_ancestors.as_slice())
        .unwrap_or(&[]);
    let quiet_ms = options
        .settled_execution
        .then_some(source_model.executed_document.as_ref())
        .flatten()
        .and_then(|document| document.time.as_ref())
        .and_then(execution_quiet_ms);
    let prepared_tree = |root: &sm::Node| {
        let mut tree = build_tree(
            root,
            &source_index,
            options.color_scheme,
            options.dom_facts,
            mount_ancestors,
        );
        tree.font_minimums = options.fonts.minimums;
        tree.root_font_size = options.fonts.root;
        tree.scrollbar = options.scrollbar;
        tree.subject_index = Some(SubjectIndex::new(table));
        tree.table_identity = table_id;
        tree.evaluation_scope = next_evaluation_scope();
        tree.container_inline_sizes = options
            .proven_container_inline_sizes
            .iter()
            .filter(|(_, width)| width.is_finite() && **width >= 0.0)
            .filter_map(|(id, width)| Some((*tree.by_id.get(id)?, *width)))
            .collect();
        tree.execution_quiet_ms = quiet_ms;
        tree
    };
    let mut tree = prepared_tree(root);
    if generates_boxes {
        // Matching originating elements must not leave proofs behind for the
        // tree that also holds the generated boxes.
        tree.table_identity = next_table_identity();
        if generated::insert_candidates(root, table, &tree, options.viewport, options.color_scheme)
        {
            tree = prepared_tree(root);
        } else {
            tree.table_identity = table_id;
            tree.evaluation_scope = next_evaluation_scope();
        }
    }
    // Group facts are matched before `:target-current` can see them, so that prepass must
    // leave no proofs behind, as the generated-box prepass above.
    tree.table_identity = next_table_identity();
    tree.scroll_markers =
        scroll_marker_groups::facts(root, table, &tree, options.viewport, options.color_scheme);
    tree.table_identity = table_id;
    if !tree.scroll_markers.is_empty() {
        tree.evaluation_scope = next_evaluation_scope();
    }
    if page_gutter::may_exist(root, table) {
        // Lengths decided on the way still count the gutter in, so they leave no proofs either.
        tree.table_identity = next_table_identity();
        let pass = CascadePass {
            table,
            tree: &tree,
            viewport: options.viewport,
            color_scheme: options.color_scheme,
            settled_execution: options.settled_execution,
        };
        tree.viewport_gutter = page_gutter::before_lengths(root, pass, options.scrollbar);
        tree.table_identity = table_id;
        tree.evaluation_scope = next_evaluation_scope();
    }
    let environment = (
        table_id,
        cascade_environment_key(
            options.viewport,
            options.fonts.root,
            options.color_scheme,
            options.scrollbar.as_ref(),
            tree.viewport_gutter,
            options.proven_container_inline_sizes,
        ),
    );
    let relevant_attrs = cascade_relevant_attribute_names(table);
    let decided_tree = (
        environment.0,
        environment.1.clone(),
        tree_cascade_fingerprint(&tree, &relevant_attrs),
    );
    let same_environment =
        LAST_DECISION_ENVIRONMENT.with(|last| last.borrow().as_ref() == Some(&environment));
    let same_tree = LAST_DECISION_TREE.with(|last| {
        let last = last.borrow();
        let (last_tree, scope) = last.as_ref()?;
        (*last_tree == decided_tree).then_some(*scope)
    });
    clear_custom_value_cache(table_id, same_environment, same_tree);
    if let Some(before) = same_tree {
        hand_over_state_rows(before, tree.evaluation_scope);
    }
    if !same_environment {
        reset_identity_interns(table_digest.map(|digest| (digest, table_id)));
    }
    LAST_DECISION_ENVIRONMENT.with(|last| *last.borrow_mut() = Some(environment));
    let decided_tree = (decided_tree, tree.evaluation_scope);
    LAST_DECISION_TREE.with(|last| *last.borrow_mut() = Some(decided_tree));
    tree
}

/// Every stylesheet, user-agent and inline declaration that wins on its own element.
fn apply_rules(root: &mut sm::Node, pass: CascadePass<'_>) -> DecisionLog {
    writing_pass::remap_inline_sides(root, pass);
    let mut completion_properties =
        (*cascade_model_properties(pass.table, pass.tree.table_identity)).clone();
    completion_properties.extend(tree_presentation_properties(pass.tree));
    completion_properties.extend(properties_all_resets(root, pass.table));
    if pass.settled_execution {
        completion_properties.extend(settled_animation::completion_properties(
            pass.table,
            pass.tree.table_identity,
        ));
    }
    let mut collector = DecisionCollector::new(pass, &completion_properties);
    collector.collect(root);
    collector.collect_user_agent(root);
    apply_decisions(root, &collector.decisions);
    apply_inline_cascade_competition(root, pass);
    writing_pass::apply_writing_modes(root, pass);
    prefixed_axes::guard_inline_prefixed_axes(root);
    collector.log
}

/// The declarations of `root` as the whole pass leaves them, before any value is inherited.
pub(super) fn decide_own_declarations(root: &mut sm::Node, pass: CascadePass<'_>) {
    let mut log = apply_rules(root, pass);
    let unknown_sheets = applicable_unknown_sheets(pass.table, pass.viewport, pass.color_scheme);
    if !unknown_sheets.is_empty() {
        degrade_element_attached_declarations(root, pass, &unknown_sheets, &mut log);
    }
}

/// Inherited values, `text-align: match-parent` and the inherited css-wide keywords.
fn apply_inheritance(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    pass: CascadePass<'_>,
    options: &MergedTableCascadeOptions<'_>,
    unmodeled: &mut UnmodeledDecisions,
) {
    let CascadePass {
        viewport,
        color_scheme,
        ..
    } = pass;
    let (direction_contexts, initial_direction) = direction_contexts(pass);
    let (inherited, fonts) = inherited_context(root, source_model, pass, options.fonts);
    MatchParent {
        directions: &direction_contexts,
        viewport,
        color_scheme,
    }
    .resolve(
        root,
        &ParentText {
            align: inherited
                .get(&sm::StyleProperty::TextAlign)
                .map(|(value, _)| value.clone()),
            direction: initial_direction,
        },
    );
    let parent = ParentValues {
        context: &inherited,
        unresolved_visibility: None,
        fonts,
    };
    let mut wrapping = WrapCascade {
        pass,
        pending: &mut unmodeled.winners,
    };
    resolve_inherited_keywords_node(root, parent, pass, &mut wrapping);
}

fn shape_fonts(
    root: &mut sm::Node,
    pass: CascadePass<'_>,
    options: &MergedTableCascadeOptions<'_>,
) {
    let CascadePass {
        table,
        tree,
        viewport,
        color_scheme,
        settled_execution,
    } = pass;
    let inline_evidence = collect_font_inline_evidence(root, tree);
    let complete_web_input = options.complete_web_input
        && applicable_unknown_sheets(table, viewport, color_scheme).is_empty();
    let states = compute_font_input_states(
        table,
        tree,
        &inline_evidence,
        viewport,
        color_scheme,
        settled_execution,
        complete_web_input,
    );
    let initial_scalars = initial_font_scalars(tree, options.fonts.rem_basis());
    apply_font_shaping_resolution_node(
        root,
        &states,
        tree,
        &initial_scalars,
        &initial_scalars,
        viewport,
        color_scheme,
    );
}

/// The value of a property the pass left undeclared on an element, when it is proven.
fn proven_default(
    pass: CascadePass<'_>,
    id: &str,
    property: sm::StyleProperty,
) -> ComputedValueProjection {
    let Some(index) = pass.tree.by_id.get(id).copied() else {
        return ComputedValueProjection::Unknown;
    };
    let record = pass.tree.element(index);
    if record.attrs_open
        || record.opaque_component
        || record.inline_possible.style
        || record.namespace.is_svg()
    {
        return ComputedValueProjection::Unknown;
    }
    let Some((reference, css_property)) = inferred_reference(property) else {
        return ComputedValueProjection::Unknown;
    };
    let rule_ids = inferred_candidate_rule_ids(pass.table, pass.tree.table_identity, &css_property);
    let decision = decide_declaration(
        pass.at(index),
        property,
        &reference,
        Some(rule_ids),
        pass.settled_execution,
    );
    match decision {
        Decision::Winner { value, .. } if fits_model(property, &value) => {
            ComputedValueProjection::Value(value)
        }
        Decision::Absent => spec_initial_model_projection(property, pass.viewport),
        Decision::Winner { .. } | Decision::Unresolved { .. } => ComputedValueProjection::Unknown,
    }
}

fn user_agent_important_could_apply(
    ctx: ElementCascadeCtx<'_>,
    property: sm::StyleProperty,
) -> bool {
    let Some(css_property) = style_css_property(property) else {
        return true;
    };
    let css_properties = BTreeSet::from([css_property.to_owned()]);
    ctx.table
        .rules
        .iter()
        .enumerate()
        .any(|(rule_index, rule)| {
            rule.important
                && contribution(rule, &css_properties, None)
                    .is_some_and(|candidate| candidate.from.syntax == sm::StyleSyntax::UserAgent)
                && rule_state_uncached(rule, rule_index, ctx).0 != Tri::No
        })
}

/// Element-attached declarations (the `style` attribute) and presentation hints never
/// pass through the rule-table proof, but an unknown sheet's `!important` rules
/// outrank element-attached normal declarations. An element-attached important
/// declaration outranks every author declaration, so only a user-agent important
/// candidate that cannot be ruled out keeps it unresolved (CSS Cascade 5 §6.1).
fn degrade_element_attached_declarations(
    node: &mut sm::Node,
    pass: CascadePass<'_>,
    unknown_sheets: &[&sm::BuiltCssUnknownSheet],
    log: &mut DecisionLog,
) {
    if let sm::Node::Element(element) = node {
        let ctx = pass.of(element);
        for declaration in &mut element.style {
            if declaration.from.syntax != sm::StyleSyntax::Inline
                || matches!(declaration.value, sm::StyleValue::Unresolved { .. })
            {
                continue;
            }
            if declaration.important == Some(true)
                && ctx
                    .is_some_and(|ctx| !user_agent_important_could_apply(ctx, declaration.property))
            {
                continue;
            }
            let Decision::Unresolved {
                reason, reasons, ..
            } = unknown_sheet_unresolved(unknown_sheets)
            else {
                continue;
            };
            log.count_unresolved(&reason);
            declaration.value = sm::StyleValue::Unresolved {
                text: declaration.from.text.clone(),
                reason,
                refinement: None,
            };
            log.rows.push(BuiltCssCascadeRowReport {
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
        degrade_element_attached_declarations(child, pass, unknown_sheets, log);
    }
}
