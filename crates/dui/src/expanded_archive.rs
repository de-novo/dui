//! Additive expanded screen-model generation for saved `dui map` archives.
//!
//! `source-model.json` remains the canonical unexpanded source model for interactive
//! state selection, hot reload and `dui expand`. Alongside it, saved archives emit
//! `expanded-model.json`: a schema-v1 `SourceModel` whose screen components are
//! statically expanded via `dui-expand` so model-only renderers (`dui-layout` and
//! GPUI desktop/WebAssembly viewers) can lay out and paint multi-component screens
//! directly from an archived run without re-running the CLI or launching a browser.

use crate::analysis;
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const ARCHIVE_FILE: &str = "expanded-model.json";

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct LocationKey {
    file: String,
    line: u32,
    column: u32,
    start: u32,
    end: u32,
}

impl LocationKey {
    fn from_location(location: &sm::Location) -> Self {
        Self {
            file: location.file.clone(),
            line: location.line,
            column: location.column,
            start: location.start,
            end: location.end,
        }
    }
}

fn collect_node_locations(node: &sm::Node, out: &mut BTreeMap<LocationKey, String>) {
    match node {
        sm::Node::Element(element) => {
            out.entry(LocationKey::from_location(&element.location))
                .or_insert_with(|| element.id.clone());
            for child in &element.children {
                collect_node_locations(child, out);
            }
            if let Some(shadow) = &element.shadow_root
                && let Some(children) = &shadow.children
            {
                for child in children {
                    collect_node_locations(child, out);
                }
            }
        }
        sm::Node::Fragment(fragment) => {
            out.entry(LocationKey::from_location(&fragment.location))
                .or_insert_with(|| fragment.id.clone());
            for child in &fragment.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Layer(layer) => {
            out.entry(LocationKey::from_location(&layer.location))
                .or_insert_with(|| layer.id.clone());
            for child in &layer.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Text(text) => {
            out.entry(LocationKey::from_location(&text.location))
                .or_insert_with(|| text.id.clone());
        }
        sm::Node::Placeholder(placeholder) => {
            out.entry(LocationKey::from_location(&placeholder.location))
                .or_insert_with(|| placeholder.id.clone());
        }
        sm::Node::Instance(instance) => {
            out.entry(LocationKey::from_location(&instance.location))
                .or_insert_with(|| instance.id.clone());
            for child in &instance.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Branch(branch) => {
            out.entry(LocationKey::from_location(&branch.location))
                .or_insert_with(|| branch.id.clone());
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_node_locations(child, out);
                }
            }
        }
        sm::Node::List(list) => {
            out.entry(LocationKey::from_location(&list.location))
                .or_insert_with(|| list.id.clone());
            for child in &list.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::RenderFunction(function) => {
            out.entry(LocationKey::from_location(&function.location))
                .or_insert_with(|| function.id.clone());
            for child in &function.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::CreateElement(create) => {
            out.entry(LocationKey::from_location(&create.location))
                .or_insert_with(|| create.id.clone());
            for child in &create.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Outlet(outlet) => {
            out.entry(LocationKey::from_location(&outlet.location))
                .or_insert_with(|| outlet.id.clone());
        }
        sm::Node::Invoke(invoke) => {
            out.entry(LocationKey::from_location(&invoke.location))
                .or_insert_with(|| invoke.id.clone());
        }
    }
}

fn unique_id(base: &str, used: &BTreeSet<String>) -> String {
    if !used.contains(base) {
        return base.to_owned();
    }
    let mut index = 1usize;
    loop {
        let candidate = format!("{base}#{index}");
        if !used.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn merge_style_evidence(
    target: &mut Vec<sm::ScreenStyleEvidence>,
    incoming: Vec<sm::ScreenStyleEvidence>,
    valid_screens: &BTreeSet<String>,
) {
    let mut by_screen: BTreeMap<String, sm::ScreenStyleEvidence> = BTreeMap::new();
    for entry in target.drain(..) {
        if valid_screens.contains(&entry.screen) {
            by_screen.insert(entry.screen.clone(), entry);
        }
    }
    for entry in incoming {
        if !valid_screens.contains(&entry.screen) {
            continue;
        }
        let slot =
            by_screen
                .entry(entry.screen.clone())
                .or_insert_with(|| sm::ScreenStyleEvidence {
                    screen: entry.screen.clone(),
                    observed: Vec::new(),
                    readable_stylesheets: Vec::new(),
                    unreadable_stylesheets: Vec::new(),
                });
        for kind in entry.observed {
            if !slot.observed.contains(&kind) {
                slot.observed.push(kind);
            }
        }
        for sheet in entry.readable_stylesheets {
            if !slot.readable_stylesheets.contains(&sheet) {
                slot.readable_stylesheets.push(sheet);
            }
        }
        for sheet in entry.unreadable_stylesheets {
            if !slot.unreadable_stylesheets.contains(&sheet) {
                slot.unreadable_stylesheets.push(sheet);
            }
        }
    }
    *target = by_screen.into_values().collect();
}

/// Statically expand every screen component in `model` into a single schema-v1
/// `SourceModel` suitable for direct consumption by `dui-layout` and GPUI viewers.
pub(crate) fn build(
    model: &sm::SourceModel,
    source_inputs: Option<&Value>,
) -> Result<Option<sm::SourceModel>, String> {
    build_for_viewport(model, source_inputs, None, None, None)
}

pub(crate) fn build_for_viewport(
    model: &sm::SourceModel,
    source_inputs: Option<&Value>,
    mut viewport: Option<(dui_expand::Viewport, crate::archive_text::FontSession<'_>)>,
    scrollbar: Option<sm::ScrollbarEnvironment>,
    mut execution: Option<&mut ArchiveExecution>,
) -> Result<Option<sm::SourceModel>, String> {
    let target_components: Vec<String> = if model.screens.is_empty() {
        model
            .components
            .iter()
            .map(|component| component.id.clone())
            .collect()
    } else {
        let mut unique = BTreeSet::new();
        for screen in &model.screens {
            if model.component(&screen.component).is_some() {
                unique.insert(screen.component.clone());
            }
        }
        unique.into_iter().collect()
    };
    if target_components.is_empty() {
        return Ok(None);
    }

    let mut base_values =
        crate::source_inputs::selected_values(source_inputs, None).unwrap_or_default();

    if let Some(scrollbar) = scrollbar {
        base_values.environment.scrollbar = Some(scrollbar);
    }
    let mut files_by_path: BTreeMap<String, sm::SourceFile> = model
        .files
        .iter()
        .map(|file| (file.path.clone(), file.clone()))
        .collect();
    let mut expanded_components: BTreeMap<String, sm::Component> = BTreeMap::new();
    let mut locations_by_component: BTreeMap<String, BTreeMap<LocationKey, String>> =
        BTreeMap::new();
    let mut edges_by_id: BTreeMap<String, sm::Edge> = BTreeMap::new();
    let mut edge_ids: BTreeSet<String> = BTreeSet::new();
    let mut motions_by_id: BTreeMap<String, sm::Motion> = BTreeMap::new();
    let mut animations_by_id: BTreeMap<String, sm::animation::Animation> = BTreeMap::new();
    let mut motion_ids: BTreeSet<String> = BTreeSet::new();
    let mut style_evidence: Vec<sm::ScreenStyleEvidence> = Vec::new();
    let mut color_schemes: Vec<Option<sm::ColorScheme>> = Vec::new();
    let mut root_font_sizes: Vec<Option<sm::Length>> = Vec::new();
    let mut environment: Option<sm::ExpansionEnvironment> = None;

    for component_id in &target_components {
        let options = dui_expand::ExpandOptions {
            component: component_id.clone(),
            values: base_values.clone(),
            viewport: viewport.as_ref().map(|(size, _)| *size),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: BTreeMap::new(),
        };
        let executed = execution
            .as_deref_mut()
            .and_then(|run| run.screen(model, source_inputs, &options));
        let expanded_model = if let Some(expanded) = executed {
            expanded
        } else {
            let expanded = match &mut viewport {
                Some((_, fonts)) => crate::browserless_expand::expand_container_query_fixed_point(
                    fonts, model, &options,
                )
                .map(|result| result.expanded),
                None => dui_expand::expand_model(model, &options),
            }
            .map_err(|error| format!("expand {component_id}: {error}"))?;
            expanded.model
        };
        for file in expanded_model.files {
            files_by_path.entry(file.path.clone()).or_insert(file);
        }
        if let Some(doc) = &expanded_model.document_style {
            style_evidence.extend(doc.style_evidence.clone());
            color_schemes.push(doc.color_scheme);
            root_font_sizes.push(doc.root_font_size.clone());
        } else {
            color_schemes.push(None);
            root_font_sizes.push(None);
        }
        if environment.is_none() {
            environment = expanded_model.environment;
        }
        for mut edge in expanded_model.edges {
            let id = unique_id(&edge.id, &edge_ids);
            edge.id = id.clone();
            edge_ids.insert(id.clone());
            edges_by_id.insert(id, edge);
        }
        for mut motion in expanded_model.motion {
            let id = unique_id(&motion.id, &motion_ids);
            motion.id = id.clone();
            motion_ids.insert(id.clone());
            motions_by_id.insert(id, motion);
        }
        for mut animation in expanded_model.animations {
            let id = unique_id(&animation.id, &motion_ids);
            animation.id = id.clone();
            motion_ids.insert(id.clone());
            animations_by_id.insert(id, animation);
        }
        if let Some(component) = expanded_model.components.into_iter().next() {
            let mut locations = BTreeMap::new();
            collect_node_locations(&component.root, &mut locations);
            locations_by_component.insert(component.id.clone(), locations);
            expanded_components.insert(component.id.clone(), component);
        }
    }

    if expanded_components.is_empty() {
        return Ok(None);
    }

    let expanded_component_ids: BTreeSet<String> = expanded_components.keys().cloned().collect();
    let mut screens: Vec<sm::Screen> = model
        .screens
        .iter()
        .filter(|screen| expanded_component_ids.contains(&screen.component))
        .cloned()
        .collect();
    for screen in &mut screens {
        screen.layout_chain.clear();
    }
    screens.sort_by(|left, right| left.id.cmp(&right.id));
    let valid_screens: BTreeSet<String> = screens.iter().map(|screen| screen.id.clone()).collect();

    // Preserve cross-screen navigation edges from the source model so standalone
    // readers of `expanded-model.json` retain the complete screen graph.
    let original_edges_by_id: BTreeMap<&str, &sm::Edge> = model
        .edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    let screen_component_by_id: BTreeMap<&str, &str> = screens
        .iter()
        .map(|screen| (screen.id.as_str(), screen.component.as_str()))
        .collect();
    let mut existing_screen_links: BTreeSet<(String, String)> = BTreeSet::new();
    for edge in edges_by_id.values() {
        if let sm::EdgeTarget::Screen { screen } = &edge.to {
            existing_screen_links.insert((edge.from.clone(), screen.clone()));
        }
    }
    for relation in model.screen_edges() {
        let Some(original) = original_edges_by_id.get(relation.edge.as_str()).copied() else {
            continue;
        };
        let sm::EdgeTarget::Screen { screen: target } = &original.to else {
            continue;
        };
        if !valid_screens.contains(&relation.from) || !valid_screens.contains(target) {
            continue;
        }
        let Some(component_id) = screen_component_by_id.get(relation.from.as_str()).copied() else {
            continue;
        };
        let Some(component) = expanded_components.get(component_id) else {
            continue;
        };
        let from_node = locations_by_component
            .get(component_id)
            .and_then(|locations| locations.get(&LocationKey::from_location(&original.location)))
            .cloned()
            .unwrap_or_else(|| component.root.id().to_owned());
        if !existing_screen_links.insert((from_node.clone(), target.clone())) {
            continue;
        }
        let mut edge = original.clone();
        edge.id = unique_id(&original.id, &edge_ids);
        edge.from = from_node;
        edge_ids.insert(edge.id.clone());
        edges_by_id.insert(edge.id.clone(), edge);
    }

    let mut document_style = model.document_style.clone();
    if let Some(doc) = &mut document_style {
        doc.display_classes
            .retain(|component, _| component == "*" || expanded_component_ids.contains(component));
        merge_style_evidence(&mut doc.style_evidence, style_evidence, &valid_screens);
        if doc.color_scheme.is_none()
            && let Some(first) = color_schemes.first().copied().flatten()
            && color_schemes.iter().all(|scheme| *scheme == Some(first))
        {
            doc.color_scheme = Some(first);
        }
        if doc.root_font_size.is_none()
            && let Some(first) = root_font_sizes.first().cloned().flatten()
            && root_font_sizes
                .iter()
                .all(|size| size.as_ref() == Some(&first))
        {
            doc.root_font_size = Some(first);
        }
        if doc.is_empty() {
            document_style = None;
        }
    }

    let mut files: Vec<sm::SourceFile> = files_by_path.into_values().collect();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let mut components: Vec<sm::Component> = expanded_components.into_values().collect();
    components.sort_by(|left, right| left.id.cmp(&right.id));
    let mut edges: Vec<sm::Edge> = edges_by_id
        .into_values()
        .filter(|edge| match &edge.to {
            sm::EdgeTarget::Screen { screen } => valid_screens.contains(screen),
            sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => true,
        })
        .collect();
    edges.sort_by(|left, right| left.id.cmp(&right.id));
    let mut motion: Vec<sm::Motion> = motions_by_id.into_values().collect();
    motion.sort_by(|left, right| left.id.cmp(&right.id));
    let animations = animations_by_id.into_values().collect();

    let mut combined = sm::SourceModel {
        schema_version: model.schema_version,
        extractor: model.extractor.clone(),
        files,
        screens,
        components,
        document_style,
        document_ancestry: Vec::new(),
        built_css_cascade: model.built_css_cascade.clone(),
        motion,
        animations,
        item_schemas: model.item_schemas.clone(),
        session_reads: model.session_reads.clone(),
        session_writes: model.session_writes.clone(),
        fetch_reads: model.fetch_reads.clone(),
        tokens: model.tokens.clone(),
        edges,
        redirect_edges: model.redirect_edges.clone(),
        diagnostics: model.diagnostics.clone(),
        mock_values: model.mock_values.clone(),
        viewport_values: model.viewport_values.clone(),
        environment,
        executed_document: model.executed_document.clone(),
        text_selection: None,
    };

    if let Some(run) = execution {
        combined.executed_document = None;
        combined.diagnostics.append(&mut run.diagnostics);
        // Also sanitize static fallbacks. Preserve the node and its identity.
        for component in &mut combined.components {
            public_tree(&mut component.root)?;
        }
    }
    sm::validate(&combined).map_err(|errors| {
        errors
            .iter()
            .take(5)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    Ok(Some(combined))
}

/// Write `expanded-model.json` beside `source-model.json` and attach additive references
/// to `graph` and `report` before those archive files are stored.
pub(crate) fn attach_to_archive(
    out: &Path,
    model: &sm::SourceModel,
    source_inputs: Option<&Value>,
    graph: &mut Value,
    report: &mut Value,
) -> Result<bool, (u8, Value)> {
    match build(model, source_inputs) {
        Ok(Some(expanded)) => {
            analysis::store_serialized(&out.join(ARCHIVE_FILE), &expanded)?;
            graph["expandedModel"] = json!(ARCHIVE_FILE);
            report["expandedModel"] = json!(ARCHIVE_FILE);

            let screen_ids: BTreeSet<&str> = expanded
                .screens
                .iter()
                .map(|screen| screen.id.as_str())
                .collect();
            let screen_components: BTreeSet<&str> = expanded
                .screens
                .iter()
                .map(|screen| screen.component.as_str())
                .collect();
            let screen_routes: BTreeSet<&str> = expanded
                .screens
                .iter()
                .filter_map(|screen| screen.route.as_deref())
                .collect();
            if let Some(nodes) = graph["nodes"].as_array_mut() {
                for node in nodes {
                    if node["kind"] != "screen" {
                        continue;
                    }
                    let matched = node["id"]
                        .as_str()
                        .is_some_and(|id| screen_ids.contains(id))
                        || node["component"]
                            .as_str()
                            .is_some_and(|component| screen_components.contains(component))
                        || node["label"]
                            .as_str()
                            .is_some_and(|route| screen_routes.contains(route));
                    if matched {
                        node["expandedModel"] = json!(ARCHIVE_FILE);
                        node["sourceModel"] = json!(ARCHIVE_FILE);
                    }
                }
            }
            Ok(true)
        }
        Ok(None) => Ok(false),
        Err(error) => {
            report["expandedModelError"] = json!(error);
            Ok(false)
        }
    }
}

pub(crate) struct ArchiveExecution {
    images: crate::expand_image_assets::ExecutedImages,
    path: std::path::PathBuf,
    digest: String,
    executed: usize,
    unverified: usize,
    fallback: usize,
    diagnostics: Vec<sm::Diagnostic>,
}

// Only publish fixed categories. Worker messages can include paths, URLs or request data.
fn archive_failure_code(reason: &str) -> &'static str {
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
    pub(crate) fn new(path: std::path::PathBuf, output: &std::path::Path, digest: String) -> Self {
        Self {
            images: crate::expand_image_assets::ExecutedImages::new(output),
            path,
            digest,
            executed: 0,
            unverified: 0,
            fallback: 0,
            diagnostics: Vec::new(),
        }
    }

    pub(crate) fn summary(&self) -> Value {
        json!({"executed":self.executed,"unverified":self.unverified,"staticFallback":self.fallback})
    }

    fn screen(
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
            enabled: true,
            route: screen.route.clone(),
            language: options.values.environment.language.clone(),
            media: viewport.media,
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
        if let Some(reason) = prepared.failure {
            return Err(archive_failure_code(&reason));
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
        if let Some(destination) = prepared
            .evidence
            .as_ref()
            .and_then(|v| v["archiveDestination"].as_str())
        {
            self.diagnostics.push(sm::Diagnostic {
                code: "browserless-route-navigation".into(),
                message: format!("{}: default state settled at {destination}", screen.id),
                location: Some(screen.location.clone()),
            });
        }
        self.images.attach(&mut expanded, &prepared.dependencies);
        expanded.executed_document = None;
        // Each settled DOM has its own content hash. Its synthetic source
        // location cannot alias a different screen's browserless-dom.json.
        if let Some(file) = expanded
            .files
            .iter_mut()
            .find(|f| f.path == "browserless-dom.json")
        {
            file.path = format!("browserless-dom-{}.json", file.sha256);
            let mut value =
                serde_json::to_value(&expanded.components[0]).map_err(|_| "invalid-output")?;
            sanitize(&mut value, Some(&file.path));
            expanded.components[0] = serde_json::from_value(value).map_err(|_| "invalid-output")?;
        }
        Ok((expanded, unverified))
    }
}

fn public_tree(root: &mut sm::Node) -> Result<(), String> {
    let mut value = serde_json::to_value(&*root).map_err(|e| e.to_string())?;
    sanitize(&mut value, None);
    *root = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(())
}

fn sanitize(value: &mut Value, dom: Option<&str>) {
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
    use super::*;
    use std::fs;
    use std::path::PathBuf;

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
            assert_eq!(super::archive_failure_code(detail), expected);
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

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(path, content).expect("write test fixture file");
    }

    fn count_boxes(node: &dui_layout::BoxNode) -> usize {
        1 + node.children.iter().map(count_boxes).sum::<usize>()
    }

    fn assert_all_boxes_finite(node: &dui_layout::BoxNode) {
        assert!(node.x.is_finite() && node.y.is_finite());
        assert!(node.width.is_finite() && node.height.is_finite());
        assert!(node.width >= 0.0 && node.height >= 0.0);
        for child in &node.children {
            assert_all_boxes_finite(child);
        }
    }

    fn has_placeholder(node: &sm::Node) -> bool {
        match node {
            sm::Node::Placeholder(_) => true,
            sm::Node::Element(el) => el.children.iter().any(has_placeholder),
            sm::Node::Fragment(fr) => fr.children.iter().any(has_placeholder),
            sm::Node::Layer(layer) => layer.children.iter().any(has_placeholder),
            sm::Node::Instance(inst) => inst.children.iter().any(has_placeholder),
            sm::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| arm.children.iter().any(has_placeholder)),
            sm::Node::List(list) => list.children.iter().any(has_placeholder),
            sm::Node::RenderFunction(rf) => rf.children.iter().any(has_placeholder),
            sm::Node::CreateElement(ce) => ce.children.iter().any(has_placeholder),
            sm::Node::Text(_) | sm::Node::Outlet(_) | sm::Node::Invoke(_) => false,
        }
    }

    fn layout_input(component: &str) -> dui_layout::LayoutInput {
        dui_layout::LayoutInput {
            component: component.to_owned(),
            width: 1440.0,
            height: 920.0,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        }
    }

    fn layout_every_screen(model: &sm::SourceModel) {
        assert!(
            !model.screens.is_empty(),
            "expected at least one screen in expanded model"
        );
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        for screen in &model.screens {
            let input = layout_input(&screen.component);
            let tree =
                dui_layout::layout_model(model, &input, &mut measurer).unwrap_or_else(|error| {
                    panic!(
                        "dui-layout failed for screen {} ({}): {error}",
                        screen.id, screen.component
                    )
                });
            assert_all_boxes_finite(&tree.root);
            assert!(
                count_boxes(&tree.root) >= 1,
                "expected non-empty box tree for screen {} ({})",
                screen.id,
                screen.component
            );
        }
    }

    #[test]
    fn react_multi_component_archive_emits_schema_valid_expanded_model_that_lays_out_every_screen()
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(
            &root.join("package.json"),
            r#"{"name":"react-multi","private":true,"dependencies":{"react":"^19.0.0","react-dom":"^19.0.0","react-router-dom":"^7.0.0"}}"#,
        );
        write_file(
            &root.join("src/components/AppShell.tsx"),
            r#"
export function AppShell({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <>
      <header>
        <nav>
          <a href="/">Overview</a>
          <a href="/settings">Settings</a>
        </nav>
        <h1>{title}</h1>
      </header>
      <main>{children}</main>
      <footer>Workspace footer</footer>
    </>
  );
}
"#,
        );
        write_file(
            &root.join("src/components/MetricCard.tsx"),
            r#"
export function MetricCard({ label, value }: { label: string; value: string }) {
  return (
    <section>
      <h2>{label}</h2>
      <p>{value}</p>
    </section>
  );
}
"#,
        );
        write_file(
            &root.join("src/pages/Overview.tsx"),
            r#"
import { AppShell } from "../components/AppShell";
import { MetricCard } from "../components/MetricCard";

export function Overview({ showBanner }: { showBanner?: boolean }) {
  return (
    <AppShell title="Overview">
      <MetricCard label="Active runs" value="42" />
      {showBanner ? <aside>Banner active</aside> : null}
    </AppShell>
  );
}
"#,
        );
        write_file(
            &root.join("src/pages/Settings.tsx"),
            r#"
import { AppShell } from "../components/AppShell";

export function Settings() {
  return (
    <AppShell title="Settings">
      <section>
        <p>Notification preferences</p>
      </section>
    </AppShell>
  );
}
"#,
        );
        write_file(
            &root.join("src/App.tsx"),
            r#"
import { BrowserRouter, Route, Routes } from "react-router-dom";
import { Overview } from "./pages/Overview";
import { Settings } from "./pages/Settings";

export function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Overview />} />
        <Route path="/settings" element={<Settings />} />
      </Routes>
    </BrowserRouter>
  );
}
"#,
        );
        write_file(
            &root.join("src/main.tsx"),
            r#"
import { createRoot } from "react-dom/client";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(<App />);
"#,
        );

        let reply =
            crate::tsx_map::publish(root, &root.join("src/main.tsx")).expect("tsx_map::publish");
        let output = PathBuf::from(reply["output"].as_str().expect("archive output dir"));

        let source_text =
            fs::read_to_string(output.join("source-model.json")).expect("read source-model.json");
        let source_model = sm::SourceModel::from_json(&source_text).expect("valid source model");

        // On the unexpanded source model, the Overview screen root is `<AppShell>` (a component
        // instance), which previously failed direct layout with `component expands to no layout nodes`.
        let overview_screen = source_model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/"))
            .expect("overview screen");
        let unexpanded_err = dui_layout::layout_model(
            &source_model,
            &layout_input(&overview_screen.component),
            &mut dui_layout::DeterministicTextMeasurer::default(),
        )
        .expect_err("unexpanded component-instance root cannot lay out directly");
        assert!(
            unexpanded_err
                .to_string()
                .contains("component expands to no layout nodes"),
            "unexpected error: {unexpanded_err}"
        );

        // The archive additively writes `expanded-model.json` and preserves `source-model.json`.
        let expanded_text =
            fs::read_to_string(output.join(ARCHIVE_FILE)).expect("read expanded-model.json");
        let expanded_model =
            sm::SourceModel::from_json(&expanded_text).expect("schema-valid expanded model");
        assert_eq!(expanded_model.screens.len(), source_model.screens.len());

        let graph: Value =
            serde_json::from_str(&fs::read_to_string(output.join("graph.json")).expect("graph"))
                .expect("parse graph.json");
        let report: Value =
            serde_json::from_str(&fs::read_to_string(output.join("report.json")).expect("report"))
                .expect("parse report.json");
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert_eq!(graph["expandedModel"], ARCHIVE_FILE);
        assert_eq!(report["sourceModel"], "source-model.json");
        assert_eq!(report["expandedModel"], ARCHIVE_FILE);
        for node in graph["nodes"].as_array().expect("graph nodes") {
            if node["kind"] == "screen" {
                assert_eq!(node["expandedModel"], ARCHIVE_FILE);
                assert_eq!(node["sourceModel"], ARCHIVE_FILE);
            }
        }

        // Unresolved dynamic prop (`showBanner`) stays honest as a placeholder rather than inventing UI.
        let expanded_overview = expanded_model
            .component(&overview_screen.component)
            .expect("expanded overview component");
        assert!(
            has_placeholder(&expanded_overview.root),
            "unresolved dynamic branch must remain an explicit placeholder"
        );

        // Every screen in `expanded-model.json` now lays out cleanly with finite boxes.
        layout_every_screen(&expanded_model);
    }

    #[test]
    fn repo_react_router_object_fixture_expands_and_lays_out_every_screen() {
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/react-router-object");
        if !fixture.is_dir() {
            return;
        }
        let reply = crate::tsx_map::publish(&fixture, &fixture.join("src/main.tsx"))
            .expect("publish react-router-object");
        let output = PathBuf::from(reply["output"].as_str().expect("archive output dir"));
        let expanded_text =
            fs::read_to_string(output.join(ARCHIVE_FILE)).expect("read expanded-model.json");
        let expanded_model =
            sm::SourceModel::from_json(&expanded_text).expect("valid expanded react-router-object");
        layout_every_screen(&expanded_model);
    }

    #[test]
    fn vue_multi_component_archive_emits_schema_valid_expanded_model_that_lays_out_every_screen() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(
            &root.join("package.json"),
            r#"{"name":"vue-multi","private":true,"type":"module","dependencies":{"vue":"^3.5.0","vue-router":"^5.0.0"}}"#,
        );
        write_file(
            &root.join("index.html"),
            r#"<!doctype html><html><body><div id="app"></div><script type="module" src="/main.js"></script></body></html>"#,
        );
        write_file(
            &root.join("main.js"),
            r##"import { createApp } from "vue";
import { createRouter, createWebHistory, RouterView } from "vue-router";
import HomePage from "./src/pages/index.vue";
import ReportsPage from "./src/pages/reports.vue";

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: "/", component: HomePage },
    { path: "/reports", component: ReportsPage },
  ],
});
createApp(RouterView).use(router).mount("#app");
"##,
        );
        write_file(
            &root.join("src/route-map.d.ts"),
            r#"import type { RouteRecordInfo } from "vue-router";

declare module "vue-router/auto-routes" {
  export interface RouteNamedMap {
    "/": RouteRecordInfo<"/", "/", Record<never, never>, Record<never, never>, never>;
    "/reports": RouteRecordInfo<"/reports", "/reports", Record<never, never>, Record<never, never>, never>;
  }

  export interface _RouteFileInfoMap {
    "src/pages/index.vue": {
      routes: "/";
      views: never;
      pathParamNames: never;
    };
    "src/pages/reports.vue": {
      routes: "/reports";
      views: never;
      pathParamNames: never;
    };
  }
}
"#,
        );
        write_file(
            &root.join("src/components/PageShell.vue"),
            r#"<template>
  <header>
    <nav>
      <a href="/">Home</a>
      <a href="/reports">Reports</a>
    </nav>
  </header>
  <main><slot /></main>
  <footer>Vue footer</footer>
</template>
"#,
        );
        write_file(
            &root.join("src/pages/index.vue"),
            r#"<script setup lang="ts">
import PageShell from "../components/PageShell.vue";
</script>
<template>
  <PageShell>
    <h1>Dashboard</h1>
    <p>Summary metrics</p>
  </PageShell>
</template>
"#,
        );
        write_file(
            &root.join("src/pages/reports.vue"),
            r#"<script setup lang="ts">
import PageShell from "../components/PageShell.vue";
</script>
<template>
  <PageShell>
    <h1>Reports</h1>
    <p>Quarterly review</p>
  </PageShell>
</template>
"#,
        );

        let model = crate::vue::extract_source_model(root).expect("extract vue source model");
        let out = dir.path().join("archive");
        fs::create_dir_all(&out).expect("archive dir");
        let mut graph = json!({
            "nodes": model
                .screens
                .iter()
                .map(|screen| json!({
                    "id": screen.id,
                    "kind": "screen",
                    "label": screen.route.as_deref().unwrap_or(&screen.name),
                    "component": screen.component,
                }))
                .collect::<Vec<_>>(),
            "edges": [],
            "cells": [],
            "overview": [],
            "sourceModel": "source-model.json",
        });
        let mut report = json!({
            "sourceModel": "source-model.json",
            "cells": [],
        });
        analysis::store_serialized(&out.join("source-model.json"), &model)
            .expect("store vue source-model");
        let attached = attach_to_archive(&out, &model, None, &mut graph, &mut report)
            .expect("attach expanded vue archive");
        assert!(attached, "vue expanded archive failed: {report}");

        let expanded_text =
            fs::read_to_string(out.join(ARCHIVE_FILE)).expect("read vue expanded-model.json");
        let expanded_model =
            sm::SourceModel::from_json(&expanded_text).expect("schema-valid vue expanded model");
        assert_eq!(expanded_model.screens.len(), model.screens.len());
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert_eq!(graph["expandedModel"], ARCHIVE_FILE);
        assert_eq!(report["expandedModel"], ARCHIVE_FILE);
        layout_every_screen(&expanded_model);
    }

    #[test]
    fn astro_multi_root_archive_lays_out_skip_link_header_main_and_footer() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(
            &root.join("package.json"),
            r#"{"name":"astro-multi-root","private":true,"dependencies":{"astro":"^5.0.0"}}"#,
        );
        write_file(
            &root.join("src/pages/index.astro"),
            "<h1>Home</h1><a href=\"/posts\">Posts</a>\n",
        );
        write_file(
            &root.join("src/pages/posts.astro"),
            "<h1>Posts</h1><p>Archive</p>\n",
        );
        let page_html = |title: &str, body: &str| {
            format!(
                concat!(
                    "<!doctype html><html><head><title>{title}</title></head><body>",
                    "<a class=\"skip\" href=\"#main-content\">Skip to content</a>",
                    "<header><nav><a href=\"/\">Home</a><a href=\"/posts\">Posts</a></nav></header>",
                    "<main id=\"main-content\">{body}</main>",
                    "<footer>AstroPaper footer</footer>",
                    "</body></html>"
                ),
                title = title,
                body = body
            )
        };
        write_file(
            &root.join("dist/index.html"),
            &page_html("Home", "<h1>Mingalaba</h1><p>Welcome post</p>"),
        );
        write_file(
            &root.join("dist/posts/index.html"),
            &page_html("Posts", "<h1>All Posts</h1><article>Entry one</article>"),
        );

        let reply = crate::astro_map::capture(root, false).expect("astro_map::capture");
        let output = PathBuf::from(reply["output"].as_str().expect("astro archive dir"));

        let graph: Value =
            serde_json::from_str(&fs::read_to_string(output.join("graph.json")).expect("graph"))
                .expect("parse astro graph.json");
        let report: Value =
            serde_json::from_str(&fs::read_to_string(output.join("report.json")).expect("report"))
                .expect("parse astro report.json");
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert_eq!(graph["expandedModel"], ARCHIVE_FILE);
        assert_eq!(report["sourceModel"], "source-model.json");
        assert_eq!(report["expandedModel"], ARCHIVE_FILE);

        let source_model = sm::SourceModel::from_json(
            &fs::read_to_string(output.join("source-model.json")).expect("read astro source model"),
        )
        .expect("valid astro source model");
        let expanded_model = sm::SourceModel::from_json(
            &fs::read_to_string(output.join(ARCHIVE_FILE)).expect("read astro expanded model"),
        )
        .expect("valid astro expanded model");

        // Both source-model.json (multi-root fragment) and expanded-model.json lay out all 4 top-level regions!
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        for model in [&source_model, &expanded_model] {
            layout_every_screen(model);
            let home = model
                .screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some("/"))
                .expect("astro home screen");
            let tree =
                dui_layout::layout_model(model, &layout_input(&home.component), &mut measurer)
                    .expect("layout home");
            fn collect_tags(node: &dui_layout::BoxNode, out: &mut Vec<String>) {
                if let Some(tag) = &node.tag {
                    out.push(tag.clone());
                }
                for child in &node.children {
                    collect_tags(child, out);
                }
            }
            let mut tags = Vec::new();
            collect_tags(&tree.root, &mut tags);
            assert!(tags.iter().any(|t| t == "a"), "missing skip link: {tags:?}");
            assert!(
                tags.iter().any(|t| t == "header"),
                "missing header: {tags:?}"
            );
            assert!(tags.iter().any(|t| t == "main"), "missing main: {tags:?}");
            assert!(
                tags.iter().any(|t| t == "footer"),
                "missing footer: {tags:?}"
            );
        }
    }
}
