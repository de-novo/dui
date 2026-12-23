//! Owns the boxes dui layout answers to geometry reads of an execution.

use super::{
    canvas_sizes::collect_canvas_laid_out_sizes,
    container_fixed_point::cascade_decisions,
    measurement_reads::{limit_measurement_evidence, mark_absent_read_paths, unknown_read_target},
    model_queries::{collect_expanded_elements, element_style_value, literal_string},
    visual_rects::collect_visual_rects,
};
use dui_core::source_model::{self as sm, SourceModel};
use dui_layout::{LayoutInput, layout_model_with_inline_containment};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn collect_execution_xpaths(node: &sm::Node, out: &mut std::collections::BTreeMap<String, String>) {
    if let sm::Node::Element(element) = node
        && let Some(xpath) = element
            .props
            .get("data-dui-execution-xpath")
            .and_then(literal_string)
    {
        out.insert(element.id.clone(), xpath.to_owned());
    }
    for child in node.children() {
        collect_execution_xpaths(child, out);
    }
}

// An absolutely positioned, unwrapped text leaf with physical pixel
// insets and no box decorations has a content-sized rectangle. Never use
// its in-flow inline fragment or a later string at the same XPath.
fn probe_rectangles(
    root: &sm::Node,
    path: &str,
    texts: &[Value],
    input: &LayoutInput,
    measurer: &mut impl dui_layout::TextMeasurer,
) -> Option<Value> {
    use sm::StyleProperty as P;
    let mut elements = std::collections::BTreeMap::new();
    collect_expanded_elements(root, &mut elements);
    let at = |key: &str| {
        elements.values().copied().find(|e| {
            e.props
                .get("data-dui-execution-xpath")
                .and_then(literal_string)
                == Some(key)
        })
    };
    let html = at("/html[1]")?;
    let body = at("/html[1]/body[1]")?;
    let element = at(path)?;
    let property = |p| element_style_value(Some(element), p);
    let px = |p| match property(p)? {
        sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        } => Some(*value),
        _ => None,
    };
    if texts.len() > 256 || !matches!(element.children.as_slice(),[sm::Node::Text(_)])
        || !matches!(element.tag.as_str(), "span" | "div" | "p")
        || [html, body, element].iter().any(|e| !crate::layout_reads::text_probe_style_proven(e))
        || matches!(property(P::Display), Some(sm::StyleValue::Keyword { value }) if !matches!(value.as_str(), "block" | "inline" | "inline-block"))
        || !matches!(property(P::Position), Some(sm::StyleValue::Keyword { value }) if value == "absolute")
        || [P::Width,P::Height,P::MinWidth,P::MaxWidth,P::MinHeight,P::MaxHeight,
            P::Right,P::Bottom,P::AspectRatio].into_iter().any(|p| property(p).is_some())
        || [P::BorderTopWidth,P::BorderLeftWidth,P::BorderBottomWidth,P::BorderRightWidth,
            P::PaddingTop,P::PaddingBottom,P::PaddingStart,P::PaddingEnd,P::MarginStart,P::MarginTop]
            .into_iter().any(|p| property(p).is_some() && px(p)!=Some(0.0))
        || matches!(property(P::TextTransform),Some(sm::StyleValue::Keyword{value}) if value != "none")
        || [html,body,element].iter().any(|e| element_style_value(Some(e),P::Transform).is_some()
            || matches!(element_style_value(Some(e),P::Display),Some(sm::StyleValue::Keyword{value}) if value == "none"))
        || [html,body].iter().any(|e| matches!(element_style_value(Some(e),P::Position),Some(sm::StyleValue::Keyword{value}) if value != "static"))
        // This narrow text probe resolves only one absolute text leaf. Zoomed
        // ancestors need the full layout proof, including their effective factor.
        || [html,body,element].iter().any(|e| element_style_value(Some(e),P::Zoom).is_some())
    { return None; }
    let x = px(P::Left)?;
    let y = px(P::Top)?;
    let style = dui_layout::resolved_text_style(&[html, body, element], input, measurer);
    if style.white_space != "pre" {
        return None;
    }
    let mut result = Map::new();
    for text in texts.iter().filter_map(Value::as_str) {
        if text.len() > 512 || text.contains(['\r', '\n', '\t']) {
            continue;
        }
        let size = if text.is_empty() {
            dui_layout::TextMeasure::default()
        } else {
            measurer.measure(text, &style, None)
        };
        result.insert(
            text.to_owned(),
            json!({"x":x,"y":y,"width":size.width,"height":size.height}),
        );
    }
    Some(Value::Object(result))
}

type MeasurementFeedback = (Value, std::collections::BTreeMap<String, (f64, f64, f64)>);

pub(super) struct MeasurementViewport {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) root_font_size: Option<f64>,
    pub(super) empty_cascade_complete: bool,
}

