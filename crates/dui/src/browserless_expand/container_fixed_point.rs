//! Owns expanding container queries until their container sizes stop changing.

use super::{
    page_layout::{OpenBars, PageLayout},
    step_times::{Step, StepTimes},
};
use dui_core::source_model::{self as sm};
use dui_expand::{ExpandError, ExpandedModel};
use dui_layout::LayoutInput;
use std::collections::BTreeMap;

mod bar_search;
pub(super) use bar_search::{BarSearch, expand_without_bars};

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
pub(super) fn layout_proven_container_sizes(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    input: LayoutInput,
    cascade_report: Option<&dui_expand::BuiltCssCascadeReport>,
    bars: OpenBars,
) -> Result<(BTreeMap<String, f64>, PageLayout), String> {
    let component = &input.component;
    let root = &model
        .components
        .iter()
        .find(|candidate| candidate.id == *component)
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
    let mut layout = PageLayout::of(fonts, model, input, index.inline_containment.clone(), bars)?;
    let (sizes, proofs) = dui_layout_reads::container_sizes_and_proofs(
        index,
        &layout.tree,
        &layout.facts,
        layout.texts.estimated_advances_only(),
        model.built_css_cascade.as_ref(),
    );
    layout.keep_evidence(evidence, proofs);
    Ok((sizes, layout))
}

pub(crate) struct ContainerFixedPointExpansion {
    pub(crate) expanded: ExpandedModel,
    pub(crate) converged: bool,
    pub(crate) rounds: usize,
    pub(crate) proven_container_inline_sizes: BTreeMap<String, f64>,
    /// The same sizes by the place of the container, for a later state of the document.
    pub(crate) sizes_by_place: BTreeMap<String, f64>,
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

pub(super) type Expand =
    fn(&sm::SourceModel, &dui_expand::ExpandOptions) -> Result<ExpandedModel, ExpandError>;

/// `known` are the sizes in an earlier state of the document, by the place of the container: the
/// page may have got other elements since. If its layout proves them again,
/// they are the end that the rounds without them come to: no size in the proof depends on what
/// its container holds, so from the outermost one on there is only one.
pub(super) fn expand_container_query_fixed_point_with(
    fonts: &mut crate::archive_text::FontSession<'_>,
    model: &sm::SourceModel,
    options: &dui_expand::ExpandOptions,
    expand: Expand,
    known: &BTreeMap<String, f64>,
) -> Result<ContainerFixedPointExpansion, ExpandError> {
    let Some(pages) = ContainerRounds::of(model, options, expand) else {
        let mut times = StepTimes::default();
        return Ok(ContainerFixedPointExpansion {
            expanded: times.time(Step::Style, || expand(model, options))?,
            converged: true,
            rounds: 1,
            proven_container_inline_sizes: BTreeMap::new(),
            sizes_by_place: BTreeMap::new(),
            layout_error: None,
            layout: None,
            times,
        });
    };
    let mut times = StepTimes::default();
    if !known.is_empty() {
        let round = pages.round(&mut times, fonts, known)?;
        if pages.by_place(&round) == *known {
            return Ok(pages.settled(round, 1, None, times));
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
            return Ok(pages.settled(round, number, layout_error, times));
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
        sizes_by_place: BTreeMap::new(),
        layout_error,
        layout: None,
        times,
    })
}

/// The sizes of the query containers in one state of a document after another. Each expansion
/// starts with those that the states before left, under the same rule as any known size: they
/// count only when its own layout proves all of them again.
#[derive(Default)]
pub(super) struct SeenContainers(BTreeMap<String, f64>);

impl SeenContainers {
    /// Adds `sizes` by place, from a layout elsewhere.
    pub(super) fn note(&mut self, sizes: &BTreeMap<String, f64>) {
        self.0
            .extend(sizes.iter().map(|(place, size)| (place.clone(), *size)));
    }

