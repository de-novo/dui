//! Expands every requested screen of a model.

use crate::document_defaults::{
    html_color_scheme, proven_document_color_scheme, proven_document_root_font_size,
};
use crate::drawability::model_drawability_counts;
use crate::equality_conditions::simplify_proven_equality_conditions;
use crate::expanded_ids::assign_expanded_ids;
use crate::expander::state::{ComponentExpansionContext, ComponentProps, Expander};
use crate::options::{ExpandError, ExpandOptions, ExpandedModel, error};
use crate::page_styles::select_page_styles;
use crate::refinements::strip_model_refinements;
use crate::static_media::refine_static_font_screen_evidence;
use crate::{cascade, controls, document_ancestry, html_content, motion, viewport};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn expanded_edge_target(values: &[Option<Value>]) -> sm::Expr {
    if let Some(first) = values.first()
        && first.is_some()
        && values.iter().all(|value| value == first)
        && let Some(value) = first
    {
        return sm::Expr::Literal {
            value: value.clone(),
        };
    }
    sm::Expr::Opaque {
        text: "unproven edge target".into(),
        reads: vec![],
    }
}

/// Expand `options.component` inside a schema-v1 model. The source model is not mutated;
/// the returned model keeps every source fact, while the target root is a plain
/// element/text/layer/placeholder tree suitable for renderers that implement only those
/// node kinds.
/// An empty unresolved CSS text is schema-invalid evidence. It arises from valid-but-empty
/// inputs such as whitespace-only custom property values. The value is unknown, never wrong:
/// drop the entry rather than emitting invalid evidence or failing the expansion.
fn drop_empty_unresolved_values(node: &mut sm::Node) {
    match node {
        sm::Node::Element(element) => {
            element.style.retain(|entry| {
                !matches!(
                    &entry.value,
                    sm::StyleValue::Unresolved { text, .. } if text.trim().is_empty()
                )
            });
            for child in &mut element.children {
                drop_empty_unresolved_values(child);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                drop_empty_unresolved_values(child);
            }
        }
        _ => {}
    }
}

fn component_already_composes_layout_chain(
    model: &sm::SourceModel,
    component_id: &str,
    chain: &[String],
) -> bool {
    let Some(component) = model.component(component_id) else {
        return false;
    };
    let mut current = &component.root;
    for layout in chain {
        let sm::Node::Instance(instance) = current else {
            return false;
        };
        if instance.component != *layout || instance.children.len() != 1 {
            return false;
        }
        current = &instance.children[0];
    }
    true
}

