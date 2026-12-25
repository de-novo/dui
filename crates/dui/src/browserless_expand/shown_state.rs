//! Owns which state a card shows when its own state draws nothing: the first of the others that
//! the screen offers and that draws. Its name stands on the card, with the reason beside it.
//!
//! An application can ask its backend before it draws anything, and no backend answers here. An
//! empty card would say nothing about such a screen, although its design for that case is known.

use super::{
    backend_requests::{REQUEST_STATES, offered_states, waiting_requests},
    evidence_values::record_evidence,
    model_queries::{element_style_value, literal_string},
    page_errors::threw,
    probe_context::ProbeFailure,
    request::{ExecutionPreparation, PrepareModelRequest, PreparedExpansion},
    tree_validation::left_nothing,
};
use crate::source_inputs::{is_loading_state, with_generated_state};
use dui_core::source_model::{self as sm, ShownState, SourceModel, StyleProperty as P, StyleValue};
use dui_expand::ExpandOptions;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The evidence that says why a page has nothing to see.
const DRAWS_NOTHING: &str = "drawsNothing";

type Prepared<'a> = Result<ExecutionPreparation<'a>, (u8, Value)>;

/// `own`, or the first other state that draws when `own` is the default and draws nothing. The
/// answers of a backend come before their empty lists, and these before an error; what a page
/// shows while it waits is not what it is for. A state that is asked for by its name is shown as
/// it is.
pub(super) fn first_that_draws<'a>(
    request: &PrepareModelRequest<'_>,
    own: ExecutionPreparation<'a>,
    prepare: impl Fn(&PrepareModelRequest<'_>) -> Prepared<'a>,
) -> Prepared<'a> {
    if request.state.is_some() {
        return Ok(own);
    }
    let Some(empty) = EmptyPage::of(&own) else {
        return Ok(own);
    };
    let report = request.options.report_path.as_deref();
    let own_report = report.and_then(|path| std::fs::read(path).ok());
    for shown in empty.others() {
        if let Ok(mut other) = in_state(request, &shown.name, &prepare)
            && draws(&other)
        {
            label(&mut other, request, &shown);
            return Ok(other);
        }
    }
    if let (Some(path), Some(report)) = (report, own_report) {
        // The report belongs to the state that is shown.
        std::fs::write(path, report).map_err(|error| crate::failure(2, &error.to_string()))?;
    }
    Ok(own)
}

/// A page without anything to see.
pub(super) struct EmptyPage {
    reason: String,
    others: Vec<String>,
}

impl EmptyPage {
    /// What `own` says about the other states, when it draws nothing and there are any.
    pub(super) fn of(own: &ExecutionPreparation<'_>) -> Option<Self> {
        let evidence = own.evidence.as_ref()?;
        let reason = evidence[DRAWS_NOTHING].as_str()?.to_owned();
        let others = others(evidence);
        (!others.is_empty()).then_some(Self { reason, others })
    }

    /// The states that can be shown instead, in the order in which a card tries them.
    pub(super) fn others(&self) -> impl Iterator<Item = ShownState> {
        self.others.iter().map(|name| ShownState {
            name: name.clone(),
            reason: self.reason.clone(),
        })
    }
}

/// Whether there is something to see in `other`.
pub(super) fn draws(other: &ExecutionPreparation<'_>) -> bool {
    let evidence = other.evidence.as_ref();
    other.failure.is_none() && evidence.is_none_or(|evidence| evidence[DRAWS_NOTHING].is_null())
}

/// Gives `run` the request for the state `name` of the same screen.
pub(super) fn in_state<T>(
    request: &PrepareModelRequest<'_>,
    name: &str,
    run: impl FnOnce(&PrepareModelRequest<'_>) -> T,
) -> T {
    let inputs = with_generated_state(request.inputs.cloned(), Some(name));
    run(&PrepareModelRequest {
        inputs: inputs.as_ref(),
        state: Some(name),
        ..*request
    })
}

/// The other states that a run offered.
fn others(evidence: &Value) -> Vec<String> {
    let mut names: Vec<String> = evidence[REQUEST_STATES]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str().map(str::to_owned))
        .filter(|name| !is_loading_state(name))
        .collect();
    names.sort_by_key(|name| name.ends_with("@error"));
    names
}

/// Puts the name of the state on the screen that was asked for.
pub(super) fn label(
    other: &mut ExecutionPreparation<'_>,
    request: &PrepareModelRequest<'_>,
    shown: &ShownState,
) {
    let route = request.options.route.as_deref();
    let is_asked = |component: &str, own: Option<&str>| {
        component == request.component && (route.is_none() || own == route)
    };
    let label = |model: &mut SourceModel| {
        for screen in &mut model.screens {
            if is_asked(&screen.component, screen.route.as_deref()) {
                screen.shown_state = Some(shown.clone());
            }
        }
    };
    label(other.model.to_mut());
    match &mut other.expanded {
        Some(PreparedExpansion::Expanded(expanded)) => label(&mut expanded.model),
        Some(PreparedExpansion::Cached { model, .. }) => {
            for screen in model["screens"].as_array_mut().into_iter().flatten() {
                let component = screen["component"].as_str().unwrap_or_default();
                if is_asked(component, screen["route"].as_str()) {
                    screen["shownState"] = json!(shown);
                }
            }
        }
        None => {}
    }
    other.evidence.get_or_insert_with(|| json!({}))["shownState"] = json!(shown);
}

