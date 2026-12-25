//! Owns expanding container queries until their container sizes stop changing.

use super::{
    page_layout::PageLayout,
    step_times::{Step, StepTimes},
};
use dui_core::source_model::{self as sm};
use dui_expand::{ExpandError, ExpandedModel};
use dui_layout::LayoutInput;
use std::{collections::BTreeMap, time::Instant};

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
    let lap = Instant::now();
    let evidence = dui_layout_reads::geometry_evidence(root);
    let index = dui_layout_reads::measurement_elements(
        &evidence,
        model.built_css_cascade.as_ref(),
        cascade_report.map(cascade_decisions).as_ref(),
        execution_time,
    );
    crate::load_parts::note("l evidence and index", lap);
    let lap = Instant::now();
    let layout = PageLayout::of(fonts, model, input, index.inline_containment.clone())?;
    crate::load_parts::note("l PageLayout::of", lap);
    let lap = Instant::now();
    let sizes = dui_layout_reads::proven_container_inline_sizes(
        index,
        &layout.tree,
        &layout.facts,
        layout.texts.estimated_advances_only(),
        model.built_css_cascade.as_ref(),
    );
    crate::load_parts::note("l container sizes", lap);
    Ok((sizes, layout))
}

pub(crate) struct ContainerFixedPointExpansion {
    pub(crate) expanded: ExpandedModel,
    pub(crate) converged: bool,
    pub(crate) rounds: usize,
    pub(crate) proven_container_inline_sizes: BTreeMap<String, f64>,
    pub(crate) layout_error: Option<String>,
    /// The layout of `expanded`, where the containers asked for one.
    pub(crate) layout: Option<PageLayout>,
    pub(crate) times: StepTimes,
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
) -> Result<ContainerFixedPointExpansion, ExpandError> {
    let known = BTreeMap::new();
    expand_container_query_fixed_point_with(fonts, model, options, dui_expand::expand_model, &known)
}

type Expand =
    fn(&sm::SourceModel, &dui_expand::ExpandOptions) -> Result<ExpandedModel, ExpandError>;

/// `known` are the sizes in an earlier state of the document. If its layout proves them again,
/// they are the end that the rounds without them come to: no size in the proof depends on what
/// its container holds, so from the outermost one on there is only one.
pub(super) fn expand_container_query_fixed_point_with(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    options: &dui_expand::ExpandOptions,
    expand: Expand,
    known: &BTreeMap<String, f64>,
) -> Result<ContainerFixedPointExpansion, ExpandError> {
    let layout_viewport = options
        .viewport
        .and_then(|viewport| viewport.height.map(|height| (viewport.width, height)));
    let Some(viewport) = layout_viewport.filter(|_| model_has_container_queries(model)) else {
        let mut times = StepTimes::default();
        return Ok(ContainerFixedPointExpansion {
            expanded: times.time(Step::Style, || expand(model, options))?,
            converged: true,
            rounds: 1,
            proven_container_inline_sizes: BTreeMap::new(),
            layout_error: None,
            layout: None,
            times,
        });
    };
    let pages = ContainerRounds {
        model,
        options,
        viewport,
        expand,
    };
    let mut times = StepTimes::default();
    if !known.is_empty() {
        let round = pages.round(&mut times, fonts, known)?;
        if round.proven == *known {
            return Ok(round.settled(1, None, times));
        }
    }
    let mut proven = BTreeMap::new();
    let mut layout_error = None;
    for number in 1..=CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS {
        let mut round = pages.round(&mut times, fonts, &proven)?;
        if let Some(error) = round.layout_error.take() {
            layout_error.get_or_insert(error);
        }
        if round.proven == proven {
            return Ok(round.settled(number, layout_error, times));
        }
        // A proven container width must be a stable consequence of the structural
        // input proof: inline-size containment keeps the layout of contents from
        // feeding back into it, so a width that changes once proven — or a container
        // that drops out of the proven set — means the proof did not capture a real
        // dependency. Never iterate towards a moving target; fall back instead.
        let next = round.proven;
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
        expanded: times.time(Step::Style, || expand(model, &fallback_options))?,
        converged: false,
        rounds: CONTAINER_QUERY_FIXED_POINT_MAX_ROUNDS,
        proven_container_inline_sizes: BTreeMap::new(),
        layout_error,
        layout: None,
        times,
    })
}

struct ContainerRounds<'a> {
    model: &'a sm::SourceModel,
    options: &'a dui_expand::ExpandOptions,
    viewport: (f64, f64),
    expand: Expand,
}

/// An expansion with given container sizes, and those that its layout proves.
struct ContainerRound {
    expanded: ExpandedModel,
    proven: BTreeMap<String, f64>,
    layout: Option<PageLayout>,
    layout_error: Option<String>,
}

