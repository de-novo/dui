//! Expands every requested screen of a model.

use crate::document_defaults::{
    html_color_scheme, proven_document_color_scheme, proven_document_root_font_size,
};
use crate::drawability::model_drawability_counts;
use crate::equality_conditions::simplify_proven_equality_conditions;
use crate::expanded_ids::assign_expanded_ids;
use crate::expander::state::{ComponentExpansionContext, ComponentProps, Expander};
use crate::late_changes::LateChanges;
use crate::motion::placed::place;
use crate::motion::probe::Marks;
use crate::options::{ExpandError, ExpandOptions, ExpandedModel, error};
use crate::page_styles::select_page_styles;
use crate::refinements::strip_model_refinements;
use crate::{
    cascade, controls, document_ancestry, embedded, html_content, html_motion, published, viewport,
};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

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

/// What the document proves before any element is expanded.
struct DocumentDefaults {
    initial_font_size: f64,
    root_font_size: Option<f64>,
    color_scheme: Option<sm::ColorScheme>,
}

impl DocumentDefaults {
    fn of(model: &sm::SourceModel, options: &ExpandOptions) -> Self {
        let initial_font_size = options
            .viewport
            .map(|viewport| viewport.initial_font_size)
            .unwrap_or(16.0);
        Self {
            initial_font_size,
            root_font_size: options.root_font_size.or_else(|| {
                proven_document_root_font_size(model, options.viewport, initial_font_size)
            }),
            color_scheme: proven_document_color_scheme(model, options.viewport, initial_font_size),
        }
    }

    fn applied_to(&self, requested: &ExpandOptions) -> ExpandOptions {
        let mut options = requested.clone();
        if let Some(viewport) = &mut options.viewport {
            viewport.color_scheme = self.color_scheme;
            if let Some(root_font_size) = self.root_font_size {
                viewport.initial_font_size = root_font_size;
            }
        }
        options
    }
}

/// Expands the target component, inside the layouts its screens are shown in.
fn expand_target(
    expander: &mut Expander<'_>,
    model: &sm::SourceModel,
    options: &ExpandOptions,
    location: &sm::Location,
) -> Vec<sm::Node> {
    if !options.settled_execution {
        let chains: BTreeSet<&[String]> = model
            .screens
            .iter()
            .filter(|screen| screen.component == options.component)
            .map(|screen| screen.layout_chain.as_slice())
            .collect();
        if chains.len() > 1 {
            return vec![expander.placeholder_with_subject(
                format!(
                    "ambiguous route layoutChain across screens for component {}",
                    options.component
                ),
                "layout",
                location,
            )];
        }
        if let Some(chain) = chains.into_iter().next().filter(|chain| {
            !chain.is_empty()
                && !component_already_composes_layout_chain(model, &options.component, chain)
        }) {
            expander.report.notes.push(format!(
                "composed screen layoutChain: {}",
                chain.join(" -> ")
            ));
            let mut full_chain = chain.to_vec();
            full_chain.push(options.component.clone());
            return expander.expand_layout_chain(&full_chain, None, options.viewport, location);
        }
    }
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

/// Groups several expanded roots under one element.
fn single_root(
    expander: &mut Expander<'_>,
    expanded: Vec<sm::Node>,
    location: sm::Location,
) -> sm::Node {
    let children = match <[sm::Node; 1]>::try_from(expanded) {
        Ok([root]) => return root,
        Err(nodes) if nodes.is_empty() => {
            return expander.placeholder_with_subject("empty expansion", "empty", &location);
        }
        Err(nodes) => nodes,
    };
    expander.report.synthetic_root = true;
    expander.report.notes.push(
        "the target expansion produced zero or multiple root nodes; a structural div groups them"
            .to_owned(),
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
        embedded_document: None,
        children,
        shadow_root: None,
        location,
    })
}

pub(crate) fn expand_model_inner(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
    before_observer_delivery: bool,
    marks: &Marks,
) -> Result<ExpandedModel, ExpandError> {
    let request = Request {
        before_observer_delivery,
        marks,
        late_changes_apart: false,
    };
    expand(model, requested_options, &request).map(|(page, _)| page)
}

/// The page without its marks of late changes, and as it is with them where it has any.
pub(crate) fn expand_model_apart(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
) -> Result<(ExpandedModel, Option<ExpandedModel>), ExpandError> {
    let request = Request {
        before_observer_delivery: false,
        marks: &Marks::default(),
        late_changes_apart: requested_options.settled_execution,
    };
    expand(model, requested_options, &request)
}

/// How the styles of a page are decided.
struct Request<'a> {
    before_observer_delivery: bool,
    marks: &'a Marks,
    late_changes_apart: bool,
}

