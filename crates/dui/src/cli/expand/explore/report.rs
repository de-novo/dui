//! Stable graph of evidence references. Durations and memory use stay in the CLI summary.
use super::{BUDGET, PrepareModelRequest, browserless_expand};
use dui_app::explorer::{Branch, Exploration, Limits, MAX_STEPS};
use dui_core::{
    source_model::{ExecutionDeterminismEvidence, SourceModel},
    state_machine::{
        source,
        viewer::{self, Address, GraphView},
    },
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(super) fn environment(
    request: &PrepareModelRequest<'_>,
    clock: &ExecutionDeterminismEvidence,
) -> Value {
    let media = request.options.media;
    let state = browserless_expand::selected_state_name(request.inputs, request.state)
        .unwrap_or_else(|| "default".into());
    let selected = request
        .inputs
        .and_then(|inputs| browserless_expand::layered_values(inputs, &state));
    let mut supplied = Vec::new();
    if let Some(values) = selected {
        for layer in ["execution", "environment"] {
            for field in ["storage", "sessionStorage", "cookies", "resources"] {
                if values
                    .get(layer)
                    .and_then(|v| v[field].as_object())
                    .is_some_and(|v| !v.is_empty())
                {
                    supplied.push(format!("{layer}/{field}"));
                }
            }
        }
    }
    json!({
        "state":state, "width":request.width, "height":request.height,
        "suppliedInputs": supplied,
        "language": request.options.language,
        "rootFontSize": request.expand_options.and_then(|o|o.root_font_size),
        "scrollbar": request.expand_options.and_then(|o|o.values.environment.scrollbar.as_ref()),
        "media": {
            "screenSize":media.screen_size, "hover":media.hover, "pointer":media.pointer,
            "reducedMotion":media.prefers_reduced_motion, "contrast":media.prefers_contrast,
            "forcedColors":media.forced_colors, "colorScheme":media.prefers_color_scheme,
        },
        "fixedNow":clock.fixed_now, "seed":clock.seed, "locale":clock.locale, "timezone":clock.timezone,
    })
}

/// Include CLI overrides that may change behavior without affecting the markup.
/// Routes, URLs and resource names are hashed here and never copied to the graph.
pub(super) fn input_digest(request: &PrepareModelRequest<'_>) -> Result<String, &'static str> {
    let options = request.options;
    let resources = request.expand_options.map(|o| {
        o.values
            .environment
            .resources
            .iter()
            .map(|(key, value)| {
                use dui_expand::ResourceAvailability;
                let label = match value {
                    ResourceAvailability::Loaded => "loaded",
                    ResourceAvailability::Failed => "failed",
                    ResourceAvailability::Unknown => "unknown",
                };
                (key, label)
            })
            .collect::<Vec<_>>()
    });
    let bytes = serde_json::to_vec(&(
        request.inputs,
        &options.route,
        &options.base_url,
        &options.module,
        &options.asset_prefix,
        options.site_prefix,
        options.virtual_clock,
        resources,
    ))
    .map_err(|_| "cannot identify controlled inputs")?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub(super) fn graph(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    clock: &ExecutionDeterminismEvidence,
    revision: &str,
    search: &Exploration<super::revision::Proof>,
    limits: Limits,
) -> Result<Value, &'static str> {
    let candidates = source::candidates(&model.components, request.component);
    let terminal = |index: usize| Address {
        replay: format!("r{index}"),
        visit: search.runs[index].trace.pages.len() - 1,
    };
    let explicit = search.runs[0].trace.steps().len();
    let branches = |items: &[Branch]| {
        items
            .iter()
            .map(|item| viewer::Branch {
                at: terminal(item.run),
                action: item.action.clone(),
                reason: item.reason.into(),
            })
            .collect()
    };
    let traces = search.runs.iter().map(|run| &run.trace).collect::<Vec<_>>();
    let view = GraphView::project(
        request.component,
        revision,
        candidates,
        &traces,
        explicit,
        branches(&search.failed),
        branches(&search.unvisited),
    )?;
    let mut result = json!(view);
    let paths = search
        .runs
        .iter()
        .enumerate()
        .map(|(index, run)| {
            json!({
                "id":format!("r{index}"), "forkedAt":run.parent.map(terminal), "trace":run.trace,
                "artifactsSha256":run.provenance.digest,
                "verification":"matched", "explicitSteps":explicit,
            })
        })
        .collect();
    result["replays"] = Value::Array(paths);
    result["sourceModelSha256"] = json!(request.model_sha256);
    result["inputsSha256"] = json!(input_digest(request)?);
    result["environment"] = environment(request, clock);
    result["limits"] = json!({"depth":limits.depth,"runs":limits.runs,"steps":MAX_STEPS,"timeMs":BUDGET.as_millis()});
    Ok(result)
}
