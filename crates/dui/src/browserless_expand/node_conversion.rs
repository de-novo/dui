//! Owns turning one executed DOM node into a source-model node.

use super::evidence_props::{
    EXECUTED_ASSET_PREFIX_PROP, EXECUTED_IMAGE_PATH_PROP, RUNTIME_INLINE_STYLE_PROP,
    insert_control_state_props, insert_popover_state_props, insert_scroll_state_props, literal,
    reserved_popover_prop, reserved_scroll_prop,
};
use serde_json::{Map, Number, Value, json};
use std::path::Path;

fn inline_style(style: &str) -> Option<Value> {
    let mut properties = Map::new();
    for part in dui_css::split_declarations(style) {
        let Some((key, value)) = part.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let Some(key) = dui_css::supports::declaration_property_name(key) else {
            continue;
        };
        let value = value.trim();
        if key.is_empty() || value.is_empty() {
            continue;
        }
        properties.insert(key, literal(Value::String(value.to_owned())));
    }
    (!properties.is_empty()).then(|| json!({"kind":"object","properties":properties}))
}

pub(super) fn relative_source_file(file: &str, project: Option<&Path>) -> String {
    let path = Path::new(file);
    if let Some(project) = project
        && let Ok(relative) = path.strip_prefix(project)
    {
        return relative.to_string_lossy().replace('\\', "/");
    }
    file.to_owned()
}

fn location_for(
    provenance: Option<&Map<String, Value>>,
    project: Option<&Path>,
    model_files: &std::collections::BTreeSet<&str>,
) -> Value {
    if let Some(original) = provenance
        .and_then(|value| value.get("original"))
        .and_then(Value::as_object)
        && let (Some(file), Some(line), Some(column)) = (
            original.get("file").and_then(Value::as_str),
            original.get("line").and_then(Value::as_u64),
            original.get("column").and_then(Value::as_u64),
        )
    {
        let candidate = relative_source_file(file, project);
        if model_files.contains(candidate.as_str()) {
            return json!({
                "file": candidate,
                "line": line,
                "column": column,
                "start": 0,
                "end": 0,
            });
        }
    }
    json!({"file":"browserless-dom.json","line":1,"column":1,"start":0,"end":0})
}

fn rewrite_url_value(value: &str, base_url: &str) -> String {
    let Ok(base) = url::Url::parse(base_url) else {
        return value.to_owned();
    };
    if let Ok(parsed) = url::Url::parse(value)
        && parsed.origin() == base.origin()
    {
        return parsed.path().to_owned();
    }
    value.to_owned()
}

fn same_origin_path(value: &str, base_url: &str) -> Option<String> {
    let base = url::Url::parse(base_url).ok()?;
    let parsed = url::Url::parse(value).ok()?;
    (parsed.origin() == base.origin()).then(|| parsed.path().to_owned())
}