fn expand(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
    request: &Request<'_>,
) -> Result<(ExpandedModel, Option<ExpandedModel>), ExpandError> {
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
    let defaults = DocumentDefaults::of(model, requested_options);
    let options = &defaults.applied_to(requested_options);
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
    let mut expander = Expander::new(model, options);
    let expanded = expand_target(&mut expander, model, options, &target.location);
    let mut root = single_root(&mut expander, expanded, target.location.clone());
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
    let late_changes = if request.late_changes_apart {
        LateChanges::take(&mut root)
    } else {
        None
    };
    request.marks.put(&mut root);
    html_content::complete(&mut root);
    html_content::mark_focus(&mut root);
    expander.report.built_css_cascade = cascade::decide_built_css_cascade(
        &mut root,
        model,
        cascade::CascadeOptions {
            component: &options.component,
            viewport: options.viewport,
            base_initial_font_size: defaults.initial_font_size,
            color_scheme: defaults.color_scheme,
            dom_facts: &dom_facts,
            settled_execution: options.settled_execution,
            before_observer_delivery: request.before_observer_delivery,
            font_minimums: options.values.environment.font_minimums,
            scrollbar: options.values.environment.scrollbar,
            proven_container_inline_sizes: &options.proven_container_inline_sizes,
        },
    );
    let page = DecidedPage {
        model,
        target,
        options,
        defaults: &defaults,
        id_map: &id_map,
    };
    let Some(late_changes) = late_changes else {
        return Ok((page.finished(&mut expander, root)?, None));
    };
    let (marked, taken_back) = late_changes.marked(&root);
    let mut report = expander.report.clone();
    report.built_css_cascade.time_dependent = taken_back;
    let published = page.finished(&mut expander, root)?;
    expander.report = report;
    let measured = page.finished(&mut expander, marked)?;
    Ok((published, Some(measured)))
}

/// A page whose styles are decided.
struct DecidedPage<'a> {
    model: &'a sm::SourceModel,
    target: &'a sm::Component,
    options: &'a ExpandOptions,
    defaults: &'a DocumentDefaults,
    id_map: &'a BTreeMap<String, String>,
}

impl DecidedPage<'_> {
    /// Completes `root` and takes the report out of the expander.
    fn finished(
        &self,
        expander: &mut Expander<'_>,
        mut root: sm::Node,
    ) -> Result<ExpandedModel, ExpandError> {
        let Self {
            model,
            target,
            options,
            defaults,
            id_map,
        } = *self;
        simplify_proven_equality_conditions(&mut root);
        drop_empty_unresolved_values(&mut root);
        cascade::detach_generated_boxes(&mut root);
        // The style sheet does not see the box that a marquee moves.
        let mut moving = Vec::new();
        html_motion::add(&mut root, &mut moving);
        // Match against the full library above, then publish only the selected tree.
        let mut output = model.with_component_root(target, root);
        output.document_ancestry.clear();
        place(&mut output.animations, &expander.report.sources);
        output.animations.append(&mut moving);
        output.animations.sort_by(|a, b| a.id.cmp(&b.id));
        published::keep_component_screens(
            &mut output,
            &options.component,
            options.viewport,
            id_map,
            &expander.edge_target_values,
        );
        let color_scheme = defaults
            .color_scheme
            .or_else(|| html_color_scheme(&output, options.viewport));
        expand_controls(&mut output, expander, options, color_scheme)?;
        published::record_document_defaults(
            &mut output,
            &mut expander.report.notes,
            color_scheme,
            defaults.root_font_size,
            options.root_font_size.is_some(),
        );
        published::add_user_agent_files(&mut output, model);
        viewport::resolve_viewport_lengths(
            &mut output,
            options.viewport,
            options.values.environment.safe_area.unwrap_or_default(),
        );
        for component in &mut output.components {
            if component.id == options.component {
                embedded::expand_documents(&mut component.root, options)?;
            }
        }
        expander.report.refinement_values_removed = strip_model_refinements(&mut output);
        let (unresolved_declarations, unresolved_style_entries) = model_drawability_counts(&output);
        expander.report.unresolved_declarations_by_reason = unresolved_declarations;
        expander.report.unresolved_style_entries_by_reason = unresolved_style_entries;
        crate::text_selection::apply(
            &mut output,
            options.values.environment.text_selection.as_ref(),
            id_map,
        )?;
        published::record_inputs(&mut output, expander, &options.values);
        sm::validate(&output).map_err(|errors| {
            let first: Vec<_> = errors.iter().take(6).map(ToString::to_string).collect();
            error(first.join("; "))
        })?;
        Ok(ExpandedModel {
            model: output,
            report: std::mem::take(&mut expander.report),
        })
    }
}

fn expand_controls(
    output: &mut sm::SourceModel,
    expander: &mut Expander<'_>,
    options: &ExpandOptions,
    color_scheme: Option<sm::ColorScheme>,
) -> Result<(), ExpandError> {
    let color_scheme = color_scheme
        .or_else(|| options.viewport?.media.prefers_color_scheme)
        .unwrap_or(sm::ColorScheme::Light);
    for reason in dui_core::controls::expand(output, color_scheme).map_err(error)? {
        expander.count_placeholder(&reason);
    }
    Ok(())
}