    /// Expands `model`, the next state.
    pub(super) fn expand(
        &mut self,
        fonts: &mut crate::archive_text::FontSession<'_>,
        model: &sm::SourceModel,
        options: &dui_expand::ExpandOptions,
    ) -> Result<ContainerFixedPointExpansion, ExpandError> {
        // A document that is still being built has some of the containers only.
        let mut components = model.components.iter();
        let known = components
            .find(|component| component.id == options.component)
            .map(|component| dui_expand::sizes_of_places_in(&component.root, &self.0))
            .unwrap_or_default();
        let expand = dui_expand::expand_model;
        let expansion =
            expand_container_query_fixed_point_with(fonts, model, options, expand, &known)?;
        // What this state does not prove any more is not offered to the next one.
        self.0.retain(|place, _| !known.contains_key(place));
        self.note(&expansion.sizes_by_place);
        Ok(expansion)
    }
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

impl<'a> ContainerRounds<'a> {
    /// None for a page without container queries, or without a viewport to lay it out in.
    fn of(
        model: &'a sm::SourceModel,
        options: &'a dui_expand::ExpandOptions,
        expand: Expand,
    ) -> Option<Self> {
        let viewport = options.viewport?;
        let viewport = (viewport.width, viewport.height?);
        model_has_container_queries(model).then_some(Self {
            model,
            options,
            viewport,
            expand,
        })
    }

    fn round(
        &self,
        times: &mut StepTimes,
        fonts: &mut crate::archive_text::FontSession<'_>,
        given: &BTreeMap<String, f64>,
    ) -> Result<ContainerRound, ExpandError> {
        let expanded = self.styles(times, given)?;
        Ok(self.laid_out(times, fonts, expanded))
    }

    fn styles(
        &self,
        times: &mut StepTimes,
        given: &BTreeMap<String, f64>,
    ) -> Result<ExpandedModel, ExpandError> {
        let mut options = self.options.clone();
        options.proven_container_inline_sizes = given.clone();
        times.time(Step::Style, || (self.expand)(self.model, &options))
    }

    /// `expanded` with a layout that takes nothing for granted.
    fn laid_out(
        &self,
        times: &mut StepTimes,
        fonts: &mut crate::archive_text::FontSession<'_>,
        expanded: ExpandedModel,
    ) -> ContainerRound {
        let sizes = self.layout(times, fonts, &expanded, OpenBars::Open);
        let (proven, layout, layout_error) = match sizes {
            Ok((sizes, layout)) => (sizes, Some(layout), None),
            Err(error) => (BTreeMap::new(), None, Some(error)),
        };
        ContainerRound {
            expanded,
            proven,
            layout,
            layout_error,
        }
    }

    fn layout(
        &self,
        times: &mut StepTimes,
        fonts: &mut crate::archive_text::FontSession<'_>,
        expanded: &ExpandedModel,
        bars: OpenBars,
    ) -> Result<(BTreeMap<String, f64>, PageLayout), String> {
        let (width, height) = self.viewport;
        let input = LayoutInput {
            component: self.options.component.clone(),
            width,
            height,
            root_font_size: self.options.root_font_size,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let report = &expanded.report.built_css_cascade;
        times.time(Step::Layout, || {
            layout_proven_container_sizes(fonts, &expanded.model, input, Some(report), bars)
        })
    }

    fn by_place(&self, round: &ContainerRound) -> BTreeMap<String, f64> {
        let mut components = round.expanded.model.components.iter();
        components
            .find(|component| component.id == self.options.component)
            .map(|component| dui_expand::sizes_by_place(&component.root, &round.proven))
            .unwrap_or_default()
    }

    /// The end of the rounds, when `round` proved the sizes that it was given.
    fn settled(
        &self,
        round: ContainerRound,
        rounds: usize,
        layout_error: Option<String>,
        times: StepTimes,
    ) -> ContainerFixedPointExpansion {
        ContainerFixedPointExpansion {
            sizes_by_place: self.by_place(&round),
            expanded: round.expanded,
            converged: true,
            rounds,
            proven_container_inline_sizes: round.proven,
            layout_error,
            layout: round.layout,
            times,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::{
        super::{
            measurement_feedback::{MeasurementViewport, measurement_feedback},
            runtime_stylesheets::runtime_stylesheet_cascade,
        },
        *,
    };
    use crate::archive_text::FontSession;
    use serde_json::{Map, Value, json};

    fn location() -> Value {
        json!({"file":"a.html","line":1,"column":1,"start":0,"end":1})
    }

    /// An element, with its place in the document where `place` is not empty.
    fn element(id: &str, tag: &str, class: &str, place: &str, children: Value) -> Value {
        let mut element = json!({"kind":"element","id":id,"tag":tag,"location":location(),
            "props":{"className":{"kind":"literal","value":class}},"children":children});
        if !place.is_empty() {
            element["props"]["data-dui-execution-xpath"] = json!({"kind":"literal","value":place});
        }
        element
    }

    fn document(root: &Value, css: &str) -> sm::SourceModel {
        let file = |path: &str, language: &str| json!({"path":path,"language":language,"sha256":"0".repeat(64)});
        // Nothing around the page can turn its lines, or the query would stay undecided.
        let around = |tag: &str| json!({"tag":tag,"closed":true,"classes":[],"attributes":{},"location":location()});
        let mut model: sm::SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[file("a.html", "html"), file("browserless-runtime-stylesheet/0000-style.css", "css")],
            "components":[{"id":"page","name":"page","location":location(),"root":root}],
            "documentStyle":{"mountAncestors":[around("html"), around("body")]}
        }))
        .expect("model");
        let execution = json!({"stylesheets": [
            {"kind": "style", "status": "readable", "media": "", "cssText": css},
        ]});
        let cascade = runtime_stylesheet_cascade(&execution, &Map::new());
        model.built_css_cascade = cascade.map(|(table, _)| table);
        model
    }

