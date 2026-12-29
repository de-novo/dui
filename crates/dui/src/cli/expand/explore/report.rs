//! Stable graph of evidence references. Durations and memory use stay in the CLI summary.
use super::{BUDGET, PrepareModelRequest, browserless_expand};
use dui_app::explorer::{Branch, Exploration, Limits, MAX_STEPS};
use dui_core::{
    source_model::{ExecutionDeterminismEvidence, SourceModel},
    state_machine::{ConfigurationId, Gap, project, recorded, source},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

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
    let replays = search
        .runs
        .iter()
        .enumerate()
        .map(|(i, run)| recorded::replay(format!("r{i}"), revision, "environment", &run.trace))
        .collect::<Result<Vec<_>, _>>()?;
    let graph = project(revision, &candidates, &replays).map_err(|_| "invalid observed graph")?;
    let terminal = |index: usize| ConfigurationId {
        replay: &replays[index].id,
        visit: search.runs[index].trace.pages.len() - 1,
    };
    let explicit = search.runs[0].trace.steps().len();
    let mut missing = Vec::new();
    let mut configurations = Vec::new();
    let mut paths = Vec::new();
    for (run, replay) in search.runs.iter().zip(&replays) {
        paths.push(json!({
            "id":replay.id, "forkedAt":run.parent.map(terminal), "trace":run.trace,
            "artifactsSha256":run.provenance.digest,
            "verification":"matched", "explicitSteps":explicit,
        }));
        for (visit, facts) in run.trace.pages.iter().enumerate() {
            let id = ConfigurationId {
                replay: &replay.id,
                visit,
            };
            let config = &graph.configurations[&id];
            configurations.push(json!({
                "id":id, "observation":config.observation_id,
                "availableActions":config.observation.available_actions,
                "regions":config.observation.regions,
            }));
            if facts.omitted_controls > 0 {
                missing.push(
                    json!({"at":id,"reason":"omitted-controls","count":facts.omitted_controls}),
                );
            }
            for (index, request) in facts.requests.iter().enumerate() {
                if request.outcome == recorded::RequestOutcome::Pending {
                    missing.push(json!({"at":id,"reason":"pending-response","request":index}));
                }
            }
        }
    }
    let traces: BTreeMap<_, _> = replays
        .iter()
        .zip(&search.runs)
        .map(|(replay, run)| (replay.id.as_str(), &run.trace))
        .collect();
    let mut transitions = Vec::new();
    for edge in &graph.edges {
        let from = &graph.configurations[&edge.from];
        let to = &graph.configurations[&edge.to];
        let trace = traces[edge.from.replay];
        let before = trace.pages.get(edge.from.visit).ok_or("missing start")?;
        let after = trace.pages.get(edge.to.visit).ok_or("missing end")?;
        let (index, step) = trace
            .steps()
            .iter()
            .enumerate()
            .filter(|(_, step)| step.effects.is_some())
            .nth(edge.from.visit)
            .ok_or("missing replay step")?;
        let mut transition = json!({
            "from": edge.from, "to":edge.to, "action":edge.step.action,
            "step":edge.step.origin, "sampleRef":step.sample_id, "inputs":edge.step.inputs,
            "markupChanged":before.markup_sha256 != after.markup_sha256,
            "availableActionsChanged":from.observation.available_actions != to.observation.available_actions,
            "guard":edge.step.guard, "effects":edge.step.effects,
        });
        if step.sample_id.is_some() {
            transition["sampleOrigin"] = json!(if index < explicit {
                "declared"
            } else {
                "generated"
            });
        }
        transitions.push(transition);
    }
    let mut gaps = Vec::new();
    for (at, step) in &graph.gaps {
        let reason = match &step.outcome {
            Err(Gap::Disabled) => "disabled",
            Err(Gap::Unvisited) => "unvisited",
            Err(Gap::MissingResponse(_)) => "missing-response",
            Err(Gap::Failed(reason)) => reason,
            Ok(_) => return Err("a gap cannot have an observed destination"),
        };
        gaps.push(json!({"at":at,"step":step.origin,"action":step.action,"reason":reason}));
    }
    let branches = |items: &[Branch]| {
        items.iter().map(|branch|
        json!({"at":terminal(branch.run),"action":branch.action,"reason":branch.reason})
    ).collect::<Vec<_>>()
    };
    Ok(json!({
        "schemaVersion":1,"revision":revision,"component":request.component,
        "sourceModelSha256":request.model_sha256,"inputsSha256":input_digest(request)?,
        "environment":environment(request,clock),"candidates":graph.candidates,
        "limits":{"depth":limits.depth,"runs":limits.runs,"steps":MAX_STEPS,"timeMs":BUDGET.as_millis()},
        "replays":paths, "configurations":configurations, "transitions":transitions,
        "gaps":gaps, "unresolved":missing, "unvisited":branches(&search.unvisited),
        "failed":branches(&search.failed),
    }))
}
