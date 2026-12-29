//! Owns opening the pages inside the frames of an executed page. A frame whose address is a
//! screen of the same app runs like any other page of the app, in the content box of the frame.

use super::super::{
    model_queries::literal_string,
    request::{ExecuteOptions, ExecutionPreparation, PrepareModelRequest, PreparedExpansion},
    routes::{normalize_route_path, route_from_url, screen_for_route},
    selected_state::execution_overlay,
    verification::executed_verification,
};
use super::prepare_page;
use dui_core::source_model::{self as sm, SourceModel};
use dui_layout::{BoxNode, LayoutInput, layout_model};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use url::Url;

/// Every frame costs an execution of its own, so their number is bounded.
const MAX_FRAMES_IN_A_PAGE: usize = 4;
const MAX_DEPTH: usize = 3;
/// Diagnostic code of a frame of the app's own pages that is drawn without its page.
const FRAME_NOT_OPENED: &str = "frame-document-not-opened";

struct Frame {
    id: String,
    location: sm::Location,
    address: Url,
}

struct OpenedPage {
    screen: String,
    model: SourceModel,
}

/// Opens the frames of a prepared page. `above` holds the addresses of the pages around it.
pub(super) fn open_frames(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    preparation: &mut ExecutionPreparation<'_>,
    above: &[Url],
) {
    let Some(mut page) = page_with_frames(preparation) else {
        return;
    };
    let Some(address) = document_address(&page) else {
        return;
    };
    let mut frames = Vec::new();
    for component in &page.components {
        same_origin_frames(&component.root, &address, &mut frames);
    }
    if frames.is_empty() {
        return;
    }
    let boxes = content_boxes(&page, request, preparation);
    let mut around = above.to_vec();
    around.push(address);
    let mut opened = BTreeMap::new();
    let mut evidence = Vec::new();
    for frame in frames {
        // A frame without a box shows nothing, so its page is not needed.
        let Some(&size) = boxes.get(&frame.id) else {
            continue;
        };
        let result = if opened.len() < MAX_FRAMES_IN_A_PAGE {
            open_frame(model, request, preparation, (&frame, size), &around)
        } else {
            Err(format!(
                "frame-limit: more than {MAX_FRAMES_IN_A_PAGE} frames in one page"
            ))
        };
        evidence.push(frame_evidence(&frame, size, &result));
        match result {
            Ok(inner) => {
                page.diagnostics.extend(unverified_inside(&frame, &inner));
                opened.insert(frame.id, inner.model);
            }
            Err(reason) => page.diagnostics.push(not_opened(&frame, &reason)),
        }
    }
    for component in &mut page.components {
        attach(&mut component.root, &mut opened);
    }
    replace_page(preparation, page);
    if let Some(metrics) = preparation.evidence.as_mut().and_then(Value::as_object_mut) {
        metrics.insert("frames".to_owned(), Value::Array(evidence));
    }
}

/// The prepared page, when it has frames at all.
fn page_with_frames(preparation: &ExecutionPreparation<'_>) -> Option<SourceModel> {
    if preparation.failure.is_some() {
        return None;
    }
    match preparation.expanded.as_ref()? {
        PreparedExpansion::Expanded(expanded) => {
            let roots = &expanded.model.components;
            (roots.iter().any(|one| has_frame(&one.root))).then(|| expanded.model.clone())
        }
        PreparedExpansion::Cached { model, .. } => json_has_frame(model.get("components")?)
            .then(|| serde_json::from_value(model.clone()).ok())
            .flatten(),
    }
}

fn replace_page(preparation: &mut ExecutionPreparation<'_>, page: SourceModel) {
    match &mut preparation.expanded {
        Some(PreparedExpansion::Expanded(expanded)) => expanded.model = page,
        Some(PreparedExpansion::Cached { model, .. }) => {
            if let Ok(value) = serde_json::to_value(page) {
                *model = value;
            }
        }
        None => {}
    }
}

fn has_frame(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element) if element.tag == "iframe")
        || node.children().into_iter().any(has_frame)
}

fn json_has_frame(nodes: &Value) -> bool {
    (nodes.as_array().into_iter().flatten()).any(|node| {
        let root = node.get("root").unwrap_or(node);
        root["tag"] == "iframe" || root.get("children").is_some_and(json_has_frame)
    })
}

fn document_address(page: &SourceModel) -> Option<Url> {
    Url::parse(&page.executed_document.as_ref()?.url).ok()
}

/// The frames that show a page of the app itself. A frame of another site is not run, and
/// a sandboxed frame without scripts or without its origin is not the page the app serves.
fn same_origin_frames(node: &sm::Node, page: &Url, frames: &mut Vec<Frame>) {
    if let sm::Node::Element(element) = node
        && element.tag == "iframe"
        && element.embedded_document.is_none()
        && !element.props.contains_key("srcdoc")
        && let Some(source) = element.props.get("src").and_then(literal_string)
        && let Ok(address) = page.join(source.trim())
        && address.origin() == page.origin()
        && address.origin().is_tuple()
        && may_run(element.props.get("sandbox"))
    {
        frames.push(Frame {
            id: element.id.clone(),
            location: element.location.clone(),
            address,
        });
    }
    for child in node.children() {
        same_origin_frames(child, page, frames);
    }
}

