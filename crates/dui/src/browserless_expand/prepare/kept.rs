//! Owns a served document that was executed once and closed. When nothing but the text of its
//! stylesheets changes, the next picture is made from what it settled in.

use super::{
    super::{
        exact_json::parse_exact_json_value, probe::restyled_model, probe_context::ProbeContext,
        request::PrepareModelRequest, runtime_stylesheets::KnownStylesheets, shown_state::label,
    },
    first_run::{FirstRun, RecoveredReads},
    follow::{ServedDocument, ServedStep, Take, failed, milliseconds, reason_of},
    layout_bridge::KnownGeometry,
    opening,
    plan::{ExecutionPlan, plan_execution},
};
use crate::restyle::SheetSwaps;
use dui_core::source_model::{ShownState, SourceModel};
use dui_css::cascade::ElementNames;
use dui_ports::FollowEnd;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::Read as _,
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

pub struct KeptDocument {
    plan: ExecutionPlan,
    active: ProbeContext,
    recovered: RecoveredReads,
    /// The report of the execution, packed.
    output: Vec<u8>,
    elements: BTreeSet<ElementNames>,
    known: Mutex<KnownGeometry>,
    state: Option<String>,
    /// The state that is shown in place of the default, with the reason.
    shown: Option<ShownState>,
}

/// What a page that stays open needs beside its document.
pub(crate) struct StaysOpen {
    pub(crate) cancellation: Arc<AtomicBool>,
    /// Where it writes what it had at its start, for a later page in its place.
    pub(crate) opened_with: Option<PathBuf>,
}

/// Executes the served document once and gives what it comes to.
pub(super) fn load_page<'a>(
    model: &'a SourceModel,
    request: &'a PrepareModelRequest<'a>,
    sheets: &Arc<KnownStylesheets>,
    take: impl FnOnce(ServedStep<'_>),
) -> Result<Option<KeptDocument>, String> {
    let cancelled = || {
        request
            .options
            .cancellation
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
    };
    if cancelled() {
        return Ok(None);
    }
    let mut plan = plan_execution(model, request).map_err(reason_of)?;
    plan.context.known_stylesheets = Some(Arc::clone(sheets));
    let started = Instant::now();
    let chosen = match opening::open(model, request, &plan) {
        Ok(chosen) => chosen,
        Err(failure) => {
            take(failed(model, request, failure));
            return Ok(None);
        }
    };
    // A route change can retire this load after the worker has finished.
    // Give the slot back before laying out or packing an obsolete page.
    if cancelled() {
        return Ok(None);
    }
    let state = chosen.state_name(request.state).map(str::to_owned);
    let FirstRun {
        active,
        output,
        model: executed,
        recovered,
    } = chosen.run;
    let loaded = milliseconds(started);
    let known = Mutex::default();
    let document = ServedDocument {
        model,
        request,
        state: state.as_deref(),
        plan: &plan,
        active: &active,
        recovered: &recovered,
        known: &known,
    };
    let (step, output) = document.settled(output, executed, json!({ "loadMs": loaded }), None);
    if cancelled() {
        return Ok(None);
    }
    take(step);
    if cancelled() {
        return Ok(None);
    }
    Ok(Some(KeptDocument {
        output: pack(&output).map_err(|error| error.to_string())?,
        elements: elements(&output["tree"]),
        plan,
        active,
        recovered,
        known,
        state,
        shown: None,
    }))
}

impl KeptDocument {
    /// The same document, which is that of the state `shown`.
    pub(super) fn showing(self, shown: Option<ShownState>) -> Self {
        Self { shown, ..self }
    }

    /// The names that a selector can find in the document.
    pub fn elements(&self) -> &BTreeSet<ElementNames> {
        &self.elements
    }

    /// Whether the last picture has another size of something than the page was told: its
    /// scripts may do something else.
    pub fn is_refuted(&self) -> bool {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.refuted.is_some()
    }

    /// The state that is shown in place of the default.
    pub(super) fn shown(&self) -> Option<&ShownState> {
        self.shown.as_ref()
    }

