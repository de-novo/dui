//! Owns the time, determinism and style evidence recorded for an executed document.

mod empty_rules;

use super::{
    loaded_fonts,
    probe_context::ProbeContext,
    remote_fonts, runtime_fonts,
    runtime_stylesheets::{apply_runtime_stylesheet_cascade, runtime_stylesheet_cascade},
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// The executor serves `artifact_root` at the root path of `base_url`'s origin and resolves
/// same-origin resource URLs through exactly that pair. Recording the pair lets a renderer
/// load the executed tree's same-origin resources from the same files without guessing.
fn execution_time_state(value: &Value) -> Option<sm::ExecutionTimeState> {
    Some(sm::ExecutionTimeState {
        id: value.get("id")?.as_str()?.to_owned(),
        kind: value.get("kind")?.as_str()?.to_owned(),
        time_ms: value.get("timeMs")?.as_u64()?,
        after_settle_ms: value.get("afterSettleMs")?.as_u64()?,
        quiet_ms: value.get("quietMs").and_then(Value::as_u64),
        provenance: value.get("provenance")?.as_str()?.to_owned(),
    })
}

fn execution_time_evidence(execution: &Value) -> Option<sm::ExecutionTimeEvidence> {
    let value = execution.get("timeStates")?;
    let bounds = value.get("bounds")?;
    // A partial list could make a later state disappear without either
    // truncation flag. Keep the raw report, but withhold the whole projection.
    let offered = value
        .get("offered")?
        .as_array()?
        .iter()
        .map(execution_time_state)
        .collect::<Option<Vec<_>>>()?;
    let selection = match value.get("selection")? {
        Value::Null => None,
        selected => {
            let state = execution_time_state(selected)?;
            // The quiet window is measured at the capture, so the offered metadata for the
            // same state does not repeat it. Identity is the state's position in virtual
            // time, not that measurement.
            let identity_matches = |offered_state: &sm::ExecutionTimeState| {
                offered_state.id == state.id
                    && offered_state.kind == state.kind
                    && offered_state.time_ms == state.time_ms
                    && offered_state.after_settle_ms == state.after_settle_ms
                    && offered_state.provenance == state.provenance
            };
            if !offered.iter().any(identity_matches) {
                return None;
            }
            Some(state)
        }
    };
    Some(sm::ExecutionTimeEvidence {
        selection,
        offered,
        max_states: bounds.get("maxStates")?.as_u64()?,
        horizon_ms: bounds.get("horizonMs")?.as_u64()?,
        capped: value.get("capped")?.as_bool()?,
        beyond_horizon: value.get("beyondHorizon")?.as_bool()?,
    })
}

// Intermediate layout reads and the published tree must resolve the same
// stylesheet ownership and recorded responses for their respective snapshots.
// Gives the places where a loaded stylesheet names a font that is not there.
pub(super) fn bind_executed_styles(
    converted: &mut SourceModel,
    component: &str,
    output: &Value,
    context: &ProbeContext,
) -> Vec<PathBuf> {
    let empty_remote = Map::new();
    let remote = context.state["environment"]["remoteResources"]
        .as_object()
        .unwrap_or(&empty_remote);
    let cascade = match &context.known_stylesheets {
        Some(known) => known.read(output, remote),
        None => runtime_stylesheet_cascade(output, remote),
    };
    let document = executed_document(output, context.into());
    empty_rules::record(
        converted,
        component,
        document.as_ref().map(|document| document.url.as_str()),
        &context.base_url,
        output,
        cascade.as_ref(),
    );
    let missing_fonts = if context.served {
        let known = context.known_stylesheets.as_deref();
        loaded_fonts::bind(
            converted,
            output,
            &context.app_root,
            &context.base_url,
            known,
        )
    } else {
        Vec::new()
    };
    apply_runtime_stylesheet_cascade(
        converted,
        output,
        &context.project_root,
        &context.html,
        cascade,
        f64::from(context.width),
        Some(f64::from(context.height)),
    );
    remote_fonts::bind(
        converted,
        output,
        remote,
        context.font_inputs.as_ref(),
        f64::from(context.width),
        f64::from(context.height),
    );
    runtime_fonts::bind(
        converted,
        output,
        context.remote_records.as_ref(),
        &context.project_root,
    );
    crate::script_effects::bind(converted, output);
    converted.executed_document = document.map(|mut document| {
        document.remote_resources = crate::remote_resources::records_read_by_execution(
            context.remote_records.as_ref(),
            output,
            context.initial_remote_records.as_ref(),
        );
        document
    });
    missing_fonts
}

/// Where the files of an executed document come from.
struct Served<'a> {
    base_url: &'a str,
    artifact_root: &'a Path,
    /// A running server gave the document, so its folder holds copies made for this run.
    by_server: bool,
}

