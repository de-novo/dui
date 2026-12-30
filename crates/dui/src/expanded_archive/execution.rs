//! Executes the screens of an archive, with the static expansion as the fallback.

use dui_core::action_replay::{
    ActionKind, Departure, Destination, ReplayEvidence, UnresolvedDestination,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};

pub(crate) struct ArchiveExecution {
    images: crate::expand_image_assets::ExecutedImages,
    path: std::path::PathBuf,
    digest: String,
    /// CPU time one screen may use; `None` keeps the default budget.
    timeout_ms: Option<u64>,
    executed: usize,
    unverified: usize,
    fallback: usize,
    pub(super) diagnostics: Vec<sm::Diagnostic>,
}

// Only publish fixed categories. Worker messages can include paths, URLs or request data.
pub(super) fn archive_failure_code(reason: &str) -> &'static str {
    match reason.split_once(':').map(|(code, _)| code) {
        Some("timeout-exceeded") => "timeout",
        Some("execution-input-missing")
            if reason.starts_with("execution-input-missing: no built client")
                || reason.starts_with("execution-input-missing: no HTML shell") =>
        {
            "build-missing"
        }
        Some("execution-input-missing")
            if reason.starts_with("execution-input-missing: build proof") =>
        {
            "proof-failed"
        }
        Some("execution-input-missing") => "input-missing",
        Some("execution-proof-missing" | "execution-mount-unproven" | "state-input-unproven") => {
            "proof-failed"
        }
        Some("execution-route-mismatch" | "execution-routing-unresolved") => "route-unproven",
        _ => "runtime-failed",
    }
}

impl ArchiveExecution {
    pub(crate) fn new(
        path: std::path::PathBuf,
        output: &std::path::Path,
        digest: String,
        timeout_ms: Option<u64>,
    ) -> Self {
        Self {
            images: crate::expand_image_assets::ExecutedImages::new(output),
            path,
            digest,
            timeout_ms,
            executed: 0,
            unverified: 0,
            fallback: 0,
            diagnostics: Vec::new(),
        }
    }

    pub(crate) fn summary(&self) -> Value {
        json!({"executed":self.executed,"unverified":self.unverified,"staticFallback":self.fallback})
    }

    pub(super) fn screen(
        &mut self,
        model: &sm::SourceModel,
        inputs: Option<&Value>,
        options: &dui_expand::ExpandOptions,
    ) -> Option<sm::SourceModel> {
        let screens: Vec<_> = model
            .screens
            .iter()
            .filter(|s| s.component == options.component)
            .collect();
        // The combined model has one root per component. Never reuse a route's
        // settled DOM for a different screen sharing the same source component.
        let result = match screens.as_slice() {
            [screen] => self.prepare(model, inputs, options, screen),
            _ => Err("shared-component"),
        };
        for screen in screens {
            let (code, status) = if let Ok((_, unverified)) = &result {
                self.executed += 1;
                if let Some(reason) = unverified {
                    self.unverified += 1;
                    (reason.as_str(), "executed, unverified")
                } else {
                    ("browserless-execution", "executed")
                }
            } else {
                self.fallback += 1;
                (
                    "execution-failed",
                    "execution unavailable or failed, static fallback",
                )
            };
            self.diagnostics.push(sm::Diagnostic {
                code: code.into(),
                message: match &result {
                    Ok(_) => format!("{}: {status}", screen.id),
                    Err(reason) => format!("{}: {status} ({reason})", screen.id),
                },
                location: Some(screen.location.clone()),
            });
        }
        result.ok().map(|(m, _)| m)
    }