/// Notes in a run that its page has nothing to see, and what it waits for.
pub(super) fn note_empty_page(output: &mut Value, model: &SourceModel, options: &ExpandOptions) {
    // Only another answer of a backend could draw more, and not from a script that broke.
    if !output[REQUEST_STATES].is_null() && !threw(output) && draws_nothing(model, options) {
        let reason = empty_page_reason(output);
        record_evidence(output, DRAWS_NOTHING, json!(reason));
    }
}

/// The same for a run that failed because its client drew nothing at all, with the states that
/// were offered beside `state`.
pub(super) fn note_unmounted_page(failure: &mut ProbeFailure, state: Option<&str>) {
    let Some(output) = &failure.output else {
        return;
    };
    // A screen can draw nothing at all until its first request is answered.
    if let Some(states) = offered_states(state, &Value::Null, output) {
        failure.evidence.get_or_insert_with(|| json!({}))[REQUEST_STATES] = states;
    }
    if left_nothing(output, &failure.reason) && !threw(output) {
        let reason = empty_page_reason(output);
        failure.reason = format!("{}; {reason}", failure.reason);
        failure.evidence.get_or_insert_with(|| json!({}))[DRAWS_NOTHING] = json!(reason);
    }
}

fn empty_page_reason(output: &Value) -> String {
    let waiting = waiting_requests(output);
    if waiting.is_empty() {
        "it draws nothing".to_owned()
    } else {
        format!("it draws nothing while it waits for {}", waiting.join(", "))
    }
}

/// Whether the body of a laid-out page has no visible element.
fn draws_nothing(model: &SourceModel, options: &ExpandOptions) -> bool {
    let mut components = model.components.iter();
    let Some(component) = components.find(|one| one.id == options.component) else {
        return false;
    };
    let viewport = options.viewport;
    let input = LayoutInput {
        component: options.component.clone(),
        width: viewport.map_or(1440.0, |viewport| viewport.width),
        height: viewport
            .and_then(|viewport| viewport.height)
            .unwrap_or(920.0),
        root_font_size: options.root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    // The place of a text says nothing here, so that any measure of it does.
    let mut measurer = DeterministicTextMeasurer::default();
    let Ok(tree) = layout_model(model, &input, &mut measurer) else {
        return false;
    };
    let mut seen = Seen::default();
    seen.collect(&tree.root);
    let mut root = component.root.clone();
    root.attach_generated_boxes();
    !seen.shows(&root, &Around::default())
}

/// What the elements around a node decide about it.
#[derive(Clone, Default)]
struct Around<'m> {
    hidden: bool,
    /// The color behind the node, when an element painted one.
    behind: Option<&'m StyleValue>,
}

/// The boxes that take up room, those with a border, and the texts with letters in them.
#[derive(Default)]
struct Seen {
    sized: BTreeSet<String>,
    bordered: BTreeSet<String>,
    texts: BTreeMap<String, bool>,
}

impl Seen {
    fn collect(&mut self, node: &BoxNode) {
        if node.placement_hidden {
            return;
        }
        if node.width > 0.0 && node.height > 0.0 {
            self.sized.insert(node.id.clone());
            let border = &node.border;
            if border.top + border.right + border.bottom + border.left > 0.0 {
                self.bordered.insert(node.id.clone());
            }
        }
        for line in &node.text_lines {
            if let Some(id) = &line.node_id {
                let has_letters = line.width > 0.0 && !line.text.trim().is_empty();
                *self.texts.entry(id.clone()).or_default() |= has_letters;
            }
        }
        for child in &node.children {
            self.collect(child);
        }
    }

    fn shows(&self, node: &sm::Node, around: &Around<'_>) -> bool {
        if let sm::Node::Text(text) = node {
            return !around.hidden && self.texts.get(&text.id) == Some(&true);
        }
        let mut around = around.clone();
        if let sm::Node::Element(element) = node {
            let value = |property| element_style_value(Some(element), property);
            if matches!(value(P::Opacity), Some(StyleValue::Number { value }) if *value <= 0.0) {
                return false;
            }
            if let Some(StyleValue::Keyword { value }) = value(P::Visibility) {
                around.hidden = value != "visible";
            }
            let paints = paints_over(element, &mut around)
                || has_own_picture(element)
                || self.bordered.contains(&element.id);
            let is_page = matches!(element.tag.as_str(), "html" | "body");
            if paints && !is_page && !around.hidden && self.sized.contains(&element.id) {
                return true;
            }
        }
        node.children()
            .into_iter()
            .any(|child| self.shows(child, &around))
    }
}