impl<'a> From<&'a ProbeContext> for Served<'a> {
    fn from(context: &'a ProbeContext) -> Self {
        Self {
            base_url: &context.base_url,
            artifact_root: &context.artifact_root,
            by_server: context.served,
        }
    }
}

impl Served<'_> {
    /// The folder of a build, or the root of the server: the copies have another folder in the
    /// next run, and the same page has to give the same model twice.
    fn root(&self, base: &url::Url) -> Option<url::Url> {
        if self.by_server {
            return base.join("/").ok();
        }
        let folder = (self.artifact_root.canonicalize())
            .unwrap_or_else(|_| self.artifact_root.to_path_buf());
        url::Url::from_directory_path(folder).ok()
    }
}

fn executed_document(execution: &Value, served: Served<'_>) -> Option<sm::ExecutedDocument> {
    let base = url::Url::parse(served.base_url).ok()?;
    let mut url = execution
        .get("settledUrl")
        .and_then(Value::as_str)
        .and_then(|settled| url::Url::parse(settled).ok())
        .filter(|settled| settled.origin() == base.origin())
        .unwrap_or_else(|| base.clone());
    // Preserve the asset resolution path. Values entered into a router or
    // supplied to history.state must not become replay evidence.
    if execution["replay"]["steps"]
        .as_array()
        .is_some_and(|steps| steps.iter().any(|step| step.get("navigation").is_some()))
    {
        url.set_query(None);
        url.set_fragment(None);
        url.set_password(None).ok()?;
        url.set_username("").ok()?;
    }
    let served_root = served.root(&base)?;
    Some(sm::ExecutedDocument {
        url: url.to_string(),
        served_root: served_root.to_string(),
        remote_resources: Vec::new(),
        time: execution_time_evidence(execution),
        determinism: execution_determinism_evidence(execution),
        replay: execution
            .get("replay")
            .and_then(|raw| serde_json::from_value(raw.clone()).ok()),
    })
}

fn execution_determinism_evidence(execution: &Value) -> Option<sm::ExecutionDeterminismEvidence> {
    let raw = execution.get("determinism")?.as_object()?;
    let schema_version = raw
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)?;
    let fixed_now = raw.get("fixedNow").and_then(Value::as_i64)?;
    let seed = raw
        .get("seed")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())?;
    let locale = raw
        .get("locale")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())?
        .to_owned();
    let timezone = raw
        .get("timezone")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())?
        .to_owned();
    let clock_reads = raw.get("clockReads").and_then(Value::as_u64).unwrap_or(0);
    let random_reads = raw.get("randomReads").and_then(Value::as_u64).unwrap_or(0);
    Some(sm::ExecutionDeterminismEvidence {
        schema_version,
        fixed_now,
        seed,
        locale,
        timezone,
        clock_reads,
        random_reads,
        unseeded: unseeded_operations(raw.get("unseeded"))
            .into_iter()
            .collect(),
    })
}