    const STYLES: &str = "*{box-sizing:border-box}
        .outer{container-type:inline-size;width:300px}
        .small{width:200px}
        .inner{color:#010203}
        @container (min-width:250px){.inner{color:#ff0000}}";

    /// A container of 300 pixels in a page of 400, and an element inside whose color a query of
    /// its size decides.
    fn page() -> sm::SourceModel {
        let inner = element("inner@0", "div", "inner", "", json!([]));
        document(
            &element("root@0", "div", "outer", "", json!([inner])),
            STYLES,
        )
    }

    /// One container after another, each with its class and place, behind `added` elements.
    fn row(added: usize, containers: &[(&str, &str)]) -> sm::SourceModel {
        let added = (0..added).map(|at| element(&format!("added@{at}"), "p", "", "", json!([])));
        let containers = containers.iter().enumerate().map(|(at, (class, place))| {
            let inner = element(&format!("inner@{at}"), "div", "inner", "", json!([]));
            element(&format!("outer@{at}"), "div", class, place, json!([inner]))
        });
        let children: Vec<Value> = added.chain(containers).collect();
        let root = element(
            "root@0",
            "main",
            "",
            "/html[1]/body[1]/main[1]",
            json!(children),
        );
        document(&root, STYLES)
    }

    fn options() -> dui_expand::ExpandOptions {
        dui_expand::ExpandOptions {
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
        }
    }

    fn expand_with(
        model: &sm::SourceModel,
        known: &BTreeMap<String, f64>,
    ) -> ContainerFixedPointExpansion {
        let mut fonts = FontSession::new(std::path::Path::new("model.json"));
        let expand = dui_expand::expand_model;
        expand_container_query_fixed_point_with(&mut fonts, model, &options(), expand, known)
            .expect("expansion")
    }

    /// How often the styles of the page were worked out.
    fn style_passes(expansion: &ContainerFixedPointExpansion) -> u64 {
        let times = serde_json::to_value(&expansion.times).expect("times");
        times["style"]["count"].as_u64().expect("a count")
    }

    const FIRST: &str = "/html[1]/body[1]/main[1]/div[1]";
    const SECOND: &str = "/html[1]/body[1]/main[1]/div[2]";
    const THIRD: &str = "/html[1]/body[1]/main[1]/div[3]";

    #[test]
    fn elements_added_before_a_container_leave_its_size_known() {
        let containers = [("outer", FIRST), ("outer small", SECOND)];
        let before = expand_with(&row(0, &containers), &BTreeMap::new());
        let sizes = BTreeMap::from([(FIRST.to_owned(), 300.0), (SECOND.to_owned(), 200.0)]);
        assert_eq!(before.sizes_by_place, sizes);
        let more = row(3, &containers);
        let afresh = expand_with(&more, &BTreeMap::new());
        assert_ne!(
            afresh.proven_container_inline_sizes, before.proven_container_inline_sizes,
            "the added elements change the ids"
        );
        assert!(style_passes(&afresh) > 1);
        let again = expand_with(&more, &before.sizes_by_place);
        assert_eq!(style_passes(&again), 1);
        assert_eq!(again.sizes_by_place, sizes);
        assert_eq!(again.expanded.model, afresh.expanded.model);
    }

    #[test]
    fn a_container_of_another_size_starts_the_styles_over() {
        let known = expand_with(
            &row(0, &[("outer", FIRST), ("outer", SECOND)]),
            &BTreeMap::new(),
        );
        for containers in [
            // The second one got smaller.
            &[("outer", FIRST), ("outer small", SECOND)][..],
            // A smaller one came in before both, so that each place has another container.
            &[("outer small", FIRST), ("outer", SECOND), ("outer", THIRD)],
            // The second one is gone.
            &[("outer", FIRST)],
        ] {
            let page = row(1, containers);
            let afresh = expand_with(&page, &BTreeMap::new());
            let again = expand_with(&page, &known.sizes_by_place);
            assert_eq!(
                style_passes(&again),
                style_passes(&afresh) + 1,
                "{containers:?}"
            );
            assert_eq!(again.sizes_by_place, afresh.sizes_by_place);
            assert_eq!(again.expanded.model, afresh.expanded.model);
        }
    }

    #[test]
    fn each_state_of_a_document_starts_with_the_sizes_of_the_states_before() {
        let mut seen = SeenContainers::default();
        let mut fonts = FontSession::new(std::path::Path::new("model.json"));
        for (containers, one_pass) in [
            (&[("outer", FIRST), ("outer small", SECOND)][..], false),
            (&[("outer", FIRST), ("outer small", SECOND)], true),
            // The document is built again, and has one of them only.
            (&[("outer", FIRST)], true),
            (&[("outer", FIRST), ("outer small", SECOND)], true),
            // The first one got smaller.
            (&[("outer small", FIRST), ("outer small", SECOND)], false),
            (&[("outer small", FIRST), ("outer small", SECOND)], true),
            // The second one is no container any more.
            (&[("outer small", FIRST), ("", SECOND)], false),
            (&[("outer small", FIRST), ("", SECOND)], true),
        ] {
            let page = row(0, containers);
            let afresh = expand_with(&page, &BTreeMap::new());
            let next = seen
                .expand(&mut fonts, &page, &options())
                .expect("expansion");
            assert_eq!(style_passes(&next) == 1, one_pass, "{containers:?}");
            assert_eq!(next.sizes_by_place, afresh.sizes_by_place);
            assert_eq!(next.expanded.model, afresh.expanded.model);
        }
    }

    #[test]
    fn two_containers_at_one_path_keep_sizes_of_their_own() {
        // The paths of two documents, or of two shadow trees, can be the same.
        let page = row(0, &[("outer", FIRST), ("outer small", FIRST)]);
        let afresh = expand_with(&page, &BTreeMap::new());
        let sizes = &afresh.sizes_by_place;
        assert_eq!(sizes, &afresh.proven_container_inline_sizes);
        assert_eq!(sizes.values().copied().collect::<Vec<_>>(), [300.0, 200.0]);
        // A size that was known while one container had the path goes to neither of them.
        let one = expand_with(&row(0, &[("outer", FIRST)]), &BTreeMap::new());
        let again = expand_with(&page, &one.sizes_by_place);
        assert_eq!(style_passes(&again), style_passes(&afresh) + 1);
        assert_eq!(again.expanded.model, afresh.expanded.model);
    }

    #[test]
    fn known_container_sizes_come_to_the_same_page() {
        let model = page();
        let expand = |known: &BTreeMap<String, f64>| expand_with(&model, known);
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

    /// A page box with a height of its contents and `overflow-x: hidden`, around a container. In it
    /// a box of 10px reaches 20px below its place, above one that is `height` high, or `moved`
    /// where the `query` holds. The page box needs no scrollbar if that one is at least 20px high.
    pub(in crate::browserless_expand) fn room_by_a_query(
        height: &str,
        query: &str,
        moved: &str,
    ) -> sm::SourceModel {
        let css = format!(
            "*{{box-sizing:border-box}}
            .page{{overflow-x:hidden}}
            .outer{{container-type:inline-size}}
            .low{{height:10px;position:relative;top:20px}}
            .room{{height:{height}}}
            @container ({query}){{.room{{height:{moved}}}}}"
        );
        let low = element("low@0", "div", "low", "", json!([]));
        let room = element("room@0", "div", "room", "", json!([]));
        let outer = element("outer@0", "div", "outer", FIRST, json!([low, room]));
        let page = element("page@0", "div", "page", "", json!([outer]));
        document(&element("root@0", "main", "", "", json!([page])), &css)
    }

    /// The options for a page beside scrollbars of 15px.
    pub(in crate::browserless_expand) fn options_beside_bars() -> dui_expand::ExpandOptions {
        let mut options = options();
        options.values.environment.scrollbar = Some(sm::ScrollbarEnvironment {
            kind: sm::ScrollbarType::Classic,
            auto_thickness: Some(15.0),
            thin_thickness: Some(11.0),
        });
        options
    }

    fn expand_beside_bars(
        model: &sm::SourceModel,
        known: &BTreeMap<String, f64>,
        search: &mut BarSearch,
    ) -> ContainerFixedPointExpansion {
        let options = options_beside_bars();
        let mut fonts = FontSession::new(std::path::Path::new("model.json"));
        let expand = dui_expand::expand_model;
        let end =
            expand_container_query_fixed_point_with(&mut fonts, model, &options, expand, known)
                .expect("expansion");
        if !search.starts_at(&end, &options.component) {
            return end;
        }
        expand_without_bars(&mut fonts, model, &options, expand, end).expect("expansion")
    }

    fn undecided(expansion: &ContainerFixedPointExpansion) -> usize {
        let report = &expansion.expanded.report.built_css_cascade;
        report.undecided_container_rules.len()
    }

    /// How often the page was laid out.
    fn layouts(expansion: &ContainerFixedPointExpansion) -> u64 {
        let times = serde_json::to_value(&expansion.times).expect("times");
        times["layout"]["count"].as_u64().expect("a count")
    }

    /// Chrome 159 on Linux shows no scrollbar and a container of 400px in both. In the second one
    /// the contents would need a scrollbar once it is there.
    #[test]
    fn a_scrollbar_that_the_contents_do_not_need_leaves_the_container_its_width() {
        for query in ["min-width:350px", "min-width:390px"] {
            let model = room_by_a_query("0", query, "40px");
            let plain = expand_beside_bars(&model, &BTreeMap::new(), &mut BarSearch::Over);
            assert_eq!(undecided(&plain), 1, "{query}: only a search decides it");
            let page = expand_beside_bars(&model, &BTreeMap::new(), &mut BarSearch::Allowed);
            let sizes = BTreeMap::from([(FIRST.to_owned(), 400.0)]);
            assert_eq!(page.sizes_by_place, sizes, "{query}");
            assert_eq!(undecided(&page), 0, "{query}");
            // The layout that is kept takes no scrollbar as absent without a proof.
            let layout = page.layout.as_ref().expect("layout");
            assert!(!layout.facts.values().any(|facts| facts.vertical_bar_open));
            // The next state starts with the width, and needs no search.
            let next = expand_beside_bars(&model, &sizes, &mut BarSearch::Over);
            assert_eq!((style_passes(&next), layouts(&next)), (1, 1));
            assert_eq!(next.expanded.model, page.expanded.model);
        }
    }

    /// Chrome 159 on Linux shows a scrollbar of 15px and a container of 385px in all of them, so
    /// 400px would be wrong.
    #[test]
    fn a_scrollbar_that_the_contents_need_leaves_everything_as_it_was() {
        for (height, query, moved) in [
            ("0", "min-width:350px", "10px"),
            // The scrollbar changes what the query decides.
            ("0", "min-width:390px", "10px"),
            // The contents do not need the scrollbar any more once it is there.
            ("40px", "min-width:390px", "0"),
        ] {
            let case = format!("{height}, {query}: {moved}");
            let model = room_by_a_query(height, query, moved);
            let plain = expand_beside_bars(&model, &BTreeMap::new(), &mut BarSearch::Over);
            let page = expand_beside_bars(&model, &BTreeMap::new(), &mut BarSearch::Allowed);
            assert!(layouts(&page) > layouts(&plain), "{case}: it did search");
            assert_eq!(undecided(&page), 1, "{case}");
            assert_eq!(page.sizes_by_place, plain.sizes_by_place, "{case}");
            assert_eq!(page.expanded.model, plain.expanded.model, "{case}");
        }
    }

    #[test]
    fn a_document_gets_one_search_and_only_where_a_container_waits_for_a_scrollbar() {
        let mut search = BarSearch::Allowed;
        let known = BTreeMap::new();
        // Nothing waits here, so nothing is spent.
        let decided = page();
        let plain = expand_beside_bars(&decided, &known, &mut BarSearch::Over);
        let other = expand_beside_bars(&decided, &known, &mut search);
        assert_eq!(search, BarSearch::Allowed);
        assert_eq!(style_passes(&other), style_passes(&plain));
        assert_eq!(layouts(&other), layouts(&plain));
        let waits = room_by_a_query("0", "min-width:350px", "10px");
        let plain = expand_beside_bars(&waits, &known, &mut BarSearch::Over);
        let first = expand_beside_bars(&waits, &known, &mut search);
        assert_eq!(search, BarSearch::Over);
        assert!(layouts(&first) > layouts(&plain));
        let second = expand_beside_bars(&waits, &known, &mut search);
        assert_eq!(style_passes(&second), style_passes(&plain));
        assert_eq!(layouts(&second), layouts(&plain));
    }

    /// The chart of `/settings/appearance` in shadcn-store asks for its own box, next to the
    /// theme list. Both are in a container that a label for screen readers leaves. The read has
    /// an answer only when every query in that container is decided, so also the one that waits
    /// for the width of the list. Chrome 159 on Linux: the chart is at y 40, 400 by 80 px.
    #[test]
    fn a_chart_beside_a_decided_list_gets_its_box() {
        const CHART: &str = "/html[1]/body[1]/main[1]/section[1]/div[2]/div[1]/div[1]";
        let css = "*{box-sizing:border-box}
            .column{display:flex;flex-direction:column}
            .outer{container-type:inline-size}
            .label{position:absolute;height:1px}
            .inner{height:20px}
            @container (min-width:250px){.inner{height:40px}}
            .room{height:80px}
            .chart{width:100%;height:100%}";
        let list = element("inner@0", "div", "inner", "", json!([]));
        let list = element("list@0", "div", "outer column", "", json!([list]));
        let chart = element("chart@0", "div", "chart", CHART, json!([]));
        let room = element("room@0", "div", "room", "", json!([chart]));
        let card = element("card@0", "div", "column", "", json!([room]));
        let label = element("label@0", "label", "label", "", json!([]));
        let settings = json!([label, list, card]);
        let settings = element("settings@0", "section", "outer column", "", settings);
        let model = document(
            &element("root@0", "main", "column", "", json!([settings])),
            css,
        );
        let page = expand_with(&model, &BTreeMap::new());
        let mut fonts = FontSession::new(std::path::Path::new("model.json"));
        let read = json!({"api":"getBoundingClientRect","status":"unknown","xpath":CHART});
        let viewport = MeasurementViewport {
            width: 400.0,
            height: 400.0,
            root_font_size: Some(16.0),
            empty_cascade_complete: true,
        };
        let answers = measurement_feedback(
            &mut fonts,
            &mut json!({"reads":[read]}),
            &page.expanded.model,
            "page",
            viewport,
            Some(&page.expanded.report.built_css_cascade),
            page.layout,
        )
        .expect("answers")
        .answers;
        let answers = serde_json::to_value(&answers).expect("answers");
        let chart = &answers["boxes"][CHART];
        let place = ["x", "y", "width", "height"].map(|side| chart[side].as_f64());
        assert_eq!(place, [0.0, 40.0, 400.0, 80.0].map(Some), "{answers:#}");
    }
}
