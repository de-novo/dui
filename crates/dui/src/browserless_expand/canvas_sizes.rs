//! Owns the laid out size of canvases whose drawing size layout decides.

use super::model_queries::literal_string;
use dui_core::source_model::{self as sm};
use dui_layout::{BoxNode, LayoutFacts};
use serde_json::{Value, json};

fn finite_box(node: &BoxNode) -> bool {
    [node.x, node.y, node.width, node.height]
        .iter()
        .all(|value| value.is_finite())
}

fn has_unresolved_canvas_size(unresolved: &[String]) -> bool {
    unresolved.iter().any(|entry| {
        entry.starts_with("width:")
            || entry.starts_with("height:")
            || entry.starts_with("minWidth:")
            || entry.starts_with("maxWidth:")
            || entry.starts_with("minHeight:")
            || entry.starts_with("maxHeight:")
    })
}

pub(super) fn collect_canvas_laid_out_sizes(
    node: &BoxNode,
    xpaths: &std::collections::BTreeMap<String, String>,
    facts: &LayoutFacts,
    out: &mut std::collections::BTreeMap<String, (f64, f64, f64)>,
) {
    if node.tag.as_deref() == Some("canvas")
        && let Some(xpath) = xpaths.get(&node.id)
        && finite_box(node)
        && !has_unresolved_canvas_size(&node.unresolved)
    {
        let zoom = facts
            .get(&node.id)
            .and_then(|fact| fact.effective_zoom)
            .filter(|zoom| zoom.is_finite() && *zoom > 0.0)
            .unwrap_or(1.0);
        out.entry(xpath.clone())
            .or_insert((node.width, node.height, zoom));
    }
    for child in &node.children {
        collect_canvas_laid_out_sizes(child, xpaths, facts, out);
    }
}

fn format_canvas_dimension(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded.fract()).abs() < 1e-6 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

fn stamp_canvas_laid_out_size_on_node(
    node: &mut sm::Node,
    sizes: &std::collections::BTreeMap<String, (f64, f64, f64)>,
) {
    if let sm::Node::Element(element) = node
        && element.tag == "canvas"
        && let Some(xpath) = element
            .props
            .get("data-dui-execution-xpath")
            .and_then(literal_string)
        && let Some((width, height, zoom)) = sizes.get(xpath)
    {
        // The execution report records the scaled layout box. These attributes feed a
        // CSS length back to a renderer that also applies native zoom, so convert them
        // to the unscaled coordinate space (CSS Viewport 1 §zoom).
        element.props.insert(
            "data-dui-canvas-width".to_owned(),
            sm::Expr::Literal {
                value: Value::String(format_canvas_dimension(*width / *zoom)),
            },
        );
        element.props.insert(
            "data-dui-canvas-height".to_owned(),
            sm::Expr::Literal {
                value: Value::String(format_canvas_dimension(*height / *zoom)),
            },
        );
    }
    for child in node.children_mut() {
        stamp_canvas_laid_out_size_on_node(child, sizes);
    }
}

pub(super) fn attach_canvas_layout_evidence(
    execution_output: &mut Value,
    expanded: Option<&mut dui_expand::ExpandedModel>,
    canvas_sizes: &std::collections::BTreeMap<String, (f64, f64, f64)>,
) {
    let mut diagnostics = Vec::new();
    let mut contexts = std::collections::BTreeSet::new();
    if let Some(canvases) = execution_output
        .get_mut("canvases")
        .and_then(Value::as_array_mut)
    {
        for canvas in canvases {
            let Some(object) = canvas.as_object_mut() else {
                continue;
            };
            let xpath = object
                .get("xpath")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let kind = object
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("html-canvas")
                .to_owned();
            let reason = object
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("canvas drawing not rasterized")
                .to_owned();
            let unsupported = object
                .get("unsupportedContextRequests")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default();
            let size_label = if let Some(xpath_text) = xpath.as_deref() {
                if let Some((width, height, _)) = canvas_sizes.get(xpath_text) {
                    // Detached capability probes and a successful 2D fallback do not
                    // establish a missing drawing on the page.
                    if *width > 0.0
                        && *height > 0.0
                        && object.get("connected") == Some(&Value::Bool(true))
                        && object.get("contextType") == Some(&Value::Null)
                        && let Some(requests) = object
                            .get("unsupportedContextRequests")
                            .and_then(Value::as_array)
                    {
                        for request in requests.iter().filter_map(Value::as_str) {
                            if matches!(request, "webgl" | "webgl2" | "bitmaprenderer" | "webgpu") {
                                contexts
                                    .insert(format!("HTMLCanvasElement.getContext('{request}')"));
                            }
                        }
                    }
                    object.insert(
                        "laidOutSize".to_owned(),
                        json!({"width": *width, "height": *height}),
                    );
                    format!(
                        "at {xpath_text} ({}x{})",
                        format_canvas_dimension(*width),
                        format_canvas_dimension(*height)
                    )
                } else {
                    object.insert("laidOutSize".to_owned(), Value::Null);
                    format!("at {xpath_text} (laid-out size unresolved)")
                }
            } else {
                let width = object
                    .get("intrinsicSize")
                    .and_then(|size| size.get("width"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let height = object
                    .get("intrinsicSize")
                    .and_then(|size| size.get("height"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                format!("for {kind} ({width}x{height})")
            };
            if object.get("status").and_then(Value::as_str) == Some("recorded") {
                diagnostics.push(sm::Diagnostic {
                    code: "recorded-canvas".to_owned(),
                    message: format!("Approximate Canvas 2D frame {size_label}"),
                    location: None,
                });
                continue;
            }
            let mut message = format!("unrenderable ({reason}) {size_label}");
            if let Some(blocker) = object.get("frameUnavailable").and_then(Value::as_str) {
                message.push_str(&format!("; frame unavailable: {blocker}"));
            }
            if !unsupported.is_empty() {
                message.push_str(&format!("; unsupported context requests: {unsupported}"));
            }
            diagnostics.push(sm::Diagnostic {
                code: "unrenderable-canvas".to_owned(),
                message,
                location: None,
            });
        }
    }
    if let Some(expanded) = expanded {
        if !canvas_sizes.is_empty() {
            for component in &mut expanded.model.components {
                stamp_canvas_laid_out_size_on_node(&mut component.root, canvas_sizes);
            }
        }
        diagnostics.extend(contexts.into_iter().map(|name| sm::Diagnostic {
            code: sm::UNSUPPORTED_BROWSER_API.to_owned(),
            message: format!("Not supported here: {name}"),
            location: None,
        }));
        expanded.model.diagnostics.extend(diagnostics);
    }
}