impl ContainerRounds<'_> {
    fn round(
        &self,
        times: &mut StepTimes,
        fonts: &mut crate::archive_text::FontSession<'_>,
        given: &BTreeMap<String, f64>,
    ) -> Result<ContainerRound, ExpandError> {
        let mut options = self.options.clone();
        options.proven_container_inline_sizes = given.clone();
        let expanded = times.time(Step::Style, || (self.expand)(self.model, &options))?;
        let (width, height) = self.viewport;
        let since = Instant::now();
        let sizes = layout_proven_container_sizes(
            fonts,
            &expanded.model,
            &options.component,
            width,
            height,
            options.root_font_size,
            Some(&expanded.report.built_css_cascade),
        );
        times.add(Step::Layout, since);
        let (proven, layout, layout_error) = match sizes {
            Ok((sizes, layout)) => (sizes, Some(layout), None),
            Err(error) => (BTreeMap::new(), None, Some(error)),
        };
        Ok(ContainerRound {
            expanded,
            proven,
            layout,
            layout_error,
        })
    }
}

impl ContainerRound {
    /// The end of the rounds, when this one proved the sizes that it was given.
    fn settled(
        self,
        rounds: usize,
        layout_error: Option<String>,
        times: StepTimes,
    ) -> ContainerFixedPointExpansion {
        ContainerFixedPointExpansion {
            expanded: self.expanded,
            converged: true,
            rounds,
            proven_container_inline_sizes: self.proven,
            layout_error,
            layout: self.layout,
            times,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::runtime_stylesheets::runtime_stylesheet_cascade, *};
    use crate::archive_text::FontSession;
    use serde_json::{Map, json};

    /// A container of 300 pixels in a page of 400, and an element inside whose color a query of
    /// its size decides.
    fn page() -> sm::SourceModel {
        let location = json!({"file":"a.html","line":1,"column":1,"start":0,"end":1});
        let file = |path: &str, language: &str| json!({"path":path,"language":language,"sha256":"0".repeat(64)});
        let element = |id: &str, class: &str, children: serde_json::Value| {
            json!({"kind":"element","id":id,"tag":"div","location":location,
                "props":{"className":{"kind":"literal","value":class}},"children":children})
        };
        // Nothing around the page can turn its lines, or the query would stay undecided.
        let around = |tag: &str| json!({"tag":tag,"closed":true,"classes":[],"attributes":{},"location":location});
        let inner = element("inner@0", "inner", json!([]));
        let root = element("root@0", "outer", json!([inner]));
        let mut model: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[file("a.html", "html"), file("browserless-runtime-stylesheet/0000-style.css", "css")],
            "components":[{"id":"page","name":"page","location":location,"root":root}],
            "documentStyle":{"mountAncestors":[around("html"), around("body")]}
        }))
        .expect("model");
        let css = "*{box-sizing:border-box}
            .outer{container-type:inline-size;width:300px}
            .inner{color:#010203}
            @container (min-width:250px){.inner{color:#ff0000}}";
        let execution = json!({"stylesheets": [
            {"kind": "style", "status": "readable", "media": "", "cssText": css},
        ]});
        let cascade = runtime_stylesheet_cascade(&execution, &Map::new());
        model.built_css_cascade = cascade.map(|(table, _)| table);
        model
    }

    #[test]
    fn known_container_sizes_come_to_the_same_page() {
        let model = page();
        let options = dui_expand::ExpandOptions {
            component: "page".to_owned(),
            values: Default::default(),
            viewport: Some(dui_expand::Viewport {
                width: 400.0,
                height: Some(400.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: Default::default(),
            }),
            root_font_size: Some(16.0),
            settled_execution: true,
            proven_container_inline_sizes: BTreeMap::new(),
        };
        let expand = |known: &BTreeMap<String, f64>| {
            let mut fonts = FontSession::new(std::path::Path::new("model.json"));
            let expand = dui_expand::expand_model;
            expand_container_query_fixed_point_with(&mut fonts, &model, &options, expand, known)
                .expect("expansion")
        };
        let new = expand(&BTreeMap::new());
        let sizes = &new.proven_container_inline_sizes;
        assert_eq!(sizes.values().copied().collect::<Vec<_>>(), [300.0]);
        let page = serde_json::to_value(&new.expanded.model.components[0]).expect("page");
        let inner = page["root"]["children"][0]["style"].as_array();
        let color = inner.and_then(|style| style.iter().find(|fact| fact["property"] == "color"));
        let color = color.and_then(|color| color["value"]["value"].as_str());
        assert_eq!(color, Some("#ff0000"), "{page:#}");
        assert!(new.rounds > 1);
        let mut other = sizes.clone();
        for width in other.values_mut() {
            *width = 100.0;
        }
        let gone = BTreeMap::from([("gone@0".to_owned(), 5.0)]);
        for (known, rounds) in [(sizes, 1), (&other, new.rounds), (&gone, new.rounds)] {
            let again = expand(known);
            assert_eq!(again.rounds, rounds);
            assert_eq!(again.proven_container_inline_sizes, *sizes);
            assert_eq!(again.expanded.model, new.expanded.model);
        }
    }
}
