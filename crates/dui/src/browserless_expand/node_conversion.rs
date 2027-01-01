//! Owns turning one executed DOM node into a source-model node.

use super::evidence_props::{
    EXECUTED_ASSET_PREFIX_PROP, EXECUTED_IMAGE_DIGEST_PROP, EXECUTED_IMAGE_PATH_PROP,
    EXECUTED_IMAGE_URL_PROP, RUNTIME_INLINE_STYLE_PROP, execution_canvas_evidence,
    execution_image_evidence, insert_control_state_props, insert_popover_state_props,
    insert_scroll_state_props, literal, reserved_popover_prop, reserved_scroll_prop,
};
use super::{canvas_drawing, placed_files::PlacedFiles, time_diagnostics::TIME_DEPENDENT_PROP};
use dui_expand::is_misspelled_svg_presentation_attribute;
use serde_json::{Map, Number, Value, json};
use std::{collections::BTreeMap, path::Path};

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

/// Where the element was written, when a source map or the development build says so.
fn written_place(
    provenance: Option<&Map<String, Value>>,
    files: &mut PlacedFiles<'_>,
) -> Option<Value> {
    let original = provenance?.get("original")?;
    let file = relative_source_file(original.get("file")?.as_str()?, files.project());
    let (line, column) = (
        original.get("line")?.as_u64()?,
        original.get("column")?.as_u64()?,
    );
    files
        .holds(&file)
        .then(|| json!({"file":file,"line":line,"column":column,"start":0,"end":0}))
}

/// The place of what is known only from the execution.
fn recorded_place() -> Value {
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

/// Converts nodes of one execution, with what it observed about images and canvases.
pub(super) struct NodeConverter<'a> {
    base_url: &'a str,
    images: BTreeMap<String, Value>,
    canvases: BTreeMap<String, Value>,
    files: PlacedFiles<'a>,
    /// The place of the element whose children are converted.
    around: Option<Value>,
    last_id: u64,
    in_svg: bool,
    /// Whether a sheet of the page has a `::part()` rule, the one way for its rules into a shadow
    /// tree (CSS Shadow Parts 1 §3).
    pub(super) styles_parts: bool,
}

impl<'a> NodeConverter<'a> {
    pub(super) fn new(execution: &Value, base_url: &'a str, files: PlacedFiles<'a>) -> Self {
        Self {
            base_url,
            images: execution_image_evidence(execution),
            canvases: execution_canvas_evidence(execution),
            files,
            around: None,
            last_id: 0,
            in_svg: false,
            styles_parts: execution["stylesheets"].as_array().is_some_and(|sheets| {
                let mut texts = sheets.iter().filter_map(|sheet| sheet["cssText"].as_str());
                texts.any(|css| {
                    css.as_bytes()
                        .windows(b"::part(".len())
                        .any(|token| token.eq_ignore_ascii_case(b"::part("))
                })
            }),
        }
    }

