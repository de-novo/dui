//! Owns the note that a page may show less or too much, because a size or a place that decides
//! about a part of it is not proven. An unproven answer that changes nothing to see gets no note.

use super::{
    model_queries::{element_style_value, literal_string},
    visible::Boxes,
};
use dui_core::source_model::{Diagnostic, Element, Node, StyleProperty as P, StyleValue};
use dui_expand::{
    BuiltCssCascadeReport, BuiltCssUndecidedContainerRule, ExpandedModel, UNPROVEN_CONTAINER_WIDTH,
};
use dui_layout::{BoxNode, BoxTree};
use std::collections::{BTreeMap, BTreeSet};

/// The code of the note. Both viewers read it.
pub(crate) const UNPROVEN_SIZE: &str = "unproven-size";

/// The questions of a script about the size of an element.
const SIZE_READS: [&str; 7] = [
    "ResizeObserver",
    "clientHeight",
    "clientWidth",
    "getBoundingClientRect",
    "getClientRects",
    "offsetHeight",
    "offsetWidth",
];

/// The elements of one kind: how many, and the first with a place in the source.
#[derive(Default)]
struct Parts {
    count: usize,
    first: Option<String>,
}

impl Parts {
    fn add(&mut self, element: &Element) {
        self.count += 1;
        let location = &element.location;
        // An element without a place in the source is located in the report of the execution.
        if self.first.is_none() && location.file != "browserless-dom.json" {
            self.first = Some(format!("{}:{}", location.file, location.line));
        }
    }

    fn sentence(&self, what: &str) -> Option<String> {
        let first = self.first.as_ref();
        let first = first.map_or_else(String::new, |place| format!(" The first is at {place}."));
        (self.count > 0).then(|| format!("{what} ({} element(s)).{first}", self.count))
    }
}

struct Search<'a> {
    report: &'a BuiltCssCascadeReport,
    boxes: Option<Boxes>,
    queries: Parts,
    /// The containers that those queries wait for.
    containers: BTreeSet<&'a str>,
    /// Boxes are measured after `zoom`, and queries ask before it.
    zoomed: bool,
    /// An open value that moves no box, such as a color: equal places prove nothing about it.
    paints: bool,
    unseen: Parts,
    empty: Parts,
}

/// The note for `component` of an expanded page. `layout` is the last one that was made of it.
/// `with_widths` lays the page out as if the containers were proven to be as wide as given.
pub(super) fn unproven_size_diagnostic(
    expanded: &ExpandedModel,
    component: &str,
    layout: Option<&BoxTree>,
    with_widths: impl FnOnce(BTreeMap<String, f64>) -> Option<BoxTree>,
) -> Option<Diagnostic> {
    let mut components = expanded.model.components.iter();
    let page = components.find(|one| one.id == component)?;
    let mut search = Search {
        report: &expanded.report.built_css_cascade,
        boxes: layout.map(Boxes::of),
        queries: Parts::default(),
        containers: BTreeSet::new(),
        zoomed: false,
        paints: false,
        unseen: Parts::default(),
        empty: Parts::default(),
    };
    search.look_at(&page.root);
    if search.queries.count > 0
        && !search.zoomed
        && !search.paints
        && let Some(drawn) = layout
        && let Some(widths) = drawn_widths(&drawn.root, &search.containers)
        && with_widths(widths).is_some_and(|tree| same_places(&drawn.root, &tree.root))
    {
        // The picture is the one that the widths in it ask for.
        search.queries = Parts::default();
    }
    let sentences = [
        search.queries.sentence(
            "The width of a container is not proven, so a style that depends on it is undecided",
        ),
        search.unseen.sentence(
            "Whether a part of the page came into view is not proven, so it may be hidden",
        ),
        search
            .empty
            .sentence("A script got no proven size for a part of the page, and that part is empty"),
    ];
    let message: Vec<String> = sentences.into_iter().flatten().collect();
    (!message.is_empty()).then(|| Diagnostic {
        code: UNPROVEN_SIZE.to_owned(),
        message: message.join(" "),
        location: None,
    })
}