pub(crate) fn expand_model_inner(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
    before_observer_delivery: bool,
    marks: &motion::Marks,
) -> Result<ExpandedModel, ExpandError> {
    let mut scoped;
    let model = if model
        .document_style
        .as_ref()
        .is_some_and(|doc| doc.page_styles.is_some())
    {
        scoped = model.clone();
        select_page_styles(&mut scoped, &requested_options.component)?;
        &scoped
    } else {
        model
    };
    let mut options = requested_options.clone();
    let base_initial_font_size = options
        .viewport
        .map(|viewport| viewport.initial_font_size)
        .unwrap_or(16.0);
    let proven_root_font_size =
        proven_document_root_font_size(model, options.viewport, base_initial_font_size);
    let proven_color_scheme =
        proven_document_color_scheme(model, options.viewport, base_initial_font_size);
    let selected_root_font_size = options.root_font_size.or(proven_root_font_size);
    if let Some(viewport) = &mut options.viewport {
        viewport.color_scheme = proven_color_scheme;
        if let Some(root_font_size) = selected_root_font_size {
            viewport.initial_font_size = root_font_size;
        }
    }
    let options = &options;
    let Some(target) = model
        .components
        .iter()
        .find(|component| component.id == options.component)
    else {
        return Err(error(format!(
            "component {:?} does not exist in the model",
            options.component
        )));
    };
    let target_location = target.location.clone();
    let mut expander = Expander::new(model, options);
    let mut expanded = if options.settled_execution {
        expander.expand_component(
            &options.component,
            ComponentProps {
                values: BTreeMap::new(),
                unproven: BTreeMap::new(),
                class_values: BTreeMap::new(),
            },
            &[],
            ComponentExpansionContext {
                contexts: None,
                open_props: false,
                viewport: options.viewport,
                route_outlet: None,
            },
        )
    } else {
        let mut distinct_chains: BTreeSet<&[String]> = BTreeSet::new();
        for screen in &model.screens {
            if screen.component == options.component {
                distinct_chains.insert(screen.layout_chain.as_slice());
            }
        }
        if distinct_chains.len() > 1 {
            vec![expander.placeholder_with_subject(
                format!(
                    "ambiguous route layoutChain across screens for component {}",
                    options.component
                ),
                "layout",
                &target_location,
            )]
        } else if let Some(chain) = distinct_chains.into_iter().next().filter(|chain| {
            !chain.is_empty()
                && !component_already_composes_layout_chain(model, &options.component, chain)
        }) {
            expander.report.notes.push(format!(
                "composed screen layoutChain: {}",
                chain.join(" -> ")
            ));
            let mut full_chain = chain.to_vec();
            full_chain.push(options.component.clone());
            expander.expand_layout_chain(&full_chain, None, options.viewport, &target_location)
        } else {
            expander.expand_component(
                &options.component,
                ComponentProps {
                    values: BTreeMap::new(),
                    unproven: BTreeMap::new(),
                    class_values: BTreeMap::new(),
                },
                &[],
                ComponentExpansionContext {
                    contexts: None,
                    open_props: false,
                    viewport: options.viewport,
                    route_outlet: None,
                },
            )
        }
    };
    if expanded.is_empty() {
        expanded =
            vec![expander.placeholder_with_subject("empty expansion", "empty", &target_location)];
    }
    let synthetic_root = expanded.len() != 1;
    let root = if synthetic_root {
        expander.report.notes.push(
            "the target expansion produced zero or multiple root nodes; a structural div groups them".to_owned(),
        );
        sm::Node::Element(sm::Element {
            prop_sources: vec![],
            id: "dui-expand-root".to_owned(),
            tag: "div".to_owned(),
            role: Some(sm::ElementRole::Container),
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children: expanded,
            shadow_root: None,
            location: target_location,
        })
    } else {
        expanded.remove(0)
    };
    expander.report.synthetic_root = synthetic_root;
    let mut root = root;
    let ancestry = document_ancestry::apply_document_ancestry_proofs(
        &mut root,
        model,
        &options.component,
        &options.values,
        options.settled_execution,
    );
    expander.report.document_ancestry_proofs_applied = ancestry.applied;
    expander.report.document_ancestry_proofs_rejected = ancestry.rejected;
    let (id_map, dom_facts) = assign_expanded_ids(
        &mut root,
        &options.component,
        &expander.dom_instance_source_ids,
        &expander.dom_facts,
        &mut expander.report.sources,
    );
    controls::name_slots(&mut root);
    drop_empty_unresolved_values(&mut root);
    marks.put(&mut root);
    html_content::complete(&mut root);
    html_content::mark_focus(&mut root);
    expander.report.built_css_cascade = cascade::decide_built_css_cascade(
        &mut root,
        model,
        cascade::CascadeOptions {
            component: &options.component,
            viewport: options.viewport,
            base_initial_font_size,
            color_scheme: proven_color_scheme,
            dom_facts: &dom_facts,
            settled_execution: options.settled_execution,
            before_observer_delivery,
            font_minimums: options.values.environment.font_minimums,
            scrollbar: options.values.environment.scrollbar,
            proven_container_inline_sizes: &options.proven_container_inline_sizes,
        },
    );
    simplify_proven_equality_conditions(&mut root);
    drop_empty_unresolved_values(&mut root);
    cascade::detach_generated_boxes(&mut root);
    // Match against the full library above, then publish only the selected tree.
    let mut output = model.with_component_root(target, root);
    output.document_ancestry.clear();
    motion::place(&mut output.animations, &expander.report.sources);
    for motion in &mut output.motion {
        if let Some(mapped) = id_map.get(&motion.target) {
            motion.target = mapped.clone();
        }
    }
    for edge in &mut output.edges {
        if let Some(values) = expander.edge_target_values.get(&edge.id)
            && let sm::EdgeTarget::Opaque { expr } = &mut edge.to
        {
            *expr = expanded_edge_target(values);
        }
        if let Some(mapped) = id_map.get(&edge.from) {
            edge.from = mapped.clone();
        }
    }
    output
        .screens
        .retain(|screen| screen.component == options.component);
    for screen in &mut output.screens {
        screen.layout_chain.clear();
    }
    if let Some(document_style) = &mut output.document_style {
        refine_static_font_screen_evidence(document_style, options.viewport);
        document_style
            .display_classes
            .retain(|component, _| component == "*" || component == &options.component);
        let target_screens: BTreeSet<&str> = output
            .screens
            .iter()
            .map(|screen| screen.id.as_str())
            .collect();
        document_style
            .style_evidence
            .retain(|evidence| target_screens.contains(evidence.screen.as_str()));
        // Schema-v1 models written before screen-scoped style evidence existed already
        // carry document-level external stylesheet facts. Those sheets are not part of the
        // author cascade, so expose them through the same additive incomplete-evidence
        // marker rather than silently dropping the evidence during expansion.
        let external_stylesheets = document_style.external_stylesheets.clone();
        if !external_stylesheets.is_empty() {
            let screens: Vec<String> = output
                .screens
                .iter()
                .map(|screen| screen.id.clone())
                .collect();
            for screen in screens {
                for href in &external_stylesheets {
                    document_style.record_style_evidence(
                        &screen,
                        Some(sm::StyleEvidenceKind::StylesheetLink),
                        Some(sm::UnreadableStylesheet {
                            href: href.clone(),
                            reason: "external stylesheet rules are unavailable without fetching"
                                .into(),
                        }),
                    );
                }
            }
        }
        if document_style.is_empty() {
            output.document_style = None;
        }
    }
    for motion in &mut output.motion {
        if let Some(mapped) = id_map.get(&motion.target) {
            motion.target = mapped.clone();
        }
    }
    output
        .motion
        .retain(|motion| id_map.values().any(|id| id == &motion.target));
    let screens: BTreeSet<String> = output
        .screens
        .iter()
        .map(|screen| screen.id.clone())
        .collect();
    for edge in &mut output.edges {
        if let Some(mapped) = id_map.get(&edge.from) {
            edge.from = mapped.clone();
        }
    }
    output.edges.retain(|edge| {
        id_map.values().any(|id| id == &edge.from)
            && match &edge.to {
                sm::EdgeTarget::Screen { screen } => screens.contains(screen),
                sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => true,
            }
    });
    let proven_color_scheme =
        proven_color_scheme.or_else(|| html_color_scheme(&output, options.viewport));
    let control_scheme = proven_color_scheme
        .or_else(|| options.viewport?.media.prefers_color_scheme)
        .unwrap_or(sm::ColorScheme::Light);
    for reason in dui_core::controls::expand(&mut output, control_scheme).map_err(error)? {
        expander.report.placeholders += 1;
        *expander
            .report
            .placeholders_by_reason
            .entry(reason)
            .or_default() += 1;
    }
    if let Some(color_scheme) = proven_color_scheme {
        let document_style = output.document_style.get_or_insert_with(Default::default);
        document_style.color_scheme = Some(color_scheme);
        expander.report.notes.push(format!(
            "document color scheme proven from documentStyle.root: {}",
            match color_scheme {
                sm::ColorScheme::Light => "light",
                sm::ColorScheme::Dark => "dark",
            }
        ));
    }
    if let Some(root_font_size) = selected_root_font_size {
        let document_style = output.document_style.get_or_insert_with(Default::default);
        document_style.root_font_size = Some(sm::Length {
            value: root_font_size,
            unit: sm::LengthUnit::Px,
        });
        expander
            .report
            .notes
            .push(if options.root_font_size.is_some() {
                format!("root font size uses the explicit {root_font_size}px override")
            } else {
                format!("root font size proven from documentStyle.root: {root_font_size}px")
            });
    } else {
        expander.report.notes.push(
            "document root font size is unproven; renderers use their visible 16px fallback"
                .to_owned(),
        );
    }
    let web_input = cascade::web_document_input(model);
    if web_input
        && !output
            .files
            .iter()
            .any(|file| file.path == dui_css::ua::html_user_agent_source_file().path)
    {
        output
            .files
            .push(dui_css::ua::html_user_agent_source_file());
        for file in [
            dui_css::ua::svg_user_agent_source_file(),
            dui_css::ua::chromium_ua_baseline_source_file(),
        ] {
            if !output.files.iter().any(|known| known.path == file.path) {
                output.files.push(file);
            }
        }
        output
            .files
            .sort_by(|left, right| left.path.cmp(&right.path));
    }
    viewport::resolve_viewport_lengths(
        &mut output,
        options.viewport,
        options.values.environment.safe_area.unwrap_or_default(),
    );
    expander.report.refinement_values_removed = strip_model_refinements(&mut output);
    let (unresolved_declarations, unresolved_style_entries) = model_drawability_counts(&output);
    expander.report.unresolved_declarations_by_reason = unresolved_declarations;
    expander.report.unresolved_style_entries_by_reason = unresolved_style_entries;
    output.viewport_values = expander.viewport_values.clone();
    crate::text_selection::apply(
        &mut output,
        options.values.environment.text_selection.as_ref(),
        &id_map,
    )?;
    output.environment = Some(sm::ExpansionEnvironment {
        language: options.values.environment.language.clone(),
        language_source: options.values.environment.language_source,
        font_minimums: options.values.environment.font_minimums,
        scrollbar: options.values.environment.scrollbar,
        safe_area: options.values.environment.safe_area,
    });
    expander.report.environment = output
        .environment
        .clone()
        .unwrap_or_else(sm::ExpansionEnvironment::default);
    for (slot, value) in &options.values.slots {
        if let Some(provenance) = options.values.slot_provenance.get(slot)
            && provenance.starts_with("mock:")
        {
            output.mock_values.push(sm::MockValue {
                slot: Some(slot.clone()),
                expression: None,
                value: value.clone(),
                provenance: provenance.clone(),
            });
        }
    }
    for (expression, value) in &options.values.expressions {
        if let Some(provenance) = options.values.expression_provenance.get(expression)
            && provenance.starts_with("mock:")
        {
            output.mock_values.push(sm::MockValue {
                slot: None,
                expression: Some(expression.clone()),
                value: value.clone(),
                provenance: provenance.clone(),
            });
        }
    }
    output.mock_values.sort_by(|left, right| {
        left.slot
            .cmp(&right.slot)
            .then(left.expression.cmp(&right.expression))
    });
    dui_core::source_model::validate(&output).map_err(|errors| {
        error(
            errors
                .iter()
                .take(6)
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; "),
        )
    })?;
    Ok(ExpandedModel {
        model: output,
        report: expander.report,
    })
}