    /// The files in which the converted nodes were placed.
    pub(super) fn into_files(self) -> PlacedFiles<'a> {
        self.files
    }

    /// Nobody records who wrote a text, or an element that a library makes by itself. They are
    /// somewhere inside of what is around them.
    fn place_around(&self) -> Value {
        self.around.clone().unwrap_or_else(recorded_place)
    }

    /// Converts a node with its descendants. Empty text and other node kinds have no model node.
    pub(super) fn convert(&mut self, node: &Value) -> Option<Value> {
        match node.get("kind").and_then(Value::as_str) {
            Some("text") => {
                let text = node
                    .get("value")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())?;
                Some(json!({
                    "kind":"text",
                    "id":self.next_id(),
                    "parts":[literal(Value::String(text.to_owned()))],
                    "location":self.place_around(),
                }))
            }
            Some("element") => Some(self.element(node)),
            _ => None,
        }
    }

    fn next_id(&mut self) -> String {
        self.last_id += 1;
        format!("runtime-dom@{}", self.last_id)
    }

    fn element(&mut self, node: &Value) -> Value {
        // Reserve the parent ID before converting its descendants.
        let id = self.next_id();
        let provenance = node.get("provenance").and_then(Value::as_object);
        let tag = node.get("tag").and_then(Value::as_str);
        let outside_svg = self.in_svg;
        self.in_svg |= tag.is_some_and(|tag| tag.eq_ignore_ascii_case("svg"));
        let mut props = Map::new();
        let mut drawing = None;
        if let Some(xpath) = node.get("xpath").and_then(Value::as_str) {
            insert_text(&mut props, "data-dui-execution-xpath", xpath);
            if tag == Some("img")
                && let Some(image) = self.images.get(xpath)
            {
                insert_image_props(&mut props, image, self.base_url);
            }
            if tag == Some("canvas") {
                let canvas = self.canvases.get(xpath);
                insert_canvas_props(&mut props, canvas);
                drawing = match recorded_frame(canvas).map(frame_drawing) {
                    Some(Ok(value)) => Some(value),
                    Some(Err(reason)) => {
                        // The frame stays as evidence; the reason says why it is not drawn.
                        insert_text(&mut props, "data-dui-canvas-reason", &reason);
                        None
                    }
                    None => None,
                };
            }
        }
        insert_timing_props(&mut props, node);
        let has_popover_attribute = self.insert_attributes(&mut props, node);
        if let Some(control) = node.get("control").and_then(Value::as_object) {
            insert_control_state_props(&mut props, control);
        }
        insert_popover_state_props(&mut props, node.get("popover"), has_popover_attribute);
        if let Some(scroll) = node.get("scroll").and_then(Value::as_object) {
            insert_scroll_state_props(&mut props, scroll);
        }
        insert_provenance_props(&mut props, provenance, self.files.project());
        let location =
            written_place(provenance, &mut self.files).unwrap_or_else(|| self.place_around());
        let around = self.around.replace(location.clone());
        self.in_svg &= !tag.is_some_and(|tag| tag.eq_ignore_ascii_case("foreignObject"));
        let children: Vec<Value> = node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|child| self.convert(child))
            .collect();
        self.around = around;
        self.in_svg = outside_svg;
        let mut element = json!({
            "kind":"element",
            "id":id,
            "tag":tag.unwrap_or("div"),
            "props":props,
            "propSources":json!([]),
            "classEvidence":json!(null),
            "children":children,
            "location":location,
        });
        if let Some(drawing) = drawing {
            element["drawing"] = drawing;
        }
        element
    }

    /// Copies the attributes, except names dui reserves for its own evidence. Returns whether the
    /// element has a `popover` attribute.
    fn insert_attributes(&self, props: &mut Map<String, Value>, node: &Value) -> bool {
        let Some(attributes) = node.get("attributes").and_then(Value::as_object) else {
            return false;
        };
        let tag = node.get("tag").and_then(Value::as_str);
        for (name, value) in attributes {
            if name == "style" || is_reserved_prop(name, tag) {
                continue;
            }
            // The model reads both spellings, because React sources have the other one.
            if self.in_svg && is_misspelled_svg_presentation_attribute(name) {
                continue;
            }
            let value = value.as_str().unwrap_or_default();
            if matches!(name.as_str(), "src" | "href" | "action" | "poster") {
                insert_text(props, name, &rewrite_url_value(value, self.base_url));
            } else {
                insert_text(props, name, value);
            }
        }
        if let Some(raw_style) = attributes.get("style").and_then(Value::as_str) {
            insert_text(props, RUNTIME_INLINE_STYLE_PROP, raw_style);
            if let Some(style) = inline_style(raw_style) {
                props.insert("style".into(), style);
            }
        }
        attributes
            .keys()
            .any(|name| name.eq_ignore_ascii_case("popover"))
    }
}