    fn prepare(
        &mut self,
        model: &sm::SourceModel,
        inputs: Option<&Value>,
        options: &dui_expand::ExpandOptions,
        screen: &sm::Screen,
    ) -> Result<(sm::SourceModel, Option<String>), &'static str> {
        use crate::browserless_expand as runtime;
        let viewport = options.viewport.ok_or("viewport-missing")?;
        let execute = runtime::ExecuteOptions {
            archive_navigation: true,
            needs_picture: true,
            enabled: true,
            route: screen.route.clone(),
            language: options.values.environment.language.clone(),
            media: viewport.media,
            timeout_ms: self.timeout_ms,
            ..Default::default()
        };
        let prepared = runtime::prepare_model(
            model,
            &runtime::PrepareModelRequest {
                model_path: &self.path,
                component: &options.component,
                inputs,
                state: None,
                width: Some(viewport.width),
                height: viewport.height,
                model_sha256: Some(&self.digest),
                options: &execute,
                expand_options: Some(options),
            },
        )
        .map_err(|(_, error)| archive_failure_code(error["reason"].as_str().unwrap_or_default()))?;
        if let Some(reason) = &prepared.failure {
            return Err(if prepared.draws_nothing() {
                "draws-nothing"
            } else {
                archive_failure_code(reason)
            });
        }
        let mut expanded = match prepared.expanded {
            Some(runtime::PreparedExpansion::Expanded(e)) => e.model,
            Some(runtime::PreparedExpansion::Cached { model, .. }) => {
                serde_json::from_value(model).map_err(|_| "invalid-output")?
            }
            None => return Err("invalid-output"),
        };
        if expanded.components.len() != 1 || expanded.components[0].id != options.component {
            return Err("invalid-output");
        }
        let diagnostics = json!({"diagnostics":expanded.diagnostics});
        let unverified = runtime::executed_verification(&diagnostics)
            .and_then(|v| v["reason"].as_str().map(str::to_owned));
        let end = expanded.screens.iter().find(|shown| shown.id == screen.id);
        if let Some(destination) = end.and_then(|shown| shown.ends_at.as_deref()) {
            self.diagnostics.push(sm::Diagnostic {
                code: "browserless-route-navigation".into(),
                message: format!("{}: default state settled at {destination}", screen.id),
                location: Some(screen.location.clone()),
            });
        }
        let is_doubt = |note: &&sm::Diagnostic| note.code == runtime::UNPROVEN_SIZE;
        for doubt in expanded.diagnostics.iter().filter(is_doubt) {
            self.diagnostics.push(sm::Diagnostic {
                code: doubt.code.clone(),
                message: format!("{}: {}", screen.id, doubt.message),
                location: Some(screen.location.clone()),
            });
        }
        let replay = (expanded.executed_document.as_ref()).and_then(|page| page.replay.as_ref());
        if let Some(departure) = replay.and_then(|replay| replay.departure.as_ref()) {
            self.diagnostics.push(sm::Diagnostic {
                code: "browserless-replay-departure".into(),
                message: format!("{}: {}", screen.id, led_to(departure)),
                location: Some(screen.location.clone()),
            });
        }
        let left = replay.and_then(|replay| departure_of(replay, &expanded.components[0].root));
        publish_page(&mut expanded, &mut self.images, &prepared.dependencies)?;
        if let Some(shown) = (expanded.screens.iter_mut()).find(|shown| shown.id == screen.id) {
            shown.departures.extend(left);
        }
        Ok((expanded, unverified))
    }
}

/// The step that left the screen as the combined model keeps it, tied to the element that the
/// step acted on. Nothing when the run does not name the state it was in.
fn departure_of(replay: &ReplayEvidence, page: &sm::Node) -> Option<sm::ScreenDeparture> {
    let departure = replay.departure.as_ref()?;
    let step = replay.steps.get(departure.step)?;
    if replay.initial_state.trim().is_empty() {
        return None;
    }
    let element = if matches!(step.kind, ActionKind::Back | ActionKind::Forward) {
        Err(sm::NoElement::History)
    } else if step.scoped {
        Err(sm::NoElement::TreeAddress)
    } else {
        let mut found = Vec::new();
        nodes_named(page, &step.target_id, &mut found);
        match found.as_slice() {
            [one] => Ok((*one).to_owned()),
            [] => Err(sm::NoElement::Missing),
            _ => Err(sm::NoElement::Several),
        }
    };
    Some(sm::ScreenDeparture {
        state: replay.initial_state.clone(),
        replay: replay.id.clone(),
        action: step.kind,
        element_reason: element.as_ref().err().copied(),
        element: element.ok(),
        departure: (**departure).clone(),
    })
}

/// The IDs of the nodes whose element has the ID `name` in the page.
fn nodes_named<'a>(node: &'a sm::Node, name: &str, found: &mut Vec<&'a str>) {
    if let sm::Node::Element(element) = node
        && let Some(sm::Expr::Literal { value }) = element.props.get("id")
        && value.as_str() == Some(name)
    {
        found.push(&element.id);
    }
    for child in node.children() {
        nodes_named(child, name, found);
    }
}

/// Where a replay led. The combined model keeps no evidence of the run itself.
fn led_to(departure: &Departure) -> String {
    let there = match &departure.to {
        Destination::Screen { screen } => format!("the screen {screen}"),
        Destination::Unresolved { reason } => match reason {
            UnresolvedDestination::Unmapped => "an address without a screen".to_owned(),
            UnresolvedDestination::Ambiguous => "an address of several screens".to_owned(),
            UnresolvedDestination::External => "an address outside the application".to_owned(),
        },
    };
    format!(
        "step {} of the replay led to {there}, {}",
        departure.step, departure.route
    )
}