pub(super) fn convert_node(
    node: &Value,
    next_id: &mut u64,
    project: Option<&Path>,
    base_url: &str,
    images: &std::collections::BTreeMap<String, Value>,
    canvases: &std::collections::BTreeMap<String, Value>,
    model_files: &std::collections::BTreeSet<&str>,
) -> Option<Value> {
    match node.get("kind").and_then(Value::as_str) {
        Some("text") => {
            let text = node
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if text.is_empty() {
                return None;
            }
            *next_id += 1;
            Some(json!({
                "kind":"text",
                "id":format!("runtime-dom@{next_id}"),
                "parts":[literal(Value::String(text.to_owned()))],
                "location":location_for(None, project, model_files),
            }))
        }
        Some("element") => {
            *next_id += 1;
            // Reserve the parent ID before converting its descendants.
            let element_id = *next_id;
            let provenance = node.get("provenance").and_then(Value::as_object);
            let mut props = Map::new();
            if let Some(xpath) = node.get("xpath").and_then(Value::as_str) {
                props.insert(
                    "data-dui-execution-xpath".into(),
                    literal(Value::String(xpath.to_owned())),
                );
                if node.get("tag").and_then(Value::as_str) == Some("img")
                    && let Some(image) = images.get(xpath).and_then(Value::as_object)
                {
                    if let Some(status) = image.get("status").and_then(Value::as_str) {
                        props.insert(
                            "data-dui-image-status".into(),
                            literal(Value::String(status.to_owned())),
                        );
                    }
                    if let Some(intersection) = image.get("intersection").and_then(Value::as_str)
                        && intersection != "not-applicable"
                    {
                        props.insert(
                            "data-dui-lazy-intersection".into(),
                            literal(Value::String(intersection.to_owned())),
                        );
                    }
                    if image.get("status").and_then(Value::as_str) == Some("loaded") {
                        for (source, prop) in [
                            ("naturalWidth", "intrinsicWidth"),
                            ("naturalHeight", "intrinsicHeight"),
                            // Only an image that is not stored upright states it.
                            ("orientation", "intrinsicOrientation"),
                        ] {
                            if let Some(value) = image.get(source).and_then(Value::as_f64)
                                && value > 0.0
                            {
                                props.insert(
                                    prop.into(),
                                    literal(Value::Number(
                                        if value.fract() == 0.0 && value <= u64::MAX as f64 {
                                            Number::from(value as u64)
                                        } else {
                                            Number::from_f64(value)
                                                .expect("positive finite image dimension")
                                        },
                                    )),
                                );
                            }
                        }
                    }
                    if let Some(reason) = image.get("reason").and_then(Value::as_str) {
                        props.insert(
                            "data-dui-image-reason".into(),
                            literal(Value::String(reason.to_owned())),
                        );
                    }
                    // The executor resolved and loaded this URL against the document base;
                    // a same-origin one is a path into the served build output.
                    let served_path = if let Some(prefix) = image.get("assetPrefix") {
                        props.insert(EXECUTED_ASSET_PREFIX_PROP.into(), literal(prefix.clone()));
                        // Only an actual local-file load can establish a materializable path.
                        image
                            .get("servedPath")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    } else {
                        image
                            .get("url")
                            .and_then(Value::as_str)
                            .and_then(|url| same_origin_path(url, base_url))
                    };
                    if let Some(path) = served_path {
                        props.insert(
                            EXECUTED_IMAGE_PATH_PROP.into(),
                            literal(Value::String(path)),
                        );
                    }
                }
                if node.get("tag").and_then(Value::as_str) == Some("canvas") {
                    let canvas = canvases.get(xpath).and_then(Value::as_object);
                    let status = canvas
                        .and_then(|entry| entry.get("status"))
                        .and_then(Value::as_str)
                        .unwrap_or("unrenderable");
                    let reason = canvas
                        .and_then(|entry| entry.get("reason"))
                        .and_then(Value::as_str)
                        .unwrap_or("canvas drawing not rasterized");
                    props.insert(
                        "data-dui-canvas-status".into(),
                        literal(Value::String(status.to_owned())),
                    );
                    if status == "recorded"
                        && let Some(frame) = canvas.and_then(|entry| entry.get("frame"))
                    {
                        props.insert("data-dui-canvas-frame".into(), literal(frame.clone()));
                    } else {
                        props.insert(
                            "data-dui-canvas-reason".into(),
                            literal(Value::String(reason.to_owned())),
                        );
                    }
                    if let Some(context_type) = canvas
                        .and_then(|entry| entry.get("contextType"))
                        .and_then(Value::as_str)
                    {
                        props.insert(
                            "data-dui-canvas-context".into(),
                            literal(Value::String(context_type.to_owned())),
                        );
                    }
                    if let Some(frame_unavailable) = canvas
                        .and_then(|entry| entry.get("frameUnavailable"))
                        .and_then(Value::as_str)
                    {
                        props.insert(
                            "data-dui-canvas-frame-unavailable".into(),
                            literal(Value::String(frame_unavailable.to_owned())),
                        );
                    }
                    if let Some(total_calls) = canvas
                        .and_then(|entry| entry.get("calls"))
                        .and_then(|calls| calls.get("total"))
                        .and_then(Value::as_u64)
                        && total_calls > 0
                    {
                        props.insert(
                            "data-dui-canvas-calls".into(),
                            literal(Value::String(total_calls.to_string())),
                        );
                    }
                    if let Some(unsupported) = canvas
                        .and_then(|entry| entry.get("unsupportedContextRequests"))
                        .and_then(Value::as_array)
                    {
                        let joined = unsupported
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(",");
                        if !joined.is_empty() {
                            props.insert(
                                "data-dui-canvas-unsupported-contexts".into(),
                                literal(Value::String(joined)),
                            );
                        }
                    }
                }
            }
            if node.get("timeDependent").and_then(Value::as_bool) == Some(true) {
                props.insert(
                    "data-dui-time-dependent".into(),
                    literal(Value::String("timer".to_owned())),
                );
            }
            if let Some(measurement) = node.get("measurement").and_then(Value::as_object)
                && measurement.get("status").and_then(Value::as_str) == Some("unresolved")
            {
                props.insert(
                    "data-dui-measurement".into(),
                    literal(Value::String("unresolved".to_owned())),
                );
                if let Some(reads) = measurement.get("reads").and_then(Value::as_array) {
                    let reads = reads
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(",");
                    props.insert(
                        "data-dui-measurement-reads".into(),
                        literal(Value::String(reads)),
                    );
                }
            }
            let mut has_popover_attribute = false;
            if let Some(attributes) = node.get("attributes").and_then(Value::as_object) {
                for (name, value) in attributes {
                    if name.eq_ignore_ascii_case("popover") {
                        has_popover_attribute = true;
                    }
                    if name == "style"
                        || name.eq_ignore_ascii_case("data-dui-execution-xpath")
                        || name.eq_ignore_ascii_case(RUNTIME_INLINE_STYLE_PROP)
                        || reserved_scroll_prop(name)
                        || reserved_popover_prop(name)
                        || (node.get("tag").and_then(Value::as_str) == Some("canvas")
                            && name.starts_with("data-dui-canvas-"))
                    {
                        continue;
                    }
                    let value = value.as_str().unwrap_or_default();
                    let value = if matches!(name.as_str(), "src" | "href" | "action" | "poster") {
                        rewrite_url_value(value, base_url)
                    } else {
                        value.to_owned()
                    };
                    props.insert(name.clone(), literal(Value::String(value)));
                }
                if let Some(raw_style) = attributes.get("style").and_then(Value::as_str) {
                    props.insert(
                        RUNTIME_INLINE_STYLE_PROP.into(),
                        literal(Value::String(raw_style.to_owned())),
                    );
                    if let Some(style) = inline_style(raw_style) {
                        props.insert("style".into(), style);
                    }
                }
            }
            if let Some(control) = node.get("control").and_then(Value::as_object) {
                insert_control_state_props(&mut props, control);
            }
            insert_popover_state_props(&mut props, node.get("popover"), has_popover_attribute);
            if let Some(scroll) = node.get("scroll").and_then(Value::as_object) {
                insert_scroll_state_props(&mut props, scroll);
            }
            let label = provenance
                .and_then(|value| value.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("unmapped-runtime");
            let confidence = provenance
                .and_then(|value| value.get("confidence"))
                .and_then(Value::as_str)
                .unwrap_or("none");
            props.insert(
                "data-dui-provenance".into(),
                literal(Value::String(label.to_owned())),
            );
            props.insert(
                "data-dui-provenance-confidence".into(),
                literal(Value::String(confidence.to_owned())),
            );
            let source = provenance
                .and_then(|value| value.get("original"))
                .or_else(|| provenance.and_then(|value| value.get("generated")))
                .and_then(Value::as_object)
                .and_then(|value| {
                    match (
                        value.get("file").and_then(Value::as_str),
                        value.get("line").and_then(Value::as_u64),
                        value.get("column").and_then(Value::as_u64),
                    ) {
                        (Some(file), Some(line), Some(column)) => Some(format!(
                            "{}:{line}:{column}",
                            relative_source_file(file, project)
                        )),
                        _ => None,
                    }
                });
            if let Some(source) = source {
                props.insert(
                    "data-dui-provenance-source".into(),
                    literal(Value::String(source)),
                );
            }
            let children = node
                .get("children")
                .and_then(Value::as_array)
                .map(|children| {
                    children
                        .iter()
                        .filter_map(|child| {
                            convert_node(
                                child,
                                next_id,
                                project,
                                base_url,
                                images,
                                canvases,
                                model_files,
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            Some(json!({
                "kind":"element",
                "id":format!("runtime-dom@{element_id}"),
                "tag":node.get("tag").and_then(Value::as_str).unwrap_or("div"),
                "props":props,
                "propSources":json!([]),
                "classEvidence":json!(null),
                "children":children,
                "location":location_for(provenance, project, model_files),
            }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{convert_node, inline_style, location_for, rewrite_url_value};
    use crate::browserless_expand::{
        evidence_props::{POPOVER_OPEN_PROP, SCROLL_STATE_PROPS, literal, reserved_scroll_prop},
        static_evidence::copy_static_document_evidence,
    };
    use serde_json::{Value, json};
    use std::path::Path;

    #[test]
    fn runtime_tree_ids_are_unique_in_preorder_including_text_and_siblings() {
        let tree = json!({"kind":"element","tag":"main","children":[
            {"kind":"element","tag":"div","children":[
                {"kind":"text","value":"Title"},
                {"kind":"element","tag":"span","children":[{"kind":"text","value":"Inner"}]}]},
            {"kind":"element","tag":"aside","children":[{"kind":"text","value":"End"}]}
        ]});
        let convert = || {
            convert_node(
                &tree,
                &mut 0,
                None,
                "https://dui.local/",
                &Default::default(),
                &Default::default(),
                &Default::default(),
            )
            .expect("tree")
        };
        let root = convert();
        assert_eq!(root, convert());
        let mut stack = vec![&root];
        let mut ids = vec![];
        while let Some(node) = stack.pop() {
            ids.push(node["id"].as_str().expect("id").to_owned());
            if let Some(children) = node["children"].as_array() {
                stack.extend(children.iter().rev());
            }
        }
        assert_eq!(
            ids,
            (1..=7)
                .map(|id| format!("runtime-dom@{id}"))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn popover_open_requires_boolean_worker_evidence() {
        let convert = |popover: Value| {
            let node = json!({
                "kind":"element", "tag":"div", "xpath":"/div[1]", "popover":popover,
                "attributes":{
                    "popover":"",
                    "data-dui-popover-open":"spoofed",
                    "DATA-DUI-POPOVER-OPEN":"also-spoofed",
                    "data-user-note":"kept"
                }
            });
            let mut next_id = 0;
            convert_node(
                &node,
                &mut next_id,
                None,
                "https://dui.local/",
                &Default::default(),
                &Default::default(),
                &Default::default(),
            )
            .expect("converted element")["props"]
                .as_object()
                .expect("props")
                .clone()
        };
        for (open, expected) in [(true, "true"), (false, "false")] {
            let props = convert(json!({"open":open}));
            assert_eq!(
                props[POPOVER_OPEN_PROP],
                literal(Value::String(expected.into()))
            );
            assert_eq!(props["data-user-note"], literal(json!("kept")));
            assert!(!props.contains_key("DATA-DUI-POPOVER-OPEN"));
        }
        for invalid in [
            Value::Null,
            json!({}),
            json!({"open":null}),
            json!({"open":"true"}),
            json!({"open":1}),
        ] {
            let props = convert(invalid);
            assert_eq!(
                props[POPOVER_OPEN_PROP],
                literal(Value::String("unknown".into()))
            );
            assert!(!props.contains_key("DATA-DUI-POPOVER-OPEN"));
            assert_eq!(props["data-user-note"], literal(json!("kept")));
        }
        let missing_evidence = json!({
            "kind":"element", "tag":"div", "xpath":"/div[1]",
            "attributes":{"popover":""}
        });
        let mut next_id = 0;
        let props = convert_node(
            &missing_evidence,
            &mut next_id,
            None,
            "https://dui.local/",
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .expect("converted element")["props"]
            .as_object()
            .expect("props")
            .clone();
        assert_eq!(
            props[POPOVER_OPEN_PROP],
            literal(Value::String("unknown".into()))
        );
    }

    #[test]
    fn scroll_props_require_complete_bounded_worker_evidence() {
        let convert = |scroll: Value| {
            let node = json!({
                "kind":"element", "tag":"div", "xpath":"/div[1]", "scroll":scroll,
                "attributes":{
                    "data-dui-scroll-left":"90", "DATA-DUI-SCROLL-TOP":"91",
                    "data-dui-scroll-max-left":"92", "data-dui-scroll-max-top":"93",
                    "data-user-note":"kept"
                }
            });
            let mut next_id = 0;
            let mut element = convert_node(
                &node,
                &mut next_id,
                None,
                "https://dui.local/",
                &Default::default(),
                &Default::default(),
                &Default::default(),
            )
            .expect("converted element");
            let original = json!({"tag":"div","props":{
                "data-user-note":literal(json!("kept")),
                "DATA-DUI-SCROLL-TOP":literal(json!("99"))
            }});
            copy_static_document_evidence(
                &mut element,
                &[("/div[1]".into(), &original)].into(),
                &[("/div[1]", "/div[1]")].into(),
                true,
            );
            let props = element["props"].as_object().expect("props");
            assert_eq!(props["data-user-note"], literal(json!("kept")));
            assert!(!props.contains_key("DATA-DUI-SCROLL-TOP"));
            props.clone()
        };
        let valid = json!({"left":0,"top":1.5,"maxLeft":0,"maxTop":2});
        let props = convert(valid);
        for ((_, key), value) in SCROLL_STATE_PROPS.into_iter().zip(["0", "1.5", "0", "2"]) {
            assert_eq!(props[key], literal(json!(value)));
        }
        for invalid in [
            Value::Null,
            json!({"left":1,"top":2,"maxLeft":1}),
            json!({"left":0,"top":0,"maxLeft":1,"maxTop":2}),
            json!({"left":0,"top":1,"maxLeft":-1,"maxTop":2}),
            json!({"left":-1,"top":1,"maxLeft":1,"maxTop":2}),
            json!({"left":1,"top":1,"maxLeft":0,"maxTop":2}),
            json!({"left":0,"top":3,"maxLeft":0,"maxTop":2}),
            json!({"left":0,"top":"1","maxLeft":0,"maxTop":2}),
        ] {
            assert!(
                !convert(invalid)
                    .keys()
                    .any(|name| reserved_scroll_prop(name))
            );
        }
    }

    #[test]
    fn inline_style_uses_css_declarations_without_reinterpreting_units() {
        let style = inline_style(
            "margin-top: 12px; background-image: url('data:image/svg+xml;a;b'); opacity: 0.5; width: 12",
        )
        .expect("inline style object");
        let properties = style["properties"].as_object().expect("properties");
        assert_eq!(properties["margin-top"]["value"], json!("12px"));
        assert_eq!(
            properties["background-image"]["value"],
            json!("url('data:image/svg+xml;a;b')")
        );
        assert_eq!(properties["opacity"]["value"], json!("0.5"));
        assert_eq!(properties["width"]["value"], json!("12"));
    }

    #[test]
    fn location_for_falls_back_when_source_map_file_is_not_in_model_files() {
        let model_files = std::collections::BTreeSet::from(["src/App.tsx"]);
        let in_model = json!({
            "original": {"file": "/project/src/App.tsx", "line": 12, "column": 4}
        });
        let external = json!({
            "original": {"file": "/project/node_modules/pkg/index.js", "line": 99, "column": 1}
        });
        assert_eq!(
            location_for(
                in_model.as_object(),
                Some(Path::new("/project")),
                &model_files
            )["file"],
            "src/App.tsx"
        );
        assert_eq!(
            location_for(
                external.as_object(),
                Some(Path::new("/project")),
                &model_files
            )["file"],
            "browserless-dom.json"
        );
    }

    #[test]
    fn url_rewriting_is_limited_to_the_execution_origin() {
        assert_eq!(
            rewrite_url_value("https://dui.local/images/a.png", "https://dui.local/"),
            "/images/a.png"
        );
        assert_eq!(
            rewrite_url_value("https://example.invalid/images/a.png", "https://dui.local/"),
            "https://example.invalid/images/a.png"
        );
    }
}