/// The names of operations whose random results no seed reaches.
fn unseeded_operations(names: Option<&Value>) -> BTreeSet<String> {
    names
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Adds what the server render of the document this execution started from left open: what stayed
/// random, and a response that never ended.
pub(super) fn add_server_evidence(execution: &mut Value, server_output: &Value) {
    if server_output.pointer("/diagnostics/unfinishedResponse") == Some(&json!(true)) {
        execution["serverResponseUnfinished"] = json!(true);
    }
    let mut names = unseeded_operations(server_output.pointer("/diagnostics/unseeded"));
    if names.is_empty() {
        return;
    }
    if let Some(determinism) = execution
        .get_mut("determinism")
        .and_then(Value::as_object_mut)
    {
        names.extend(unseeded_operations(determinism.get("unseeded")));
        determinism.insert("unseeded".to_owned(), json!(names));
    }
}

#[cfg(test)]
mod tests {
    use super::{Served, add_server_evidence, executed_document, execution_time_evidence};
    use dui_core::source_model::{self as sm};
    use serde_json::{Value, json};

    #[test]
    fn invalid_time_evidence_cannot_become_a_partial_offer() {
        let state = json!({"id":"settle","kind":"settle","timeMs":500,"afterSettleMs":0,"provenance":"time:settle"});
        let good = json!({"timeStates":{"selection":null,"offered":[state],"bounds":{"maxStates":8,"horizonMs":10000},"capped":false,"beyondHorizon":false}});
        assert!(execution_time_evidence(&good).is_some());
        for field in ["capped", "beyondHorizon", "selection", "offered"] {
            let mut bad = good.clone();
            bad["timeStates"]
                .as_object_mut()
                .expect("states")
                .remove(field);
            assert!(execution_time_evidence(&bad).is_none(), "{field}");
        }
        let mut bad = good.clone();
        bad["timeStates"]["selection"] = json!({"timeMs":700});
        assert!(execution_time_evidence(&bad).is_none());
        let mut late = state.clone();
        late["timeMs"] = json!(1000.2);
        bad["timeStates"]["selection"] = Value::Null;
        bad["timeStates"]["offered"] = json!([state, late]);
        assert!(execution_time_evidence(&bad).is_none());
    }

    #[test]
    fn what_a_server_left_random_joins_the_evidence_of_the_execution() {
        let server = json!({"diagnostics": {"unseeded": ["sign", "generateKeys"]}});
        let mut execution = json!({"determinism": {"unseeded": ["sign", "publicEncrypt"]}});
        add_server_evidence(&mut execution, &server);
        assert_eq!(
            execution["determinism"]["unseeded"],
            json!(["generateKeys", "publicEncrypt", "sign"])
        );
        let mut seeded = json!({"determinism": {"seed": 1}});
        add_server_evidence(&mut seeded, &json!({"diagnostics": {}}));
        assert_eq!(seeded, json!({"determinism": {"seed": 1}}));
        add_server_evidence(
            &mut seeded,
            &json!({"diagnostics": {"unfinishedResponse": true}}),
        );
        assert_eq!(seeded["serverResponseUnfinished"], true);
    }

    #[test]
    fn executed_document_records_determinism_inputs_and_read_counts() {
        let directory = tempfile::tempdir().expect("tempdir");
        let execution = json!({
            "settledUrl": "https://dui.local/orders",
            "determinism": {
                "schemaVersion": 1,
                "fixedNow": 1735689600000_i64,
                "seed": 7743330_u32,
                "locale": "en-US",
                "timezone": "UTC",
                "clockReads": 3,
                "randomReads": 7
            }
        });
        let of = |base_url, by_server| {
            let artifact_root = directory.path();
            let served = Served {
                base_url,
                artifact_root,
                by_server,
            };
            executed_document(&execution, served).expect("executed document")
        };
        let doc = of("https://dui.local/", false);
        assert!(doc.served_root.starts_with("file:///"), "{doc:?}");
        // The copies of a server's files are in another folder in every run.
        let followed = of("http://localhost:5173/orders?page=2", true);
        assert_eq!(followed.served_root, "http://localhost:5173/");
        assert_eq!(
            doc.determinism,
            Some(sm::ExecutionDeterminismEvidence {
                schema_version: 1,
                fixed_now: 1735689600000,
                seed: 7743330,
                locale: "en-US".to_owned(),
                timezone: "UTC".to_owned(),
                clock_reads: 3,
                random_reads: 7,
                unseeded: Vec::new(),
            })
        );
    }
}