fn is_reserved_prop(name: &str, tag: Option<&str>) -> bool {
    name.eq_ignore_ascii_case("data-dui-execution-xpath")
        || name.eq_ignore_ascii_case(RUNTIME_INLINE_STYLE_PROP)
        || reserved_scroll_prop(name)
        || reserved_popover_prop(name)
        || (tag == Some("canvas") && name.starts_with("data-dui-canvas-"))
        || (tag == Some("img")
            && (name.starts_with("data-dui-image-")
                || name == EXECUTED_ASSET_PREFIX_PROP
                || name == "data-dui-lazy-intersection"))
}

fn insert_text(props: &mut Map<String, Value>, name: &str, value: &str) {
    props.insert(name.into(), literal(Value::String(value.to_owned())));
}

fn insert_image_props(props: &mut Map<String, Value>, image: &Value, base_url: &str) {
    let text = |field: &str| image.get(field).and_then(Value::as_str);
    let status = text("status");
    if let Some(status) = status {
        insert_text(props, "data-dui-image-status", status);
    }
    if let Some(intersection) = text("intersection").filter(|value| *value != "not-applicable") {
        insert_text(props, "data-dui-lazy-intersection", intersection);
    }
    if status == Some("loaded") {
        for (source, prop) in [
            ("naturalWidth", "intrinsicWidth"),
            ("naturalHeight", "intrinsicHeight"),
            // Only an image that is not stored upright states it.
            ("orientation", "intrinsicOrientation"),
        ] {
            // A measured zero is distinct from an unavailable dimension.
            if let Some(value) = image.get(source).and_then(Value::as_f64)
                && (value > 0.0
                    || (source != "orientation" && value == 0. && text("reason") == Some("loaded")))
            {
                props.insert(prop.into(), literal(Value::Number(whole_or_float(value))));
            }
        }
    }
    if let Some(reason) = text("reason") {
        insert_text(props, "data-dui-image-reason", reason);
    }
    if let Some(digest) = text(super::served_pictures::DIGEST) {
        insert_text(props, EXECUTED_IMAGE_DIGEST_PROP, digest);
    }
    if let Some(reason) = text(super::served_pictures::NOT_KEPT) {
        insert_text(props, "data-dui-image-not-kept", reason);
    }
    // The executor resolved and loaded this URL against the document base;
    // a same-origin one is a path into the served build output.
    let served_path = if let Some(prefix) = image.get("assetPrefix") {
        props.insert(EXECUTED_ASSET_PREFIX_PROP.into(), literal(prefix.clone()));
        // Only an actual local-file load can establish a materializable path.
        text("servedPath").map(str::to_owned)
    } else {
        text("url").and_then(|url| same_origin_path(url, base_url))
    };
    if let Some(path) = served_path {
        insert_text(props, EXECUTED_IMAGE_PATH_PROP, &path);
    } else if status == Some("loaded")
        && let Some(url) = text("url").filter(|url| is_http(url))
    {
        insert_text(props, EXECUTED_IMAGE_URL_PROP, url);
    }
}