/// Copies the images of an executed page and of the pages inside its frames, and removes what
/// belongs to this machine and this run.
fn publish_page(
    page: &mut sm::SourceModel,
    images: &mut crate::expand_image_assets::ExecutedImages,
    dependencies: &std::collections::BTreeMap<String, String>,
) -> Result<(), &'static str> {
    for component in &mut page.components {
        publish_frames(&mut component.root, images, dependencies)?;
    }
    images.attach(page, dependencies);
    page.executed_document = None;
    // Each settled DOM has its own content hash. Its synthetic source
    // location cannot alias a different screen's browserless-dom.json.
    if let Some(file) = (page.files.iter_mut()).find(|file| file.path == "browserless-dom.json") {
        file.path = format!("browserless-dom-{}.json", file.sha256);
        for component in &mut page.components {
            let mut value = serde_json::to_value(&*component).map_err(|_| "invalid-output")?;
            sanitize(&mut value, Some(&file.path));
            *component = serde_json::from_value(value).map_err(|_| "invalid-output")?;
        }
    }
    Ok(())
}

fn publish_frames(
    node: &mut sm::Node,
    images: &mut crate::expand_image_assets::ExecutedImages,
    dependencies: &std::collections::BTreeMap<String, String>,
) -> Result<(), &'static str> {
    if let sm::Node::Element(element) = node
        && let Some(page) = &mut element.embedded_document
    {
        publish_page(page, images, dependencies)?;
    }
    for child in node.children_mut() {
        publish_frames(child, images, dependencies)?;
    }
    Ok(())
}

pub(super) fn public_tree(root: &mut sm::Node) -> Result<(), String> {
    let mut value = serde_json::to_value(&*root).map_err(|e| e.to_string())?;
    sanitize(&mut value, None);
    *root = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn sanitize(value: &mut Value, dom: Option<&str>) {
    match value {
        Value::Array(items) => {
            for item in items {
                sanitize(item, dom);
            }
        }
        Value::Object(object) => {
            if let Some(path) = dom
                && object.get("file").and_then(Value::as_str) == Some("browserless-dom.json")
            {
                object.insert("file".into(), json!(path));
            }
            if object.get("kind").and_then(Value::as_str) == Some("element") {
                if object
                    .get("tag")
                    .and_then(Value::as_str)
                    .is_some_and(|tag| tag.eq_ignore_ascii_case("script"))
                {
                    object.remove("props");
                    object.remove("propSources");
                    object.insert("children".into(), json!([]));
                } else if let Some(props) = object.get_mut("props").and_then(Value::as_object_mut) {
                    props.retain(|key, _| {
                        !key.starts_with("data-dui-execution-")
                            && !key.starts_with("data-dui-measurement")
                            && !matches!(
                                key.as_str(),
                                "dangerouslySetInnerHTML"
                                    | "data-dui-layout-read"
                                    | "data-dui-provenance"
                                    | "data-dui-provenance-confidence"
                            )
                    });
                }
            }
            for item in object.values_mut() {
                sanitize(item, dom);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{archive_failure_code, sanitize};
    use serde_json::json;

    #[test]
    fn archive_failure_categories_never_include_runtime_details() {
        for (detail, expected) in [
            ("timeout-exceeded: private request", "timeout"),
            (
                "execution-input-missing: no built client artifact root was found",
                "build-missing",
            ),
            (
                "execution-input-missing: build proof does not match model",
                "proof-failed",
            ),
            ("execution-proof-missing: private URL", "proof-failed"),
            ("unexpected: private file", "runtime-failed"),
        ] {
            assert_eq!(archive_failure_code(detail), expected);
        }
    }

    #[test]
    fn archive_execution_retains_inert_script_identity_only() {
        let mut value = json!({"kind":"fragment","children":[{"kind":"element","tag":"SCRIPT","id":"s","props":{"src":"private","dangerouslySetInnerHTML":"private"},"propSources":["private"],"children":[{"kind":"text","text":"private"}],"location":{"file":"browserless-dom.json"}}]});
        sanitize(&mut value, Some("one.json"));
        assert_eq!(
            value["children"][0],
            json!({"kind":"element","tag":"SCRIPT","id":"s","children":[],"location":{"file":"one.json"}})
        );
    }
}