impl Search<'_> {
    fn look_at(&mut self, node: &Node) {
        if let Node::Element(element) = node {
            if is_keyword(element, P::Display, "none") {
                return;
            }
            self.zoomed |= element_style_value(Some(element), P::Zoom).is_some();
            if self.waits_for_a_container(element) {
                self.queries.add(element);
            }
            if waits_to_be_seen(element) {
                self.unseen.add(element);
            }
            if self.stayed_empty(element) {
                self.empty.add(element);
            }
            let shadow = element.shadow_root.as_ref();
            for child in shadow
                .and_then(|root| root.children.as_ref())
                .into_iter()
                .flatten()
            {
                self.look_at(child);
            }
        }
        for child in node.children() {
            self.look_at(child);
        }
    }

    /// Whether a rule that waits for the width of its container leaves a value open here. The
    /// report of the cascade lists only the rules that can move a box; one that sets nothing
    /// but colors is known by the reason of the open value.
    fn waits_for_a_container(&mut self, element: &Element) -> bool {
        let report = self.report;
        let rules = report.undecided_container_rules.get(&element.id);
        let waits = |rule: &&BuiltCssUndecidedContainerRule| !rule.waiting_container_ids.is_empty();
        let reasons = rules
            .into_iter()
            .flatten()
            .filter(waits)
            .flat_map(|rule| &rule.reasons);
        let open: Vec<&String> = reasons.collect();
        let mut found = false;
        for declaration in &element.style {
            let StyleValue::Unresolved { reason, .. } = &declaration.value else {
                continue;
            };
            let paints = !dui_layout::property_affects_geometry(declaration.property);
            if open.iter().any(|one| reason.contains(one.as_str()))
                || paints && reason.contains(UNPROVEN_CONTAINER_WIDTH)
            {
                found = true;
                self.paints |= paints;
            }
        }
        if found {
            let awaited = rules.into_iter().flatten();
            let awaited = awaited.flat_map(|rule| &rule.waiting_container_ids);
            self.containers.extend(awaited.map(String::as_str));
        }
        found
    }

    /// Whether a script asked for the size of this element in vain, and nothing is drawn in the
    /// room that it takes up. One without room, such as a mount point, is empty in any browser.
    fn stayed_empty(&self, element: &Element) -> bool {
        asked_in_vain(element, &SIZE_READS)
            && !is_keyword(element, P::Visibility, "hidden")
            && (self.boxes.as_ref()).is_some_and(|boxes| boxes.is_empty_room(element))
    }
}

/// How wide the content of each container is in the picture. `None` when one has no box there.
fn drawn_widths(root: &BoxNode, containers: &BTreeSet<&str>) -> Option<BTreeMap<String, f64>> {
    fn collect(node: &BoxNode, containers: &BTreeSet<&str>, widths: &mut BTreeMap<String, f64>) {
        if containers.contains(node.id.as_str()) {
            let edges = [&node.border, &node.padding, &node.scrollbar];
            let edges: f64 = edges.iter().map(|edge| edge.left + edge.right).sum();
            widths.insert(node.id.clone(), (node.width - edges).max(0.0));
        }
        for child in &node.children {
            collect(child, containers, widths);
        }
    }
    let mut widths = BTreeMap::new();
    collect(root, containers, &mut widths);
    (widths.len() == containers.len()).then_some(widths)
}

/// Whether two layouts have the same boxes in the same places.
fn same_places(one: &BoxNode, other: &BoxNode) -> bool {
    let place = |node: &BoxNode| [node.x, node.y, node.width, node.height];
    let near = |(a, b): (f64, f64)| (a - b).abs() < 0.01;
    one.id == other.id
        && one.placement_hidden == other.placement_hidden
        && place(one).into_iter().zip(place(other)).all(near)
        && one.children.len() == other.children.len()
        && (one.children.iter().zip(&other.children)).all(|(a, b)| same_places(a, b))
}

fn is_keyword(element: &Element, property: P, wanted: &str) -> bool {
    matches!(element_style_value(Some(element), property),
        Some(StyleValue::Keyword { value }) if value == wanted)
}

fn prop<'e>(element: &'e Element, name: &str) -> Option<&'e str> {
    element.props.get(name).and_then(literal_string)
}

/// Whether one of the questions `reads` about the element got no proven answer.
fn asked_in_vain(element: &Element, reads: &[&str]) -> bool {
    prop(element, "data-dui-measurement") == Some("unresolved")
        && prop(element, "data-dui-measurement-reads")
            .is_some_and(|asked| asked.split(',').any(|read| reads.contains(&read)))
}

/// Whether the element is shown only once it came into view, and nobody could tell whether it did.
fn waits_to_be_seen(element: &Element) -> bool {
    let may_be_transparent = match element_style_value(Some(element), P::Opacity) {
        Some(StyleValue::Number { value }) => *value <= 0.0,
        Some(StyleValue::Unresolved { .. }) => true,
        _ => false,
    };
    may_be_transparent && asked_in_vain(element, &["IntersectionObserver"])
        || prop(element, "data-dui-image-status") == Some("pending")
            && prop(element, "data-dui-image-reason") == Some("intersection-unknown")
}