fn may_run(sandbox: Option<&sm::Expr>) -> bool {
    let Some(sandbox) = sandbox else {
        return true;
    };
    let allows = literal_string(sandbox).unwrap_or_default();
    let allowed = |token: &str| {
        allows
            .split_ascii_whitespace()
            .any(|one| one.eq_ignore_ascii_case(token))
    };
    allowed("allow-scripts") && allowed("allow-same-origin")
}

/// The content box of every box of the page, by the identifier of its element.
fn content_boxes(
    page: &SourceModel,
    request: &PrepareModelRequest<'_>,
    preparation: &ExecutionPreparation<'_>,
) -> BTreeMap<String, (f64, f64)> {
    let mut boxes = BTreeMap::new();
    let Some(options) = request.expand_options else {
        return boxes;
    };
    let Some((width, height)) = options
        .viewport
        .and_then(|viewport| Some((viewport.width, viewport.height?)))
    else {
        return boxes;
    };
    let mut fonts = crate::archive_text::FontSession::executing(request.model_path);
    fonts.set_runtime_fonts(preparation.runtime_fonts.clone());
    for component in &page.components {
        let input = LayoutInput {
            component: component.id.clone(),
            width,
            height,
            root_font_size: options.root_font_size,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut text = crate::archive_text::ArchiveText::new(page, &mut fonts);
        if let Ok(tree) = layout_model(page, &input, &mut text) {
            collect_boxes(&tree.root, &mut boxes);
        }
    }
    boxes
}

fn collect_boxes(node: &BoxNode, boxes: &mut BTreeMap<String, (f64, f64)>) {
    let (border, padding) = (&node.border, &node.padding);
    let width = node.width - border.left - border.right - padding.left - padding.right;
    let height = node.height - border.top - border.bottom - padding.top - padding.bottom;
    if node.tag.as_deref() == Some("iframe") && width >= 1.0 && height >= 1.0 {
        boxes.insert(node.id.clone(), (width, height));
    }
    for child in &node.children {
        collect_boxes(child, boxes);
    }
}

fn open_frame(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    outer: &mut ExecutionPreparation<'_>,
    (frame, size): (&Frame, (f64, f64)),
    around: &[Url],
) -> Result<OpenedPage, String> {
    let cancelled = (request.options.cancellation.as_ref())
        .is_some_and(|cancellation| cancellation.load(Ordering::SeqCst));
    if cancelled {
        return Err("execution-cancelled".to_owned());
    }
    if names_one_document(request) {
        return Err("frame-input-missing: the selected state names one document".to_owned());
    }
    if frame.address.query().is_some() {
        return Err("frame-route-unresolved: the address has a query".to_owned());
    }
    let route = route_from_url(frame.address.as_str())
        .ok_or("frame-route-unresolved: the address has no path")?;
    let (route, screen) = page_at(model, route)
        .ok_or("frame-route-unresolved: no screen of the app has this address")?;
    let address = frame
        .address
        .join(&route)
        .map_err(|error| error.to_string())?;
    may_nest(&address, around)?;
    let page = request
        .expand_options
        .ok_or("frame-input-missing: the page is not expanded")?;
    let expand_options = options_inside(page, &screen.component, size);
    let options = ExecuteOptions {
        base_url: (request.options.base_url.as_ref()).map(|_| String::from(address)),
        route: Some(route),
        exploration_boxes: None,
        report_path: None,
        // An empty frame is a part of the picture around it.
        needs_picture: false,
        ..request.options.clone()
    };
    let inner = prepare_page(
        model,
        &PrepareModelRequest {
            component: &screen.component,
            width: Some(size.0),
            height: Some(size.1),
            options: &options,
            expand_options: Some(&expand_options),
            ..*request
        },
        around,
    )
    .map_err(|(_, error)| {
        let reason = error["reason"].as_str().or(error["message"].as_str());
        reason.unwrap_or("execution-failed").to_owned()
    })?;
    if let Some(reason) = inner.failure {
        return Err(reason);
    }
    let inside = match inner.expanded {
        Some(PreparedExpansion::Expanded(expanded)) => expanded.model,
        Some(PreparedExpansion::Cached { model, .. }) => {
            serde_json::from_value(model).map_err(|error| format!("invalid-output: {error}"))?
        }
        None => return Err("invalid-output: the page was not expanded".to_owned()),
    };
    outer.dependencies.extend(inner.dependencies);
    outer.runtime_fonts.extend(inner.runtime_fonts);
    Ok(OpenedPage {
        screen: screen.id.clone(),
        model: inside,
    })
}

/// The screen of an address and its route. A file server gives the page of a folder under the
/// name of its file too.
fn page_at(model: &SourceModel, route: String) -> Option<(String, &sm::Screen)> {
    if let Some(screen) = screen_for_route(model, &route) {
        return Some((route, screen));
    }
    let folder = normalize_route_path(route.strip_suffix("index.html")?);
    let screen = screen_for_route(model, &folder)?;
    Some((folder, screen))
}

/// A page may show itself once, as Chrome allows, and frames do not nest without an end.
fn may_nest(address: &Url, around: &[Url]) -> Result<(), String> {
    let without_fragment = |url: &Url| {
        let mut url = url.clone();
        url.set_fragment(None);
        url
    };
    let own = without_fragment(address);
    if around.len() > MAX_DEPTH {
        return Err(format!("frame-limit: more than {MAX_DEPTH} frames deep"));
    }
    let same = around.iter().filter(|url| without_fragment(url) == own);
    if same.count() > 1 {
        return Err("frame-limit: the page is already around this frame twice".to_owned());
    }
    Ok(())
}

/// Whether the caller or the selected state opens one named document whatever the route is.
fn names_one_document(request: &PrepareModelRequest<'_>) -> bool {
    let (_, _, execution) = execution_overlay(request.inputs, request.state);
    request.options.exploration.is_some()
        || request.options.html.is_some()
        || request.options.module.is_some()
        || (["url", "html", "module"].iter()).any(|field| execution.contains_key(*field))
}

fn options_inside(
    page: &dui_expand::ExpandOptions,
    component: &str,
    (width, height): (f64, f64),
) -> dui_expand::ExpandOptions {
    // The values of the slots belong to the page around the frame.
    let mut values = dui_expand::InputValues::default();
    values.environment = page.values.environment.clone();
    dui_expand::ExpandOptions {
        component: component.to_owned(),
        values,
        viewport: page.viewport.map(|viewport| dui_expand::Viewport {
            width,
            height: Some(height),
            ..viewport
        }),
        proven_container_inline_sizes: BTreeMap::new(),
        ..page.clone()
    }
}

fn attach(node: &mut sm::Node, opened: &mut BTreeMap<String, SourceModel>) {
    if let sm::Node::Element(element) = node
        && let Some(inside) = opened.remove(&element.id)
    {
        element.embedded_document = Some(Box::new(inside));
    }
    for child in node.children_mut() {
        attach(child, opened);
    }
}

fn frame_evidence(
    frame: &Frame,
    (width, height): (f64, f64),
    result: &Result<OpenedPage, String>,
) -> Value {
    let mut entry = json!({"path": frame.address.path(), "width": width, "height": height});
    match result {
        Ok(inner) => {
            entry["status"] = json!("executed");
            entry["screen"] = json!(inner.screen);
        }
        Err(reason) => {
            entry["status"] = json!("not-opened");
            entry["reason"] = json!(reason);
        }
    }
    entry
}

/// Only the category of the reason is told: a model may be published, and the rest of the
/// reason can name files of this machine.
fn not_opened(frame: &Frame, reason: &str) -> sm::Diagnostic {
    let category = reason.split(':').next().unwrap_or(reason);
    sm::Diagnostic {
        code: FRAME_NOT_OPENED.to_owned(),
        message: format!(
            "the page {} inside a frame is not drawn ({category})",
            frame.address.path()
        ),
        location: Some(frame.location.clone()),
    }
}

/// What the page inside shows is part of this screen, so its doubt is the doubt of the screen.
fn unverified_inside(frame: &Frame, inner: &OpenedPage) -> Option<sm::Diagnostic> {
    let found = executed_verification(&json!({"diagnostics": inner.model.diagnostics}))?;
    Some(sm::Diagnostic {
        code: found["reason"].as_str()?.to_owned(),
        message: format!(
            "In the frame {}: {}",
            frame.address.path(),
            found["detail"].as_str().unwrap_or_default()
        ),
        location: Some(frame.location.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::{may_nest, may_run};
    use dui_core::source_model::Expr;
    use serde_json::json;
    use url::Url;

    fn url(text: &str) -> Url {
        Url::parse(text).expect("address")
    }

    #[test]
    fn a_page_shows_itself_once() {
        let own = url("https://dui.local/a#top");
        let same = url("https://dui.local/a");
        assert!(may_nest(&own, std::slice::from_ref(&same)).is_ok());
        assert!(may_nest(&own, &[same.clone(), same]).is_err());
    }

    #[test]
    fn frames_do_not_nest_without_an_end() {
        let around: Vec<_> = (0..4)
            .map(|n| url(&format!("https://dui.local/{n}")))
            .collect();
        assert!(may_nest(&url("https://dui.local/x"), &around[..3]).is_ok());
        assert!(may_nest(&url("https://dui.local/x"), &around).is_err());
    }

    #[test]
    fn a_sandbox_needs_scripts_and_the_origin() {
        let sandbox = |text: &str| Expr::Literal { value: json!(text) };
        assert!(may_run(None));
        assert!(may_run(Some(&sandbox("allow-scripts Allow-Same-Origin"))));
        assert!(!may_run(Some(&sandbox("allow-scripts"))));
        assert!(!may_run(Some(&sandbox(""))));
    }
}
