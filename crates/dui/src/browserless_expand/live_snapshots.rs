//! Owns answering geometry reads from the document at the moment of the read.

use super::{
    container_fixed_point::{ContainerFixedPointExpansion, SeenContainers},
    executed_model::model_with_executed_root,
    execution_evidence::bind_executed_styles,
    measurement_feedback::{MeasurementViewport, measurement_feedback},
    model_queries::{element_style_value, literal_string},
    probe_context::ProbeContext,
    shadow_evidence::validate_shadow_boundaries,
    step_times::{Step, StepTimes},
};
use crate::{
    archive_text::FontSession,
    expand_image_assets::{FilesRead, annotate_intrinsic_dimensions},
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Value, json};
use std::{collections::BTreeSet, time::Instant};

// Report only bounded counts and CSS property names. The
// underlying trace can contain selectors, node identities and source data.
#[derive(Default)]
pub(super) struct RectangleTrace {
    pub(super) issues: BTreeSet<&'static str>,
    pub(super) modeled: BTreeSet<sm::StyleProperty>,
    pub(super) properties: BTreeSet<String>,
    pub(super) unresolved: usize,
    pub(super) dependent_unresolved: usize,
    pub(super) truncated: bool,
}

impl RectangleTrace {
    fn observe(&mut self, feedback: &Value, sites: &BTreeSet<String>, dependent: Option<&str>) {
        for row in feedback["unresolved"].as_array().into_iter().flatten() {
            let Some(path) = row["xpath"].as_str() else {
                continue;
            };
            if sites.contains(path) {
                self.unresolved += 1;
            } else if dependent == Some(path) {
                self.dependent_unresolved += 1;
            } else {
                continue;
            }
            self.truncated |= row["blockersTruncated"] == true;
            for reason in row["blockingBoxes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|group| &group["reason"])
                .chain(row["reasons"].as_array().into_iter().flatten())
            {
                let Some(text) = reason.as_str() else {
                    continue;
                };
                let text = text.strip_prefix("an ancestor's ").unwrap_or(text);
                let category = match text {
                    "display is unresolved" => "display",
                    "element was not laid out" | "an ancestor was not laid out" => "absent-box",
                    "overflow-wrap emergency wrapping is not proven" => "text-wrap",
                    "table column boxes are not laid out" => "table-column",
                    "box is not finite" => "non-finite-box",
                    _ if text.contains("replaced element size is unknown") => "intrinsic-size",
                    _ if text.starts_with("unmodeled property ") => "unmodeled-style",
                    _ => {
                        if let Some(property) = dui_layout::unresolved_entry_property(text) {
                            self.modeled.insert(property);
                            "unresolved-style"
                        } else {
                            "other"
                        }
                    }
                };
                self.issues.insert(category);
                if let Some(property) = text
                    .strip_prefix("unmodeled property ")
                    .and_then(|text| text.strip_suffix(" may affect layout"))
                    .filter(|prop| {
                        !prop.is_empty()
                            && prop.len() <= 64
                            && !prop.starts_with("--")
                            && prop
                                .bytes()
                                .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
                    })
                {
                    if self.properties.len() < 32 {
                        self.properties.insert(property.to_owned());
                    } else if !self.properties.contains(property) {
                        self.truncated = true;
                    }
                }
            }
        }
    }
}

pub(super) fn rectangle_frame_limit(
    retry: bool,
    previous_compact: bool,
    current_compact: bool,
) -> usize {
    if retry && previous_compact && current_compact {
        12
    } else {
        6
    }
}

// The renderer's fallback is not evidence for a rem translation. Use the
// viewport initial size only when no compiled font-size write can reach html.
fn initial_intersection_rem(
    snapshot: &Value,
    model: &SourceModel,
    options: &dui_expand::ExpandOptions,
) -> Option<f64> {
    if let Some(size) = options.root_font_size {
        return Some(size);
    }
    let root = &snapshot["tree"];
    let attrs = root["attributes"].as_object()?;
    let table = model.built_css_cascade.as_ref()?;
    if root["tag"] != "html"
        || attrs.contains_key("style")
        || !table.unknown_sheets.is_empty()
        || table.keyframes.iter().any(|frame| {
            frame.properties_unknown
                || frame
                    .properties
                    .iter()
                    .any(|p| matches!(p.as_str(), "font-size" | "font" | "all"))
        })
    {
        return None;
    }
    let classes = attrs
        .get("class")
        .and_then(Value::as_str)
        .unwrap_or_default();
    for rule in &table.rules {
        if !rule.declarations.iter().any(|d| {
            matches!(d.css_property.as_str(), "font" | "font-size" | "all")
                || d.longhands
                    .iter()
                    .chain(&d.omitted_longhand_resets)
                    .any(|lh| lh.css_property == "font-size")
        }) {
            continue;
        }
        let ast = &rule.selector_ast;
        if ast.parse_error || ast.relative_combinator.is_some() {
            return None;
        }
        if rule.when.iter().any(|condition| {
            dui_expand::media_query_match(condition, options.viewport, None)
                == dui_expand::MediaQueryMatch::DoesNotMatch
        }) {
            continue;
        }
        // A document root has neither an ancestor nor a preceding sibling.
        if !ast.combinators.is_empty() {
            continue;
        }
        let [compound] = ast.compounds.as_slice() else {
            return None;
        };
        if compound
            .tag
            .as_ref()
            .is_some_and(|tag| !tag.eq_ignore_ascii_case("html"))
            || compound.pseudo_classes.iter().any(|pseudo| pseudo.element)
            || compound.classes.iter().any(|class| {
                !classes
                    .split_ascii_whitespace()
                    .any(|c| c.eq_ignore_ascii_case(class))
            })
        {
            continue;
        }
        return None;
    }
    Some(options.viewport?.initial_font_size)
}

// A live frame cannot attest to a navigation. Only a completed, validated
// execution can authorize a second URL for the next replay. Match the entire
// observed URL (including query and fragment), not just the model route.
pub(super) struct SnapshotRoutes<'a> {
    pub(super) request: &'a str,
    pub(super) source: (&'a str, String),
    pub(super) destination: Option<(String, &'a str, String)>,
}

impl SnapshotRoutes<'_> {
    pub(super) fn resolve(&self, snapshot: &Value) -> Option<(&str, &str)> {
        let url = snapshot["settledUrl"].as_str()?;
        if url == self.request {
            return Some((self.source.0, &self.source.1));
        }
        let (observed, component, proof) = self.destination.as_ref()?;
        (url == observed).then_some((*component, proof.as_str()))
    }
}

/// What the layout of a snapshot answers.
pub(super) struct SnapshotBoxes {
    pub(super) boxes: Value,
    /// The scripts that the page displays, so their text is laid out too. Nothing when one of
    /// them has no path.
    pub(super) shown_scripts: Option<BTreeSet<String>>,
    /// The picture and font files that it took a size from.
    pub(super) files: FilesRead,
}

/// What the layouts of one page after another leave behind.
#[derive(Default)]
pub(super) struct AnsweredPages {
    pub(super) containers: SeenContainers,
    /// How often they did each step, until somebody takes it.
    pub(super) times: StepTimes,
}

/// What the layout of a page needs beside the page.
pub(super) struct AnswerTools<'t, 'm> {
    pub(super) fonts: &'t mut FontSession<'m>,
    pub(super) pages: &'t mut AnsweredPages,
}

fn snapshot_feedback(
    snapshot: &Value,
    mut reads: Value,
    context: &ProbeContext,
    model: &SourceModel,
    routes: &SnapshotRoutes<'_>,
    tools: &mut AnswerTools<'_, '_>,
    options: &dui_expand::ExpandOptions,
) -> Option<(SnapshotBoxes, TextPage)> {
    let (component, proof_url) = routes.resolve(snapshot)?;
    let mut bound_options;
    let options = if component == options.component {
        options
    } else {
        bound_options = options.clone();
        bound_options.component = component.to_owned();
        &bound_options
    };
    validate_shadow_boundaries(snapshot).ok()?;
    let mut files = FilesRead::default();
    for font in font_files(model) {
        files.remember(context.project_root.join(font));
    }
    let mut converted = model_with_executed_root(
        model,
        component,
        snapshot,
        Some(&context.project_root),
        proof_url,
        context.static_document,
    )
    .ok()?;
    let width = f64::from(context.width);
    let height = f64::from(context.height);
    let missing_fonts = bind_executed_styles(&mut converted, component, snapshot, context);
    // The stylesheets that the page loaded can name others.
    for font in font_files(&converted) {
        files.remember(context.project_root.join(font));
    }
    for font in missing_fonts {
        files.remember(font);
    }
    let fonts = &mut *tools.fonts;
    // Nobody waits for the answer any more. The steps from here on take the most time.
    if context.is_cancelled() {
        return None;
    }
    let ContainerFixedPointExpansion {
        mut expanded,
        layout,
        mut times,
        ..
    } = tools
        .pages
        .containers
        .expand(fonts, &converted, options)
        .ok()?;
    // This snapshot is never published, so its nodes can be annotated in place.
    let before = layout.is_some().then(|| expanded.model.components.clone());
    if !reads["probeTexts"].is_array() {
        let pictures = annotate_intrinsic_dimensions(&mut expanded.model, fonts.path);
        files.add(pictures);
    }
    // Sizes of images that became known change the layout.
    let layout = layout.filter(|_| before.as_ref() == Some(&expanded.model.components));
    let empty_cascade_complete = converted.built_css_cascade.is_none()
        && snapshot["stylesheets"]
            .as_array()
            .is_some_and(Vec::is_empty)
        && !converted
            .diagnostics
            .iter()
            .any(|diag| diag.code.starts_with("runtime-stylesheet-"));
    if context.is_cancelled() {
        return None;
    }
    let shown_scripts = shown_scripts(&expanded.model, component);
    if reads["initialIntersection"] == true {
        reads["initialRem"] = json!(initial_intersection_rem(snapshot, &expanded.model, options));
    }
    let viewport = MeasurementViewport {
        width,
        height,
        root_font_size: options.root_font_size,
        empty_cascade_complete,
    };
    // Without a layout, or with other images in it, the answer needs one of its own.
    let own_layout = layout.is_none() && !reads["probeTexts"].is_array();
    let since = Instant::now();
    let measured = measurement_feedback(
        fonts,
        &mut reads,
        &expanded.model,
        component,
        viewport,
        Some(&expanded.report.built_css_cascade),
        layout,
    );
    if own_layout {
        times.add(Step::Layout, since);
    }
    tools.pages.times.take_in_answer(times);
    let measured = measured.ok()?;
    let page = TextPage {
        model: expanded.model,
        component: component.to_owned(),
        viewport,
    };
    Some((
        SnapshotBoxes {
            boxes: measured.answers,
            shown_scripts,
            files,
        },
        page,
    ))
}

/// A page that a script measures one text after another in. Only the text differs between them.
pub(super) struct TextPage {
    model: SourceModel,
    component: String,
    viewport: MeasurementViewport,
}

impl TextPage {
    /// The page of `snapshot` with the rectangles of the texts it asks for.
    pub(super) fn of(
        snapshot: &Value,
        context: &ProbeContext,
        model: &SourceModel,
        routes: &SnapshotRoutes<'_>,
        tools: &mut AnswerTools<'_, '_>,
        options: &dui_expand::ExpandOptions,
    ) -> Option<(SnapshotBoxes, Self)> {
        let reads = text_reads(snapshot)?;
        let (answers, page) =
            snapshot_feedback(snapshot, reads, context, model, routes, tools, options)?;
        Some((
            SnapshotBoxes {
                boxes: probes(answers.boxes)?,
                ..answers
            },
            page,
        ))
    }