    /// Opens the document again and keeps it open, with the sizes that it was told. A picture
    /// that `is_drawn` of it needs no other one while the server has nothing else.
    pub(super) fn reopen(
        &self,
        model: &SourceModel,
        request: &PrepareModelRequest<'_>,
        page: StaysOpen,
        is_drawn: bool,
        take: Take<'_>,
    ) -> Result<FollowEnd, String> {
        let active = ProbeContext {
            cancellation: Some(page.cancellation),
            opened_with: page.opened_with,
            known_stylesheets: Some(Arc::default()),
            ..self.active.clone()
        };
        // The document that is kept stays as it is.
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let known = Mutex::new(known.clone());
        let document = ServedDocument {
            model,
            request,
            state: self.state.as_deref(),
            plan: &self.plan,
            active: &active,
            recovered: &self.recovered,
            known: &known,
        };
        let drawn = is_drawn.then(|| unpack(&self.output)).flatten();
        document.follow(drawn, take)
    }

    /// What the document comes to with other texts of its stylesheets, without running it.
    pub(crate) fn restyled<'a>(
        &'a self,
        model: &'a SourceModel,
        request: &'a PrepareModelRequest<'a>,
        swaps: &SheetSwaps,
    ) -> Result<ServedStep<'a>, String> {
        let started = Instant::now();
        let mut output = unpack(&self.output).ok_or("the kept document cannot be read")?;
        swaps.apply(&mut output);
        let executed = restyled_model(&self.active, model, request.component, &output)?;
        let times = json!({ "restyleMs": milliseconds(started) });
        // No page takes the other text in. The picture is that of a page that begins with it.
        let known = || self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known().confirmed = false;
        let document = ServedDocument {
            model,
            request,
            state: self.state.as_deref(),
            plan: &self.plan,
            active: &self.active,
            recovered: &self.recovered,
            known: &self.known,
        };
        let mut step = document.resumed(output, executed, times);
        if let (Some(shown), ServedStep::Settled(page, ..)) = (&self.shown, &mut step) {
            label(page, request, shown);
        }
        Ok(step)
    }
}

fn pack(output: &Value) -> Result<Vec<u8>, std::io::Error> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    serde_json::to_writer(&mut encoder, output)?;
    encoder.finish()
}

fn unpack(output: &[u8]) -> Option<Value> {
    let mut json = Vec::new();
    GzDecoder::new(output).read_to_end(&mut json).ok()?;
    parse_exact_json_value(&json)
}

/// The names of all elements in a serialized `tree`, those of shadow trees as well.
fn elements(tree: &Value) -> BTreeSet<ElementNames> {
    let mut found = BTreeSet::new();
    let mut waiting = vec![tree];
    while let Some(value) = waiting.pop() {
        match value {
            Value::Array(values) => waiting.extend(values),
            Value::Object(fields) => {
                if let Some(tag) = value["tag"].as_str() {
                    let attribute = |name: &str| value["attributes"][name].as_str();
                    let class = attribute("class").unwrap_or_default();
                    found.insert(ElementNames::new(tag, attribute("id"), class));
                }
                waiting.extend(fields.values());
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_a_document_are_those_of_every_tree_in_it() {
        let tree = json!({
            "kind": "element", "tag": "html", "attributes": {},
            "children": [
                {"kind": "text", "value": "a"},
                {"kind": "element", "tag": "p", "attributes": {"id": "x", "class": "a b"},
                    "shadowBoundary": {"children": [
                        {"kind": "element", "tag": "i", "attributes": {}, "children": []},
                    ]}, "children": []},
            ],
        });
        let expected = [("html", None, ""), ("p", Some("x"), "a b"), ("i", None, "")];
        assert_eq!(
            elements(&tree),
            expected
                .map(|(tag, id, class)| ElementNames::new(tag, id, class))
                .into()
        );
    }

    #[test]
    fn a_packed_report_is_the_same_again() {
        let output = json!({"html": "<p>", "n": 0.123_456_789_012_345_68, "list": [null, true]});
        let packed = pack(&output).expect("packed");
        assert_eq!(unpack(&packed), Some(output));
    }
}