fn is_http(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

fn whole_or_float(value: f64) -> Number {
    if value.fract() == 0.0 && value <= u64::MAX as f64 {
        Number::from(value as u64)
    } else {
        Number::from_f64(value).expect("positive finite image dimension")
    }
}

/// The frame of a canvas whose drawing calls were all recorded.
fn recorded_frame(canvas: Option<&Value>) -> Option<&Value> {
    let canvas = canvas?;
    (canvas.get("status").and_then(Value::as_str) == Some("recorded"))
        .then(|| canvas.get("frame"))
        .flatten()
}

/// The frame as the model's own drawing, when the model expresses every call in it.
fn frame_drawing(frame: &Value) -> Result<Value, String> {
    let drawing = canvas_drawing::drawing(frame)?;
    serde_json::to_value(drawing).map_err(|error| error.to_string())
}

fn insert_canvas_props(props: &mut Map<String, Value>, canvas: Option<&Value>) {
    let field = |name: &str| canvas.and_then(|entry| entry.get(name));
    let text = |name: &str| field(name).and_then(Value::as_str);
    let status = text("status").unwrap_or("unrenderable");
    insert_text(props, "data-dui-canvas-status", status);
    if let Some(frame) = recorded_frame(canvas) {
        props.insert("data-dui-canvas-frame".into(), literal(frame.clone()));
    } else {
        let reason = text("reason").unwrap_or("canvas drawing not rasterized");
        insert_text(props, "data-dui-canvas-reason", reason);
    }
    if let Some(context_type) = text("contextType") {
        insert_text(props, "data-dui-canvas-context", context_type);
    }
    if let Some(reason) = text("frameUnavailable") {
        insert_text(props, "data-dui-canvas-frame-unavailable", reason);
    }
    if let Some(total) = field("calls")
        .and_then(|calls| calls.get("total"))
        .and_then(Value::as_u64)
        && total > 0
    {
        insert_text(props, "data-dui-canvas-calls", &total.to_string());
    }
    let unsupported = joined_strings(field("unsupportedContextRequests"));
    if !unsupported.is_empty() {
        insert_text(props, "data-dui-canvas-unsupported-contexts", &unsupported);
    }
}

fn joined_strings(list: Option<&Value>) -> String {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(",")
}

/// Marks content that a timer or an unanswered layout read may still change.
fn insert_timing_props(props: &mut Map<String, Value>, node: &Value) {
    if node.get("timeDependent").and_then(Value::as_bool) == Some(true) {
        insert_text(props, TIME_DEPENDENT_PROP, "timer");
    }
    crate::script_effects::mark(node, props);
    if let Some(measurement) = node.get("measurement").and_then(Value::as_object)
        && measurement.get("status").and_then(Value::as_str) == Some("unresolved")
    {
        insert_text(props, "data-dui-measurement", "unresolved");
        let reads = measurement.get("reads");
        if reads.is_some_and(Value::is_array) {
            insert_text(props, "data-dui-measurement-reads", &joined_strings(reads));
        }
    }
}

fn insert_provenance_props(
    props: &mut Map<String, Value>,
    provenance: Option<&Map<String, Value>>,
    project: Option<&Path>,
) {
    let field = |name: &str| provenance.and_then(|value| value.get(name));
    let label = field("label")
        .and_then(Value::as_str)
        .unwrap_or("unmapped-runtime");
    let confidence = field("confidence")
        .and_then(Value::as_str)
        .unwrap_or("none");
    insert_text(props, "data-dui-provenance", label);
    insert_text(props, "data-dui-provenance-confidence", confidence);
    if let Some(source) = field("original").or_else(|| field("generated"))
        && let (Some(file), Some(line), Some(column)) = (
            source.get("file").and_then(Value::as_str),
            source.get("line").and_then(Value::as_u64),
            source.get("column").and_then(Value::as_u64),
        )
    {
        let file = relative_source_file(file, project);
        insert_text(
            props,
            "data-dui-provenance-source",
            &format!("{file}:{line}:{column}"),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::placed_files::PlacedFiles;
    use super::{NodeConverter, inline_style, recorded_place, rewrite_url_value};
    use crate::browserless_expand::{
        evidence_props::{
            DIALOG_MODAL_PROP, POPOVER_OPEN_PROP, SCROLL_STATE_PROPS, literal, reserved_scroll_prop,
        },
        static_evidence::copy_static_document_evidence,
    };
    use dui_core::source_model as sm;
    use serde_json::{Value, json};
    use std::path::Path;

    fn convert_node(node: &Value) -> Option<Value> {
        let files = PlacedFiles::new(None, &[]);
        NodeConverter::new(&Value::Null, "https://dui.local/", files).convert(node)
    }

    #[test]
    fn runtime_tree_ids_are_unique_in_preorder_including_text_and_siblings() {
        let tree = json!({"kind":"element","tag":"main","children":[
            {"kind":"element","tag":"div","children":[
                {"kind":"text","value":"Title"},
                {"kind":"element","tag":"span","children":[{"kind":"text","value":"Inner"}]}]},
            {"kind":"element","tag":"aside","children":[{"kind":"text","value":"End"}]}
        ]});
        let convert = || convert_node(&tree).expect("tree");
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
    fn an_svg_attribute_in_the_spelling_of_react_means_nothing_in_a_page() {
        // Chrome 161 draws `<svg strokeWidth="2">` with lines of 1 px.
        let attributes = json!({"strokeWidth":"2","stroke-linecap":"round","pathLength":"1",
            "gradientTransform":"scale(2)","viewBox":"0 0 1 1"});
        let page = json!({"kind":"element","tag":"div","attributes":attributes,"children":[
            {"kind":"element","tag":"svg","attributes":attributes,"children":[
                {"kind":"element","tag":"path","attributes":attributes},
                {"kind":"element","tag":"foreignObject","attributes":{},"children":[
                    {"kind":"element","tag":"p","attributes":attributes}]}]}]});
        let page = convert_node(&page).expect("page");
        let svg = &page["children"][0];
        for (element, kept) in [
            (&page, true),
            (svg, false),
            (&svg["children"][0], false),
            (&svg["children"][1]["children"][0], true),
        ] {
            let props = element["props"].as_object().expect("props");
            assert_eq!(props.contains_key("strokeWidth"), kept, "{element}");
            for name in [
                "stroke-linecap",
                "pathLength",
                "gradientTransform",
                "viewBox",
            ] {
                assert!(props.contains_key(name), "{name}: {element}");
            }
        }
    }

    #[test]
    fn markup_cannot_mark_a_dialog_modal() {
        let node = json!({
            "kind":"element", "tag":"dialog", "xpath":"/dialog[1]",
            "attributes":{"open":"", "data-dui-dialog-modal":"true", "DATA-DUI-DIALOG-MODAL":"true"}
        });
        let converted = convert_node(&node).expect("converted element");
        let props = converted["props"].as_object().expect("props");
        assert!(props.contains_key("open"));
        assert!(
            !props
                .keys()
                .any(|name| name.eq_ignore_ascii_case(DIALOG_MODAL_PROP))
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
            convert_node(&node).expect("converted element")["props"]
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
        let props = convert_node(&missing_evidence).expect("converted element")["props"]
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
            let mut element = convert_node(&node).expect("converted element");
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
    fn a_node_is_where_it_or_what_is_around_it_was_written() {
        let written = |file: &str, line: u64, children: Value| {
            json!({"kind":"element","tag":"p","children":children,
                "provenance":{"original":{"file":file,"line":line,"column":4}}})
        };
        let library = json!({"kind":"element","tag":"b","children":[{"kind":"text","value":"b"}]});
        let package = written("/project/node_modules/pkg/index.js", 99, json!([]));
        let own = written("/project/src/App.tsx", 12, json!([]));
        let inner = json!([{"kind":"text","value":"a"}, library, package, own]);
        let node = json!({"kind":"element","tag":"body","children":[
            written("/project/src/Page.tsx", 3, inner), {"kind":"text","value":"after"}]});
        let known = ["src/App.tsx", "src/Page.tsx"].map(|path| sm::SourceFile {
            path: path.into(),
            language: sm::Language::Typescript,
            sha256: "0".repeat(64),
            imports: Vec::new(),
        });
        let files = PlacedFiles::new(Some(Path::new("/project")), &known);
        let body = NodeConverter::new(&Value::Null, "https://dui.local/", files)
            .convert(&node)
            .expect("element");
        let place =
            |node: &Value| format!("{}:{}", node["location"]["file"], node["location"]["line"]);
        let [page, after] = [&body["children"][0], &body["children"][1]];
        assert_eq!(body["location"], recorded_place());
        assert_eq!(after["location"], recorded_place());
        let inner = page["children"].as_array().expect("children");
        let places: Vec<_> = inner
            .iter()
            .chain([page, &inner[1]["children"][0]])
            .map(place)
            .collect();
        let around = "\"src/Page.tsx\":3";
        assert_eq!(
            places,
            [around, around, around, "\"src/App.tsx\":12", around, around]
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