    /// A page in which no text has a size.
    #[cfg(test)]
    pub(super) fn without_sizes(model: SourceModel) -> Self {
        Self {
            model,
            component: String::new(),
            viewport: MeasurementViewport {
                width: 1440.0,
                height: 920.0,
                root_font_size: None,
                empty_cascade_complete: true,
            },
        }
    }

    /// The rectangles of the further texts that `question` asks for. They come from the text
    /// alone and its resolved style, as for the first text: neither uses the cascade report.
    pub(super) fn answer(&self, question: &Value, fonts: &mut FontSession<'_>) -> Option<Value> {
        let measured = measurement_feedback(
            fonts,
            &mut text_reads(question)?,
            &self.model,
            &self.component,
            self.viewport,
            None,
            None,
        );
        probes(measured.ok()?.answers)
    }
}

fn text_reads(question: &Value) -> Option<Value> {
    let path = question["targets"][0].as_str()?;
    let texts = question["probeTexts"].as_array()?;
    let read = json!({"status":"unknown","xpath":path,"api":"getBoundingClientRect"});
    Some(json!({"reads":[read],"probeTexts":texts}))
}

fn probes(mut answers: Value) -> Option<Value> {
    let probes = answers.get_mut("probes")?.take();
    probes.is_object().then_some(probes)
}

/// The font files of the project that the model names.
fn font_files(model: &SourceModel) -> impl Iterator<Item = &str> {
    let faces = model.document_style.iter().flat_map(|style| {
        let pages = style.page_styles.iter().flat_map(|pages| &pages.groups);
        let of_pages = pages.flat_map(|page| &page.font_faces);
        style.font_faces.iter().chain(of_pages)
    });
    let sources = faces.flat_map(|face| &face.sources);
    sources.filter_map(|source| match source {
        sm::FontSource::Asset { path, .. } | sm::FontSource::Unavailable { path, .. } => {
            Some(path.as_str())
        }
        sm::FontSource::Local { .. } | sm::FontSource::External { .. } => None,
    })
}

/// The paths of the scripts that a style of the page displays. The others have no box.
/// Determine visibility before the next action from the stylesheets that were
/// present then. Use the same conversion and container sizing as a live read.
pub(super) fn script_hidden_on_page(
    model: &SourceModel,
    component: &str,
    context: &ProbeContext,
    page: &Value,
    options: &dui_expand::ExpandOptions,
    fonts: &mut FontSession<'_>,
    path: &str,
) -> Option<bool> {
    validate_shadow_boundaries(page).ok()?;
    let mut converted = model_with_executed_root(
        model,
        component,
        page,
        Some(&context.project_root),
        &context.proof_url(),
        context.static_document,
    )
    .ok()?;
    bind_executed_styles(&mut converted, component, page, context);
    if context.is_cancelled() {
        return None;
    }
    let result = SeenContainers::default()
        .expand(fonts, &converted, options)
        .ok()?;
    Some(hidden_scripts(&result.expanded.model, component)?.contains(path))
}

fn shown_scripts(model: &SourceModel, component: &str) -> Option<BTreeSet<String>> {
    script_paths(model, component, false)
}

/// The resolved style of the displayed page decides whether a script's text can be ignored.
pub(super) fn hidden_scripts(model: &SourceModel, component: &str) -> Option<BTreeSet<String>> {
    script_paths(model, component, true)
}

fn script_paths(model: &SourceModel, component: &str, hidden: bool) -> Option<BTreeSet<String>> {
    let page = model.components.iter().find(|page| page.id == component)?;
    let mut paths = BTreeSet::new();
    let mut waiting = vec![&page.root];
    while let Some(node) = waiting.pop() {
        if let sm::Node::Element(element) = node
            && element.tag == "script"
            && hidden
                == matches!(
                    element_style_value(Some(element), sm::StyleProperty::Display),
                    Some(sm::StyleValue::Keyword { value }) if value == "none"
                )
        {
            let path = element.props.get("data-dui-execution-xpath");
            paths.insert(path.and_then(literal_string)?.to_owned());
        }
        waiting.extend(node.children());
    }
    Some(paths)
}

// Only scheduled rectangle paths and verified scroll flows consume this reply. Unrelated
// proven boxes must not exhaust the frame or the cross-round cache.
pub(super) fn rectangle_reply(mut boxes: Value, paths: &BTreeSet<String>) -> Option<Value> {
    let invariance = boxes.as_object_mut()?.remove("_invariance");
    // Match pageScrollExtent before filtering the reply. A viewport-sized
    // root box can have descendants far below its own bottom edge.
    if paths.contains("/html[1]") {
        let extent = boxes
            .as_object()?
            .values()
            .filter(|b| b["hidden"] != true && b["insideScrollport"] != true)
            .filter_map(|b| Some(b["y"].as_f64()? + b["height"].as_f64()?))
            .filter(|end| end.is_finite())
            .fold(0f64, f64::max);
        // An unresolved root has no rectangle, but proven descendants
        // still define the sweep range for this particular snapshot.
        boxes["/html[1]"]["pageExtent"] = json!(extent);
    }
    // A newly mounted sibling may be measured in this same live document.
    // Keep complete rectangles only if they fit alongside all scheduled
    // geometry. Never discard a scheduled box to fit an optional sibling.
    boxes.as_object_mut()?.retain(|path, entry| {
        paths.contains(path)
            || entry["scrollFlow"] == true
            || (entry["sizeOnly"] != true
                && ["x", "y", "width", "height"]
                    .iter()
                    .all(|key| entry[*key].is_number()))
    });
    if !fits_reply(&boxes) {
        for (path, entry) in boxes.as_object_mut()? {
            if !paths.contains(path) && entry["scrollFlow"] != true {
                keep_rectangle_only(entry.as_object_mut()?);
            }
        }
    }
    if !fits_reply(&boxes) {
        boxes
            .as_object_mut()?
            .retain(|path, entry| paths.contains(path) || entry["scrollFlow"] == true);
    }
    if !fits_reply(&boxes) {
        // Additional scroll results cannot displace a scheduled rectangle.
        boxes
            .as_object_mut()?
            .retain(|path, _| paths.contains(path));
        if !fits_reply(&boxes) {
            return None;
        }
    }
    if let Some(invariance) = invariance {
        boxes
            .as_object_mut()?
            .insert("_invariance".to_owned(), invariance);
        if !fits_reply(&boxes) {
            boxes.as_object_mut()?.remove("_invariance");
        }
    }
    Some(boxes)
}

/// Whether the reply is within the limit of the worker's pipe.
fn fits_reply(boxes: &Value) -> bool {
    serde_json::to_vec(boxes).is_ok_and(|bytes| bytes.len() <= 262_144)
}

// A later read may address another element in this exact snapshot.
// Before dropping all optional rectangles, omit their separate metric
// and observer answers. Keep every visibility and transform constraint.
fn keep_rectangle_only(fields: &mut serde_json::Map<String, Value>) {
    for key in [
        "resize",
        "clientWidth",
        "clientHeight",
        "clientLeft",
        "clientTop",
        "offsetWidth",
        "offsetHeight",
        "offsetLeft",
        "offsetTop",
        "scrollWidth",
        "scrollHeight",
    ] {
        fields.remove(key);
    }
    // The worker falls back to the corresponding layout coordinate
    // when a visual coordinate is absent. Never discard a difference.
    for (visual, layout) in [
        ("visualX", "x"),
        ("visualY", "y"),
        ("visualWidth", "width"),
        ("visualHeight", "height"),
    ] {
        if fields.get(visual) == fields.get(layout) {
            fields.remove(visual);
        }
    }
}

// Sibling geometry is optional. On large documents keep observed targets
// rather than losing the complete delivery to the pipe's reply limit.
fn delivery_reply(mut boxes: Value, targets: &BTreeSet<&str>) -> Option<Value> {
    if serde_json::to_vec(&boxes).ok()?.len() > 262_144 {
        boxes
            .as_object_mut()?
            .retain(|path, _| targets.contains(path.as_str()));
        if serde_json::to_vec(&boxes).ok()?.len() > 262_144 {
            return None;
        }
    }
    Some(boxes)
}

pub(super) fn snapshot_boxes(
    snapshot: &Value,
    context: &ProbeContext,
    model: &SourceModel,
    routes: &SnapshotRoutes<'_>,
    tools: &mut AnswerTools<'_, '_>,
    options: &dui_expand::ExpandOptions,
    retry: Option<(&BTreeSet<String>, &mut RectangleTrace)>,
) -> Option<SnapshotBoxes> {
    let paths = snapshot["targets"].as_array()?;
    if (paths.is_empty() && snapshot["rectangle"] != true) || paths.len() > 256 {
        return None;
    }
    let mut reads: Vec<_> = paths
        .iter()
        .filter_map(Value::as_str)
        .map(|path| json!({"status":"unknown","xpath":path,"api":"ResizeObserver"}))
        .collect();
    // The dependent path belongs only to this snapshot. Do not attribute
    // uncertainties on earlier or later snapshots to that call.
    let dependent = snapshot.get("rectanglePath").and_then(Value::as_str);
    // Rectangle frames have no ResizeObserver targets. Trace scheduled
    // reads independently without changing the boxes sent to the worker.
    if let Some((sites, _)) = &retry {
        reads.extend(
            sites
                .iter()
                .map(String::as_str)
                .chain(dependent.filter(|path| !sites.contains(*path)))
                .map(|path| json!({"status":"unknown","xpath":path,"api":"getBoundingClientRect"})),
        );
    }
    let (
        SnapshotBoxes {
            boxes: mut feedback,
            shown_scripts,
            files,
        },
        _,
    ) = snapshot_feedback(
        snapshot,
        json!({"reads":reads,"probeTexts":snapshot.get("probeTexts"), "initialIntersection": snapshot["rectangle"] == true && snapshot["initialIntersection"] == true}),
        context,
        model,
        routes,
        tools,
        options,
    )?;
    if let Some((sites, trace)) = retry {
        trace.observe(&feedback, sites, dependent);
    }
    if snapshot.get("probeTexts").is_some() {
        return Some(SnapshotBoxes {
            boxes: feedback.get_mut("probes").map(Value::take)?,
            shown_scripts,
            files,
        });
    }
    // Callbacks can read the observed element or a sibling synchronously.
    // Return the same proven metrics as ordinary layout, with no style or DOM data.
    let Value::Object(mut boxes) = feedback.get_mut("boxes")?.take() else {
        return None;
    };
    let targets: BTreeSet<_> = paths.iter().filter_map(Value::as_str).collect();
    for (path, entry) in &mut boxes {
        if !targets.contains(path.as_str()) {
            entry.as_object_mut()?.remove("resize");
        }
    }
    let mut boxes = Value::Object(boxes);
    if snapshot["rectangle"] == true {
        if let Some(invariance) = feedback.get_mut("invariance").map(Value::take)
            && !invariance.is_null()
            && let Some(map) = boxes.as_object_mut()
        {
            map.insert("_invariance".to_owned(), invariance);
        }
    } else {
        boxes = delivery_reply(boxes, &targets)?;
    }
    Some(SnapshotBoxes {
        boxes,
        shown_scripts,
        files,
    })
}

/// Run normal cascade and layout on one captured document. Return only
/// boxes for requested occurrences, never the snapshot itself.
pub(super) fn measure_read_time(
    snapshot: &Value,
    request: &Value,
    context: &ProbeContext,
    model: &SourceModel,
    routes: &SnapshotRoutes<'_>,
    tools: &mut AnswerTools<'_, '_>,
    options: &dui_expand::ExpandOptions,
) -> Option<Value> {
    let path = request["xpath"].as_str()?;
    let reads = json!({"reads":[{"status":"unknown","xpath":path,"api":request["api"]}]});
    let (
        SnapshotBoxes {
            boxes: feedback, ..
        },
        _,
    ) = snapshot_feedback(snapshot, reads, context, model, routes, tools, options)?;
    let rect = feedback["boxes"].get(path)?;
    if rect["sizeOnly"] == true || rect["hidden"] == true {
        return None;
    }
    let mut result = request.clone();
    result["box"] = rect.clone();
    if let Some(other) = request["previousXpath"].as_str()
        && let Some(previous) = feedback["boxes"].get(other)
        && previous["sizeOnly"] != true
        && previous["hidden"] != true
    {
        result["previousBox"] = previous.clone();
    }
    result["digest"] = snapshot["digest"].clone();
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::{
        RectangleTrace, SnapshotRoutes, delivery_reply, rectangle_frame_limit, rectangle_reply,
    };
    use dui_core::source_model::{self as sm};
    use serde_json::json;
    use std::collections::BTreeSet;

    #[test]
    fn live_frames_require_exact_proven_navigation() {
        let base = "https://example.test/start";
        let target = "https://example.test/login?from=start";
        let mut routes = SnapshotRoutes {
            request: base,
            source: ("start", base.to_owned()),
            destination: None,
        };
        let after = json!({"settledUrl":target});
        assert_eq!(routes.resolve(&after), None);
        routes.destination = Some((
            target.to_owned(),
            "login",
            "https://example.test/login".to_owned(),
        ));
        assert_eq!(
            routes.resolve(&json!({"settledUrl":base})),
            Some(("start", base))
        );
        assert_eq!(
            routes.resolve(&after),
            Some(("login", "https://example.test/login"))
        );
        for url in [
            "https://example.test/login",
            "https://other.test/login?from=start",
            "https://example.test/login?from=start#next",
            "https://example.test/other",
        ] {
            assert_eq!(routes.resolve(&json!({"settledUrl":url})), None);
        }
        assert_eq!(routes.resolve(&json!({})), None);
        // The same bytes must lose access before either cache is consulted.
        routes.destination = None;
        assert_eq!(routes.resolve(&after), None);
    }

    #[test]
    fn only_an_entirely_compact_retry_gets_extra_frames() {
        assert_eq!(rectangle_frame_limit(true, true, true), 12);
        assert_eq!(rectangle_frame_limit(false, true, true), 6);
        assert_eq!(rectangle_frame_limit(true, true, false), 6);
        assert_eq!(rectangle_frame_limit(true, false, true), 6);
        assert_eq!(rectangle_frame_limit(true, false, false), 6);
    }

    #[test]
    fn observer_sweep_extent_does_not_create_a_root_rectangle() {
        let paths = BTreeSet::from(["/html[1]".to_owned()]);
        let reply = rectangle_reply(
            json!({
                "/known":{"y":900,"height":150},
                "/unknown":{"height":5000,"sizeOnly":true},
                "/hidden":{"hidden":true,"y":4000,"height":10}
            }),
            &paths,
        )
        .expect("sweep evidence");
        assert_eq!(reply, json!({"/html[1]":{"pageExtent":1050.0}}));
    }

    #[test]
    fn observer_sweep_includes_unscheduled_descendants_before_filtering() {
        let boxes = json!({
            "/html[1]":{"y":0,"height":844},
            "/tail":{"y":1000,"height":380},
            "/nested":{"y":2500,"height":900,"insideScrollport":true},
            "/hidden":{"hidden":true,"y":0,"height":3000},
            "/size":{"sizeOnly":true,"height":4000}
        });
        let reply = rectangle_reply(boxes, &BTreeSet::from(["/html[1]".into()])).expect("extent");
        assert_eq!(reply["/html[1]"]["pageExtent"], 1380.0);
        assert!(reply.get("/tail").is_none());
    }

    #[test]
    fn delivery_prefers_requested_targets_only_when_siblings_exhaust_the_reply() {
        let targets = BTreeSet::from(["/target", "/unproven"]);
        let small = json!({"/target":{"resize":{"contentWidth":72}}, "/sibling":{"width":33}});
        assert_eq!(delivery_reply(small.clone(), &targets), Some(small.clone()));
        let mut large = small;
        large["/sibling"]["data"] = json!("x".repeat(262_144));
        assert_eq!(
            delivery_reply(large, &targets),
            Some(json!({"/target":{"resize":{"contentWidth":72}}}))
        );
        assert!(delivery_reply(json!({"/target":"x".repeat(262_144)}), &targets).is_none());
    }

    #[test]
    fn live_reply_keeps_complete_optional_rectangles_within_budget() {
        let paths = BTreeSet::from(["/current".to_owned()]);
        let boxes = json!({
            "/current":{"width":17},
            "/row":{"x":1,"y":2,"width":30,"height":14},
            "/partial":{"width":3,"height":1,"sizeOnly":true},
            "/missing":{"y":5}
        });
        let reply = rectangle_reply(boxes, &paths).expect("reply");
        assert_eq!(reply["/row"]["height"], 14);
        assert_eq!(reply["/current"]["width"], 17);
        assert!(reply.get("/partial").is_none() && reply.get("/missing").is_none());
        let mut large = reply;
        large["/row"]["data"] = json!("x".repeat(262_144));
        assert_eq!(
            rectangle_reply(large, &paths),
            Some(json!({"/current":{"width":17}}))
        );
    }

    #[test]
    fn compact_live_reply_keeps_visual_uncertainty_and_requested_metrics() {
        let paths = BTreeSet::from(["/current".to_owned()]);
        let mut boxes = json!({
            "/current":{"offsetWidth":77},
            "/flow":{"scrollFlow":true,"scrollWidth":88},
            "/fixed":{"x":1,"y":2,"width":30,"height":14,"visualX":1,"visualY":8,
                      "viewportAnchored":true,"visualStatus":"known","offsetTop":2},
            "/uncertain":{"x":1,"y":2,"width":30,"height":14,"visualStatus":"unresolved",
                          "insideScrollport":true,"inline":true,"resize":{"contentWidth":30}},
            "/none":{"x":0,"y":0,"width":0,"height":0,"hidden":true}
        });
        for i in 0..1400 {
            boxes[format!("/row[{i}]")] = json!({
                "x":0,"y":i,"width":30,"height":14,"offsetWidth":30,"offsetHeight":14,
                "clientWidth":30,"clientHeight":14,"clientLeft":0,"clientTop":0,
                "resize":{"contentWidth":30,"contentHeight":14,"borderWidth":30,"borderHeight":14}
            });
        }
        assert!(serde_json::to_vec(&boxes).expect("input").len() > 262_144);
        let reply = rectangle_reply(boxes, &paths).expect("compact reply");
        assert!(serde_json::to_vec(&reply).expect("output").len() <= 262_144);
        assert_eq!(reply["/current"]["offsetWidth"], 77);
        assert_eq!(reply["/flow"]["scrollWidth"], 88);
        assert_eq!(reply["/fixed"]["viewportAnchored"], true);
        assert_eq!(reply["/fixed"]["visualY"], 8);
        assert_eq!(reply["/fixed"]["x"], 1);
        assert!(reply["/fixed"].get("visualX").is_none());
        assert_eq!(reply["/uncertain"]["visualStatus"], "unresolved");
        assert_eq!(reply["/uncertain"]["insideScrollport"], true);
        assert_eq!(reply["/uncertain"]["inline"], true);
        assert_eq!(reply["/none"]["hidden"], true);
        assert!(reply["/uncertain"].get("resize").is_none());
        assert!(reply["/row[1]"].get("offsetWidth").is_none());
    }

    #[test]
    fn live_rectangles_only_charge_scheduled_boxes_against_the_reply_limit() {
        let paths = BTreeSet::from(["/current".to_owned(), "/missing".to_owned()]);
        let oversized = "x".repeat(262_144);
        let boxes = json!({"/current":{"width":0}, "/other":oversized});
        assert_eq!(
            rectangle_reply(boxes, &paths),
            Some(json!({"/current":{"width":0}}))
        );
        let both = json!({"/current":{"width":0}, "/list":{"scrollFlow":true,"scrollHeight":160}});
        assert_eq!(rectangle_reply(both.clone(), &paths), Some(both));
        let overflow = json!({"/current":{"width":0},"/list":{"scrollFlow":true,"data":oversized}});
        assert_eq!(
            rectangle_reply(overflow, &paths),
            Some(json!({"/current":{"width":0}}))
        );
        assert!(rectangle_reply(json!({"/current":oversized}), &paths).is_none());
    }

    #[test]
    fn rectangle_retry_keeps_bounded_property_names_only_at_requested_sites() {
        let mut trace = RectangleTrace::default();
        let rows = json!({"unresolved":[
            {"xpath":"/other","reasons":["unmodeled property width may affect layout"]},
            {"xpath":"/panel","blockersTruncated":true,
             "reasons":["unmodeled property zoom may affect layout"],
             "blockingBoxes":[
                 {"reason":"unmodeled property zoom may affect layout","exampleNodeId":"private"},
                 {"reason":"unmodeled property --private may affect layout"},
                 {"reason":"unmodeled property text-indent may affect layout"},
                 {"reason":"unknown declaration from https://private.example"},
                 {"reason":"width: unproven value"},
                 {"reason":"an ancestor's display is unresolved"}
             ]}
        ]});
        let sites = BTreeSet::from(["/panel".to_owned()]);
        trace.observe(&rows, &sites, None);
        assert_eq!(trace.unresolved, 1);
        assert_eq!(
            trace.issues,
            BTreeSet::from(["display", "unmodeled-style", "unresolved-style", "other"])
        );
        assert_eq!(trace.modeled, BTreeSet::from([sm::StyleProperty::Width]));
        assert!(trace.truncated);
        assert_eq!(
            trace.properties,
            BTreeSet::from(["zoom".to_owned(), "text-indent".to_owned()])
        );
        let mut many = RectangleTrace::default();
        for suffix in b'a'..=b'z' {
            for prefix in ["one-", "two-"] {
                let reason = format!(
                    "unmodeled property {prefix}{} may affect layout",
                    char::from(suffix)
                );
                many.observe(
                    &json!({"unresolved":[{"xpath":"/panel","reasons":[reason]}]}),
                    &sites,
                    None,
                );
            }
        }
        assert_eq!(many.properties.len(), 32);
        assert!(many.truncated);
    }
}
