//! Owns which state a card shows when its own state draws nothing: the first of the others that
//! the screen offers and that draws. Its name stands on the card, with the reason beside it.
//!
//! An application can ask its backend before it draws anything, and no backend answers here. An
//! empty card would say nothing about such a screen, although its design for that case is known.

use super::{
    backend_requests::{REQUEST_STATES, offered_states, waiting_requests},
    document_proof::is_served,
    evidence_values::record_evidence,
    page_errors::threw,
    probe_context::ProbeFailure,
    request::{ExecutionPreparation, PrepareModelRequest, PreparedExpansion},
    tree_validation::{MOUNT_UNPROVEN, left_nothing},
    visible::{Drawn, Page, drawn, layout_drawn},
};
use crate::source_inputs::{is_loading_state, with_generated_state};
use dui_core::source_model::{ShownState, SourceModel};
use dui_expand::ExpandOptions;
use dui_layout::BoxTree;
use serde_json::{Value, json};

/// The evidence that says why a page has nothing to see.
const DRAWS_NOTHING: &str = "drawsNothing";
/// The evidence of a page that shows only pieces at the edge of the window, with the requests it
/// waits for.
const DRAWS_EDGE_PIECES: &str = "drawsEdgePieces";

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

impl ExecutionPreparation<'_> {
    /// Whether the page ran and has nothing to see, or nothing yet.
    pub(crate) fn draws_nothing(&self) -> bool {
        self.evidence.as_ref().and_then(empty_reason).is_some()
    }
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
        let reason = empty_reason(evidence)?;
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
    other.failure.is_none()
        && evidence.is_none_or(|evidence| {
            evidence[DRAWS_NOTHING].is_null() && evidence[DRAWS_EDGE_PIECES].is_null()
        })
}

/// Why a page with this evidence counts as empty. One that shows only pieces at the edge of the
/// window does so while it waits.
fn empty_reason(evidence: &Value) -> Option<String> {
    if let Some(reason) = evidence[DRAWS_NOTHING].as_str() {
        return Some(reason.to_owned());
    }
    edge_reason(evidence)
}

fn edge_reason(evidence: &Value) -> Option<String> {
    let waiting = evidence[DRAWS_EDGE_PIECES]["waitsFor"].as_array()?;
    let waiting: Vec<_> = waiting.iter().filter_map(Value::as_str).collect();
    (!waiting.is_empty()).then(|| {
        format!(
            "it draws only pieces at the edge of the window while it waits for {}",
            waiting.join(", ")
        )
    })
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

/// Notes in a run that its page has nothing or only pieces at the edge of the window to see, and
/// what it waits for. `layout` is the finished one of the page.
pub(super) fn note_empty_page(
    output: &mut Value,
    model: &SourceModel,
    options: &ExpandOptions,
    layout: Option<&BoxTree>,
) {
    // A script that broke has its own reason.
    if threw(output) {
        return;
    }
    match drawn_of(model, options, layout) {
        Drawn::Nothing => {
            let reason = empty_page_reason(output);
            record_evidence(output, DRAWS_NOTHING, json!(reason));
        }
        Drawn::EdgePieces => {
            let waiting = json!({"waitsFor": waiting_requests(output)});
            record_evidence(output, DRAWS_EDGE_PIECES, waiting);
        }
        Drawn::Page => {}
    }
}

/// Whether [`note_empty_page`] would give the page of `output` a reason to count as empty.
pub(super) fn is_empty_page(
    output: &Value,
    model: &SourceModel,
    options: &ExpandOptions,
    layout: Option<&BoxTree>,
) -> bool {
    match drawn_of(model, options, layout) {
        Drawn::Nothing => true,
        Drawn::EdgePieces => !waiting_requests(output).is_empty(),
        Drawn::Page => false,
    }
}

fn drawn_of(model: &SourceModel, options: &ExpandOptions, layout: Option<&BoxTree>) -> Drawn {
    let page = Page::of(options);
    match layout {
        Some(layout) => layout_drawn(model, &page, layout),
        None => drawn(model, &page),
    }
}

/// Why `request` gets no picture of a page that has nothing to see. A caller that asks for the
/// model of a build gets it, because that says more than a blank picture.
pub(super) fn blank_picture(output: &Value, request: &PrepareModelRequest<'_>) -> Option<String> {
    let reason = match output[DRAWS_NOTHING].as_str() {
        Some(reason) => format!("nothing in the body can be seen; {reason}"),
        // Such a piece can be all that a state asked for by its name shows, as a loading bar is.
        None if request.state.is_none() => edge_reason(output)?,
        None => return None,
    };
    let is_picture = request.options.needs_picture || is_served(output);
    // A later step of a replay may come to an empty page, which is what the action did.
    (is_picture && output["replay"].is_null()).then(|| format!("{MOUNT_UNPROVEN}: {reason}"))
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

#[cfg(test)]
mod tests {
    use super::{super::visible::LAYOUTS, DRAWS_NOTHING, note_empty_page, others};
    use dui_core::source_model::SourceModel;
    use dui_expand::{ExpandOptions, InputValues, Viewport};
    use dui_layout::{DeterministicTextMeasurer, LayoutInput, layout_model};
    use serde_json::{Value, json};

    #[test]
    fn a_card_tries_the_empty_lists_before_the_error_and_never_the_loading() {
        let offered = json!({"requestStates":["a@loading","a@error","a@empty"]});
        assert_eq!(others(&offered), ["a@empty", "a@error"]);
        assert!(others(&json!({})).is_empty());
    }

    fn page(children: Value) -> SourceModel {
        let location = json!({"file":"a.html","line":1,"column":1,"start":0,"end":1});
        serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[],
            "components":[{"id":"page","name":"page","location":location,"root":{
                "kind":"element","id":"body@0","tag":"body","location":location,
                "children":children
            }}]
        }))
        .expect("model")
    }

    #[test]
    fn a_page_with_a_layout_gets_no_second_one_for_the_question() {
        let location = json!({"file":"a.html","line":1,"column":1,"start":0,"end":1});
        let text = json!([{"kind":"text","id":"text@0","location":location,
            "parts":[{"kind":"literal","value":"Orders"}]}]);
        let options = ExpandOptions {
            component: "page".to_owned(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width: 390.0,
                height: Some(844.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: Default::default(),
            }),
            root_font_size: None,
            settled_execution: true,
            proven_container_inline_sizes: Default::default(),
        };
        let input = LayoutInput {
            component: "page".to_owned(),
            width: 390.0,
            height: 844.0,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        for (children, reason) in [(json!([]), json!("it draws nothing")), (text, Value::Null)] {
            let model = page(children);
            let mut measurer = DeterministicTextMeasurer::default();
            let layout = layout_model(&model, &input, &mut measurer).expect("layout");
            for (layout, own_layouts) in [(Some(&layout), 0), (None, 1)] {
                let mut run = json!({"served":{},"metrics":{}});
                let before = LAYOUTS.get();
                note_empty_page(&mut run, &model, &options, layout);
                assert_eq!(LAYOUTS.get() - before, own_layouts, "{reason}");
                assert_eq!(run["metrics"][DRAWS_NOTHING], reason);
            }
        }
    }
}