pub(super) fn measurement_feedback(
    fonts: &mut crate::archive_text::FontSession<'_>,
    reads: &mut Value,
    model: &sm::SourceModel,
    component: &str,
    viewport: MeasurementViewport,
    cascade_report: Option<&dui_expand::BuiltCssCascadeReport>,
) -> Result<MeasurementFeedback, String> {
    let MeasurementViewport {
        width,
        height,
        root_font_size,
        empty_cascade_complete,
    } = viewport;
    let input = LayoutInput {
        component: component.to_owned(),
        width,
        height,
        root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let mut measurer = crate::archive_text::ArchiveText::new(model, fonts);
    let root = &model
        .components
        .iter()
        .find(|candidate| candidate.id == component)
        .ok_or_else(|| format!("layout-unavailable: missing component {component}"))?
        .root;
    if let Some(texts) = reads["probeTexts"].as_array() {
        // A text mutation can change selector matching through :empty,
        // including inside :has(). Do not extrapolate across that boundary.
        let depends_on_empty = model.built_css_cascade.as_ref().is_some_and(|cascade| {
            cascade
                .rules
                .iter()
                .any(|rule| rule.selector.to_ascii_lowercase().contains(":empty"))
        });
        let probes = reads["reads"][0]["xpath"]
            .as_str()
            .and_then(|path| probe_rectangles(root, path, texts, &input, &mut measurer));
        let mut probes = probes;
        if depends_on_empty && let Some(probes) = probes.as_mut().and_then(Value::as_object_mut) {
            probes.remove("");
        }
        return Ok((json!({"probes":probes}), Default::default()));
    }
    let execution_time = model
        .executed_document
        .as_ref()
        .and_then(|document| document.time.as_ref());
    let evidence = crate::layout_reads::geometry_evidence(root);
    let index = crate::layout_reads::measurement_elements(
        &evidence,
        model.built_css_cascade.as_ref(),
        cascade_report.map(cascade_decisions).as_ref(),
        execution_time,
    );
    let animation_translations =
        index.transform_animation_elements(model.built_css_cascade.as_ref(), None);
    let initial_translations = reads["initialRem"]
        .as_f64()
        .map(|rem| index.transform_animation_elements(model.built_css_cascade.as_ref(), Some(rem)));
    let (tree, facts) = layout_model_with_inline_containment(
        model,
        &input,
        &mut measurer,
        &index.inline_containment,
    )
    .map_err(|error| format!("layout-unavailable: {error}"))?;
    let mut xpaths = std::collections::BTreeMap::new();
    collect_execution_xpaths(root, &mut xpaths);
    mark_absent_read_paths(reads, &xpaths);
    let mut elements = std::collections::BTreeMap::new();
    collect_expanded_elements(root, &mut elements);
    let mut visuals = std::collections::BTreeMap::new();
    collect_visual_rects(
        &tree.root,
        None,
        false,
        &elements,
        &facts,
        &animation_translations,
        width,
        height,
        root_font_size.unwrap_or(16.0),
        &mut visuals,
    );
    let visuals = visuals
        .into_iter()
        .map(|(id, rect)| {
            (
                id,
                rect.map(|rect| crate::layout_reads::VisualRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                    matrix: rect.matrix.map(|matrix| crate::layout_reads::VisualMatrix {
                        a: matrix.a,
                        b: matrix.b,
                        c: matrix.c,
                        d: matrix.d,
                        e: matrix.e,
                        f: matrix.f,
                    }),
                }),
            )
        })
        .collect();
    let (mut boxes, mut unresolved, invariance) =
        crate::layout_reads::measurement_boxes_with_invariance(
            index,
            &crate::layout_reads::MeasurementInputs {
                tree: &tree,
                facts: &facts,
                visuals: &visuals,
                estimated_advances_only: measurer.estimated_advances_only(),
                cascade: model.built_css_cascade.as_ref(),
                empty_cascade_complete,
                read_targets: &reads["reads"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(unknown_read_target)
                    .collect(),
            },
            |text, node, slack| measurer.proves_wrapped_text(text, node, slack),
        );
    // Compose a second visual matrix only for the exact clock origin.
    // Preserve ordinary boxes for later reads of this same DOM digest.
    if let Some(initial) = initial_translations.filter(|t| t != &animation_translations) {
        let mut sampled = std::collections::BTreeMap::new();
        collect_visual_rects(
            &tree.root,
            None,
            false,
            &elements,
            &facts,
            &initial,
            width,
            height,
            root_font_size.unwrap_or(16.0),
            &mut sampled,
        );
        for (id, rect) in sampled {
            if let Some(rect) = rect
                && let Some(path) = xpaths.get(&id)
                && let Some(entry) = boxes.get_mut(path)
                && entry["visualStatus"] == "unresolved"
                && entry["sizeOnly"] != true
                && [rect.x, rect.y, rect.width, rect.height]
                    .iter()
                    .all(|v| v.is_finite())
            {
                entry["initialVisual"] = json!([rect.x, rect.y, rect.width, rect.height]);
            }
        }
    }
    let mut canvas_sizes = std::collections::BTreeMap::new();
    collect_canvas_laid_out_sizes(&tree.root, &xpaths, &facts, &mut canvas_sizes);
    let size_only = boxes
        .values()
        .filter(|entry| entry["sizeOnly"] == true)
        .count();
    let known = boxes.len() - size_only;
    let unresolved_count = unresolved.len();
    limit_measurement_evidence(&mut unresolved, reads);
    Ok((
        json!({
            "version": 2,
            "viewport": {"width": width, "height": height},
            "boxes": boxes,
            "invariance": invariance,
            "fontAdvances": measurer.report(),
            "unresolved": unresolved,
            "counts": {"known": known, "sizeOnly": size_only, "unresolved": unresolved_count},
        }),
        canvas_sizes,
    ))
}

/// Choose a snapshot, never an answer. An earlier non-finite write can be
/// unrelated to the geometry declaration still blocking the settled layout.
/// Prioritize a direct reference on the same element. The ordinary proof and
/// digest checks below are required even if this scheduling hint matches.
pub(super) fn rectangle_request(
    reads: &Value,
    boxes: &Value,
    model: &SourceModel,
    component: &str,
) -> Option<Value> {
    let writes = reads.pointer("/nonFiniteDimensions/writes")?.as_array()?;
    let selected = if writes.len() > 1 {
        let root = &model.components.iter().find(|c| c.id == component)?.root;
        let mut elements = std::collections::BTreeMap::new();
        collect_expanded_elements(root, &mut elements);
        let mut dependencies = BTreeSet::new();
        for element in elements.values() {
            let Some(path) = element
                .props
                .get("data-dui-execution-xpath")
                .and_then(literal_string)
            else {
                continue;
            };
            for declaration in &element.style {
                let sm::StyleValue::Unresolved { text, .. } = &declaration.value else {
                    continue;
                };
                if !dui_layout::property_affects_geometry(declaration.property)
                    || !(text.contains("NaN") || text.contains("Infinity"))
                {
                    continue;
                }
                for part in declaration.from.text.split("var(").skip(1) {
                    if let Some((key, _)) = part.split_once([',', ')']) {
                        dependencies.insert((path, key.trim()));
                    }
                }
            }
        }
        writes
            .iter()
            .position(|write| {
                let Some(path) = write["snapshotXpath"].as_str() else {
                    return false;
                };
                write["property"]
                    .as_str()
                    .is_some_and(|name| dependencies.contains(&(path, name)))
            })
            .unwrap_or(0)
    } else {
        0
    };
    let write = writes.get(selected)?;
    let index = usize::try_from(write["precedingNonFiniteRead"].as_u64()?)
        .ok()?
        .checked_sub(1)?;
    let rows = reads["reads"].as_array()?;
    let last = rows.get(index)?;
    let target = unknown_read_target(last)?;
    if boxes.get(target).is_some() || write.get("snapshotXpath").is_none() {
        return None;
    }
    let pair = last["api"] == "getClientRects"
        && index > 0
        && rows[index - 1]["api"] == "getBoundingClientRect"
        && rows[index - 1]["xpath"] == last["xpath"]
        && unknown_read_target(&rows[index - 1]) == Some(target);
    let first = index - usize::from(pair);
    let api = rows[first]["api"].as_str()?;
    if !matches!(api, "getBoundingClientRect" | "getClientRects") {
        return None;
    }
    let mut request = json!({"index": first + 1, "api": api, "xpath": last["xpath"], "pair": pair});
    if selected > 0 {
        request["priorWrites"] = Value::Array(writes[..selected].iter().map(|row| json!({
            "property":row["property"], "afterRead":row["afterRead"], "precedingNonFiniteRead":row["precedingNonFiniteRead"]
        })).collect());
    }
    // Two consecutive distinct rectangles can supply one computed dimension.
    // Each coordinate still needs its own proven box at the identical digest.
    if !pair && api == "getBoundingClientRect" && first > 0 {
        let other = &rows[first - 1];
        if other["api"] == api
            && other["xpath"] != last["xpath"]
            && unknown_read_target(other).is_some_and(|path| boxes.get(path).is_none())
        {
            request["previousXpath"] = other["xpath"].clone();
        }
    }
    if selected > 0 {
        // A later settled box can depend on this replay. Do not use it to
        // replace a missing earlier answer and invalidate the sampled state.
        let prefix = &rows[..first - usize::from(request.get("previousXpath").is_some())];
        request["unknownPrefix"] = Value::Array(
            prefix
                .iter()
                .map(|row| {
                    if unknown_read_target(row).is_some()
                        && matches!(
                            row["api"].as_str(),
                            Some("getBoundingClientRect" | "getClientRects")
                        )
                    {
                        json!({"api":row["api"],"xpath":row["xpath"]})
                    } else {
                        Value::Null
                    }
                })
                .collect(),
        );
    }
    Some(request)
}

pub(super) fn feedback_boxes(feedback: &Value) -> Value {
    feedback
        .get("boxes")
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()))
}
