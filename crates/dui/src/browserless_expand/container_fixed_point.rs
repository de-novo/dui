//! Owns expanding container queries until their container sizes stop changing.

use super::page_layout::PageLayout;
use dui_core::source_model::{self as sm};
use dui_layout::LayoutInput;
use std::collections::BTreeMap;

/// What layout answers need from the expansion report, so that they never depend on expansion.
pub(super) fn cascade_decisions(
    report: &dui_expand::BuiltCssCascadeReport,
) -> dui_layout_reads::CascadeDecisions<'_> {
    dui_layout_reads::CascadeDecisions {
        undecided_container_elements: report
            .undecided_container_rules
            .keys()
            .map(String::as_str)
            .collect(),
        possible_quote_content_elements: &report.possible_quote_content_elements,
        quote_content_unknown: report.quote_content_unknown,
    }
}

/// Content-box inline sizes that the current expanded model's layout proves for query
/// containers, and that layout. This helper is the shell bridge between `dui-layout` and expansion; the
/// expander receives the returned facts later as plain input and never depends on layout.
fn layout_proven_container_sizes(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    component: &str,
    width: f64,
    height: f64,
    root_font_size: Option<f64>,
    cascade_report: Option<&dui_expand::BuiltCssCascadeReport>,
) -> Result<(BTreeMap<String, f64>, PageLayout), String> {
    let input = LayoutInput {
        component: component.to_owned(),
        width,
        height,
        root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let root = &model
        .components
        .iter()
        .find(|candidate| candidate.id == component)
        .ok_or_else(|| format!("layout-unavailable: missing component {component}"))?
        .root;
    let execution_time = model
        .executed_document
        .as_ref()
        .and_then(|document| document.time.as_ref());
    let evidence = dui_layout_reads::geometry_evidence(root);
    let index = dui_layout_reads::measurement_elements(
        &evidence,
        model.built_css_cascade.as_ref(),
        cascade_report.map(cascade_decisions).as_ref(),
        execution_time,
    );
    let layout = PageLayout::of(fonts, model, input, index.inline_containment.clone())?;
    let sizes = dui_layout_reads::proven_container_inline_sizes(
        index,
        &layout.tree,
        &layout.facts,
        layout.texts.estimated_advances_only(),
        model.built_css_cascade.as_ref(),
    );
    Ok((sizes, layout))
}

pub(crate) struct ContainerFixedPointExpansion {
    pub(crate) expanded: dui_expand::ExpandedModel,
    pub(crate) converged: bool,
    pub(crate) rounds: usize,
    pub(crate) proven_container_inline_sizes: BTreeMap<String, f64>,
    pub(crate) layout_error: Option<String>,
    /// The layout of `expanded`, where the containers asked for one.
    pub(crate) layout: Option<PageLayout>,
}

pub(crate) const CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS: usize = 4;

fn model_has_container_queries(model: &sm::SourceModel) -> bool {
    model
        .built_css_cascade
        .as_ref()
        .is_some_and(|table| table.rules.iter().any(|rule| !rule.containers.is_empty()))
}

/// Run the bounded cascade/layout fixed point for the static expansion path. Facts are
/// only added when a layout of the expansion that will consume them proves them; when the
/// small bound is not enough, the conservative result is a fresh expansion without those
/// input facts rather than a possibly unstable width.
pub(crate) fn expand_container_query_fixed_point(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    options: &dui_expand::ExpandOptions,
) -> Result<ContainerFixedPointExpansion, dui_expand::ExpandError> {
    expand_container_query_fixed_point_with(fonts, model, options, dui_expand::expand_model)
}

pub(super) fn expand_container_query_fixed_point_with(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    options: &dui_expand::ExpandOptions,
    expand: fn(
        &sm::SourceModel,
        &dui_expand::ExpandOptions,
    ) -> Result<dui_expand::ExpandedModel, dui_expand::ExpandError>,
) -> Result<ContainerFixedPointExpansion, dui_expand::ExpandError> {
    if !model_has_container_queries(model) {
        return Ok(ContainerFixedPointExpansion {
            expanded: expand(model, options)?,
            converged: true,
            rounds: 1,
            proven_container_inline_sizes: BTreeMap::new(),
            layout_error: None,
            layout: None,
        });
    }
    let layout_viewport = options
        .viewport
        .and_then(|viewport| viewport.height.map(|height| (viewport.width, height)));
    let Some((width, height)) = layout_viewport else {
        return Ok(ContainerFixedPointExpansion {
            expanded: expand(model, options)?,
            converged: true,
            rounds: 1,
            proven_container_inline_sizes: BTreeMap::new(),
            layout_error: None,
            layout: None,
        });
    };
    let mut proven = BTreeMap::new();
    let mut layout_error = None;
    for round in 1..=CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS {
        let mut round_options = options.clone();
        round_options.proven_container_inline_sizes = proven.clone();
        let expanded = expand(model, &round_options)?;
        let (next, layout) = match layout_proven_container_sizes(
            fonts,
            &expanded.model,
            &options.component,
            width,
            height,
            options.root_font_size,
            Some(&expanded.report.built_css_cascade),
        ) {
            Ok((sizes, layout)) => (sizes, Some(layout)),
            Err(error) => {
                layout_error.get_or_insert(error);
                (BTreeMap::new(), None)
            }
        };
        if next == proven {
            return Ok(ContainerFixedPointExpansion {
                expanded,
                converged: true,
                rounds: round,
                proven_container_inline_sizes: proven,
                layout_error,
                layout,
            });
        }
        // A proven container width must be a stable consequence of the structural
        // input proof: inline-size containment keeps the layout of contents from
        // feeding back into it, so a width that changes once proven — or a container
        // that drops out of the proven set — means the proof did not capture a real
        // dependency. Never iterate towards a moving target; fall back instead.
        let unstable = proven
            .iter()
            .any(|(id, width)| next.get(id).is_none_or(|next_width| next_width != width));
        if unstable {
            break;
        }
        proven = next;
    }
    let mut fallback_options = options.clone();
    fallback_options.proven_container_inline_sizes.clear();
    Ok(ContainerFixedPointExpansion {
        expanded: expand(model, &fallback_options)?,
        converged: false,
        rounds: CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS,
        proven_container_inline_sizes: BTreeMap::new(),
        layout_error,
        layout: None,
    })
}
