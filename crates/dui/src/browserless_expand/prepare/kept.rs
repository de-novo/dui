//! Owns a served document that was executed once and closed. When nothing but the text of its
//! stylesheets changes, the next picture is made from what it settled in.

use super::{
    super::{
        exact_json::parse_exact_json_value, probe::restyled_model, probe_context::ProbeContext,
        request::PrepareModelRequest,
    },
    execute_first,
    first_run::{FirstRun, RecoveredReads},
    follow::{ServedDocument, ServedStep, failed, milliseconds, reason_of},
    layout_bridge::KnownGeometry,
    plan::{ExecutionPlan, plan_execution},
    sample_session::choose_run,
};
use crate::restyle::SheetSwaps;
use dui_core::source_model::SourceModel;
use dui_css::cascade::ElementNames;
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::Read as _,
    sync::{Mutex, PoisonError},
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
}

/// Executes the served document once and gives what it comes to.
pub fn load_served_model<'a>(
    model: &'a SourceModel,
    request: &'a PrepareModelRequest<'a>,
    take: impl FnOnce(ServedStep<'_>),
) -> Result<Option<KeptDocument>, String> {
    let plan = plan_execution(model, request).map_err(reason_of)?;
    let started = Instant::now();
    let first = execute_first(model, request, &plan, &plan.context);
    let run = match choose_run(model, request, &plan, first) {
        Ok(chosen) => chosen.run,
        Err(failure) => {
            take(failed(model, failure));
            return Ok(None);
        }
    };
    let FirstRun {
        active,
        output,
        model: executed,
        recovered,
    } = run;
    let loaded = milliseconds(started);
    let known = Mutex::default();
    let document = ServedDocument {
        model,
        request,
        plan: &plan,
        active: &active,
        recovered: &recovered,
        known: &known,
    };
    let (step, output) = document.settled(output, executed, json!({ "loadMs": loaded }));
    take(step);
    Ok(Some(KeptDocument {
        output: pack(&output).map_err(|error| error.to_string())?,
        elements: elements(&output["tree"]),
        plan,
        active,
        recovered,
        known,
    }))
}

impl KeptDocument {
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
        let document = ServedDocument {
            model,
            request,
            plan: &self.plan,
            active: &self.active,
            recovered: &self.recovered,
            known: &self.known,
        };
        Ok(document.resumed(output, executed, times))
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