/// Whether the element is drawn from something else than its style and its children.
fn has_own_picture(element: &sm::Element) -> bool {
    let is_hidden_field = || {
        let kind = element.props.get("type").and_then(literal_string);
        kind.is_some_and(|kind| kind.eq_ignore_ascii_case("hidden"))
    };
    match element.tag.as_str() {
        "input" => !is_hidden_field(),
        "audio" | "button" | "canvas" | "embed" | "hr" | "iframe" | "img" | "math" | "meter"
        | "object" | "progress" | "select" | "svg" | "textarea" | "video" => true,
        _ => false,
    }
}

/// Whether the box of the element differs from what is behind it, which it becomes for its
/// children. A wrapper in the color of the page is nothing to see.
fn paints_over<'m>(element: &'m sm::Element, around: &mut Around<'m>) -> bool {
    let background = element_style_value(Some(element), P::Background);
    let Some(background) = background.filter(|paint| !is_transparent(paint)) else {
        return false;
    };
    let is_other = Some(background) != around.behind;
    around.behind = Some(background);
    is_other
}

fn is_transparent(color: &StyleValue) -> bool {
    match color {
        StyleValue::Color { value, .. } => value.len() == 9 && value.ends_with("00"),
        StyleValue::Keyword { value } => matches!(value.as_str(), "transparent" | "none"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{draws_nothing, others};
    use dui_core::source_model::SourceModel;
    use dui_expand::{ExpandOptions, InputValues, Viewport};
    use serde_json::{Value, json};

    fn element(id: &str, tag: &str, style: Value, children: Value) -> Value {
        let mut style = style;
        for declaration in style.as_array_mut().expect("style") {
            declaration["from"] = json!({"syntax":"inline","text":"style","location":location()});
        }
        json!({"kind":"element","id":id,"tag":tag,"location":location(),
            "style":style,"children":children})
    }

    fn location() -> Value {
        json!({"file":"a.html","line":1,"column":1,"start":0,"end":1})
    }

    fn text(value: &str) -> Value {
        json!({"kind":"text","id":"text@0","location":location(),
            "parts":[{"kind":"literal","value":value}]})
    }

    fn color(value: &str) -> Value {
        json!({"property":"background","value":{"kind":"color","value":value}})
    }

    fn keyword(property: &str, value: &str) -> Value {
        json!({"property":property,"value":{"kind":"keyword","value":value}})
    }

    fn is_empty(children: Value) -> bool {
        let body = element("body@0", "body", json!([color("#ffffff")]), children);
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[],
            "components":[{"id":"page","name":"page","location":location(),"root":body}]
        }))
        .expect("model");
        let options = ExpandOptions {
            component: "page".to_owned(),
            viewport: Some(Viewport {
                width: 390.0,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: Default::default(),
            }),
            values: InputValues::default(),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        };
        draws_nothing(&model, &options)
    }

    #[test]
    fn a_page_draws_when_something_in_its_body_can_be_seen() {
        let height =
            json!({"property":"height","value":{"kind":"length","value":40.0,"unit":"px"}});
        let width = json!({"property":"width","value":{"kind":"length","value":90.0,"unit":"px"}});
        let div = |style: Value, children: Value| json!([element("div@0", "div", style, children)]);
        assert!(is_empty(json!([])));
        assert!(is_empty(div(json!([]), json!([text("  ")]))));
        assert!(is_empty(div(
            json!([keyword("display", "none")]),
            json!([text("a")])
        )));
        assert!(is_empty(div(
            json!([keyword("visibility", "hidden")]),
            json!([text("a")])
        )));
        // A wrapper in the color of the page, and one that shows no other color yet.
        assert!(is_empty(div(json!([color("#ffffff"), height]), json!([]))));
        assert!(is_empty(div(
            json!([color("#00000000"), height]),
            json!([])
        )));
        assert!(is_empty(div(json!([color("#eeeeee")]), json!([]))));

        assert!(!is_empty(div(json!([]), json!([text("a")]))));
        assert!(!is_empty(div(json!([color("#eeeeee"), height]), json!([]))));
        assert!(!is_empty(json!([element(
            "in@0",
            "input",
            json!([keyword("display", "block"), height, width]),
            json!([])
        )])));
    }

    #[test]
    fn a_card_tries_the_empty_lists_before_the_error_and_never_the_loading() {
        let offered = json!({"requestStates":["a@loading","a@error","a@empty"]});
        assert_eq!(others(&offered), ["a@empty", "a@error"]);
        assert!(others(&json!({})).is_empty());
    }
}
