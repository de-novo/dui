//! Bounded local-archive projection for the demo viewer's documented graph format.
//!
//! This is not JavaScript execution. It is a syntax-directed data projection of the archive
//! decoder's finite record shape: invalid or unproven fields are omitted exactly as unverified
//! input rather than replaced by invented values.
use serde_json::{Map, Value};

fn obj(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object()
}
fn finite(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}
fn integer(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|n| i64::try_from(n).ok()))
}
fn copy_string(input: &Map<String, Value>, key: &str, out: &mut Map<String, Value>) {
    if let Some(value) = input.get(key).and_then(Value::as_str) {
        out.insert(key.into(), value.into());
    }
}
fn copy_bool(input: &Map<String, Value>, key: &str, out: &mut Map<String, Value>) {
    if let Some(value) = input.get(key).and_then(Value::as_bool) {
        out.insert(key.into(), value.into());
    }
}
fn copy_number(input: &Map<String, Value>, key: &str, out: &mut Map<String, Value>) {
    if let Some(value) = input.get(key).and_then(finite) {
        out.insert(key.into(), Value::from(value));
    }
}
fn strings(value: Option<&Value>) -> Vec<Value> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(Value::from))
                .collect()
        })
        .unwrap_or_default()
}
fn spacing(value: Option<&Value>) -> Value {
    let mut out = Map::new();
    for key in ["top", "right", "bottom", "left"] {
        let n = value
            .and_then(obj)
            .and_then(|spacing| spacing.get(key))
            .and_then(finite)
            .unwrap_or(0.0)
            .round();
        out.insert(key.into(), Value::from(n));
    }
    Value::Object(out)
}
fn render_tree(value: Option<&Value>) -> Option<Value> {
    let items = value?.as_array()?;
    let mut nodes = Vec::new();
    for item in items {
        let Some(raw) = obj(item) else { continue };
        let (Some(id), Some(tag), Some(rect)) = (
            raw.get("id").and_then(Value::as_str),
            raw.get("tag").and_then(Value::as_str),
            raw.get("rect").and_then(obj),
        ) else {
            continue;
        };
        let mut r = Map::new();
        let mut valid = true;
        for key in ["x", "y", "width", "height"] {
            if let Some(n) = rect
                .get(key)
                .and_then(finite)
                .filter(|n| (key != "width" && key != "height") || *n >= 0.0)
            {
                r.insert(key.into(), Value::from(n));
            } else {
                valid = false;
            }
        }
        if !valid {
            continue;
        }
        let mut out = Map::new();
        out.insert("id".into(), id.into());
        out.insert("tag".into(), tag.into());
        copy_string(raw, "role", &mut out);
        out.insert(
            "text".into(),
            raw.get("text").and_then(Value::as_str).unwrap_or("").into(),
        );
        out.insert("rect".into(), Value::Object(r));
        let mut style = Map::new();
        if let Some(values) = raw.get("style").and_then(obj) {
            for (key, value) in values {
                if let Some(value) = value.as_str() {
                    style.insert(key.clone(), value.into());
                }
            }
        }
        out.insert("style".into(), Value::Object(style));
        copy_string(raw, "parentId", &mut out);
        if let Some(box_model) = raw.get("boxModel").and_then(obj) {
            let mut bm = Map::new();
            for key in ["margin", "padding", "border"] {
                bm.insert(key.into(), spacing(box_model.get(key)));
            }
            copy_string(box_model, "borderRadius", &mut bm);
            copy_string(box_model, "gap", &mut bm);
            out.insert("boxModel".into(), Value::Object(bm));
        }
        if let Some(attrs) = raw.get("attributes").and_then(obj) {
            let mut clean = Map::new();
            for (key, value) in attrs {
                if let Some(value) = value.as_str() {
                    clean.insert(key.clone(), value.into());
                }
            }
            if !clean.is_empty() {
                out.insert("attributes".into(), Value::Object(clean));
            }
        }
        nodes.push(Value::Object(out));
    }
    (!nodes.is_empty()).then(|| Value::Array(nodes))
}
fn screen_evidence(value: Option<&Value>) -> Option<Value> {
    let raw = obj(value?)?;
    let status = raw.get("screenStatus")?.as_str()?;
    if !matches!(status, "verified" | "unverified") {
        return None;
    }
    let selector_source = raw.get("selectorSource")?.as_str()?;
    if !matches!(selector_source, "default" | "project") {
        return None;
    }
    if raw.get("requestedPath").and_then(Value::as_str).is_none()
        || raw.get("selector").and_then(Value::as_str).is_none()
    {
        return None;
    }
    let mut out = Map::new();
    out.insert("screenStatus".into(), status.into());
    copy_string(raw, "requestedPath", &mut out);
    for key in ["observedPath", "canonicalPath", "heading", "selector"] {
        copy_string(raw, key, &mut out);
    }
    for key in [
        "canonicalMatches",
        "routeMatches",
        "selectorVisible",
        "settled",
        "selectorMatched",
    ] {
        copy_bool(raw, key, &mut out);
    }
    copy_number(raw, "documentStatus", &mut out);
    out.insert("selectorSource".into(), selector_source.into());
    Some(Value::Object(out))
}
fn locale_audit(value: Option<&Value>) -> Option<Value> {
    let raw = obj(value?)?;
    let locale = raw.get("locale")?.as_str()?;
    let mut out = Map::new();
    out.insert("locale".into(), locale.into());
    out.insert(
        "missingKeys".into(),
        Value::Array(strings(raw.get("missingKeys"))),
    );
    let mut overflows = Vec::new();
    if let Some(items) = raw.get("overflows").and_then(Value::as_array) {
        for item in items {
            let Some(raw) = obj(item) else { continue };
            let Some(selector) = raw.get("selector").and_then(Value::as_str) else {
                continue;
            };
            let mut o = Map::new();
            o.insert("selector".into(), selector.into());
            o.insert(
                "text".into(),
                raw.get("text").and_then(Value::as_str).unwrap_or("").into(),
            );
            for key in ["scrollWidth", "clientWidth", "scrollHeight", "clientHeight"] {
                o.insert(
                    key.into(),
                    raw.get(key).and_then(finite).unwrap_or(0.0).into(),
                );
            }
            overflows.push(Value::Object(o));
        }
    }
    out.insert("overflows".into(), Value::Array(overflows));
    out.insert(
        "rtlExpected".into(),
        (raw.get("rtlExpected").and_then(Value::as_bool) == Some(true)).into(),
    );
    out.insert(
        "documentDir".into(),
        raw.get("documentDir")
            .and_then(Value::as_str)
            .unwrap_or("ltr")
            .into(),
    );
    if let Some(mismatch) = raw.get("rtlMismatch").and_then(obj)
        && let (Some(expected), Some(observed)) = (
            mismatch.get("expected").and_then(Value::as_str),
            mismatch.get("observed").and_then(Value::as_str),
        )
    {
        out.insert(
            "rtlMismatch".into(),
            serde_json::json!({"expected":expected,"observed":observed}),
        );
    } else {
        out.insert("rtlMismatch".into(), Value::Null);
    }
    Some(Value::Object(out))
}
fn snapshot(value: Option<&Value>) -> Option<Value> {
    let raw = obj(value?)?;
    let file = raw.get("file")?.as_str()?;
    let valid_snapshot_name = file.len() > 70
        && file[..64].chars().all(|c| c.is_ascii_hexdigit())
        && file.as_bytes().get(64) == Some(&b'-')
        && file.ends_with(".html")
        && file[65..file.len() - 5].chars().all(|c| c.is_ascii_digit());
    if !valid_snapshot_name {
        return None;
    }
    let mut out = Map::new();
    out.insert("file".into(), file.into());
    copy_number(raw, "fidelity", &mut out);
    out.insert(
        "omitted".into(),
        raw.get("omitted").and_then(finite).unwrap_or(0.0).into(),
    );
    if let Some(items) = raw.get("reflow").and_then(Value::as_array) {
        let values = items
            .iter()
            .filter_map(|item| {
                let raw = obj(item)?;
                let width = integer(raw.get("width")?).filter(|n| *n > 0)?;
                let mismatch = finite(raw.get("mismatch")?)?;
                Some(serde_json::json!({"width":width,"mismatch":mismatch}))
            })
            .collect::<Vec<_>>();
        if !values.is_empty() {
            out.insert("reflow".into(), Value::Array(values));
        }
    }
    Some(Value::Object(out))
}
fn cell(value: &Value) -> Option<Value> {
    let raw = obj(value)?;
    let path = raw.get("path")?.as_str()?;
    let width = integer(raw.get("width")?).filter(|n| *n > 0)?;
    let status = raw.get("status")?.as_str()?;
    if !matches!(status, "verified" | "unverified" | "unrenderable") {
        return None;
    }
    let mut out = Map::new();
    for key in ["state", "scenario"] {
        copy_string(raw, key, &mut out);
    }
    out.insert("path".into(), path.into());
    out.insert("width".into(), width.into());
    out.insert("status".into(), status.into());
    for key in ["image", "thumbnail", "reason", "locale", "redirectedTo"] {
        copy_string(raw, key, &mut out);
    }
    for key in ["imageWidth", "imageHeight"] {
        if let Some(n) = raw.get(key).and_then(finite).filter(|n| *n > 0.0) {
            out.insert(key.into(), Value::from(n.round() as i64));
        }
    }
    if let Some(v) = locale_audit(raw.get("localeAudit")) {
        out.insert("localeAudit".into(), v);
    }
    if let Some(v) = screen_evidence(raw.get("screenEvidence")) {
        out.insert("screenEvidence".into(), v);
    }
    if let Some(v) = render_tree(raw.get("renderTree")) {
        out.insert("renderTree".into(), v);
    }
    if let Some(v) = snapshot(raw.get("snapshot")) {
        out.insert("snapshot".into(), v);
    }
    Some(Value::Object(out))
}
fn preview_items(
    tokens: &[Value],
    at: &mut usize,
    depth: usize,
    controls: &mut usize,
) -> Option<Vec<Value>> {
    if depth > 128 {
        return None;
    }
    let mut items = Vec::new();
    while *at < tokens.len() {
        let token = tokens.get(*at)?.as_array()?;
        *at += 1;
        let kind = token.first()?.as_str()?;
        match kind {
            "row" | "column" => {
                let children = preview_items(tokens, at, depth + 1, controls)?;
                items.push(serde_json::json!({"kind":kind,"children":children}));
            }
            "end" => return Some(items),
            "text" => {
                items.push(serde_json::json!({"kind":"text","text":token.get(1)?.as_str()?}));
            }
            "switch" => {
                let control = *controls;
                *controls += 1;
                items.push(serde_json::json!({
                    "kind":"switch",
                    "checked":token.get(1)?.as_bool()?,
                    "label":token.get(2)?.as_str()?,
                    "control":control,
                }));
            }
            _ => return None,
        }
    }
    (depth == 0).then_some(items)
}

fn source_preview(value: Option<&Value>, entry: &str, screen_id: &str) -> Option<Value> {
    let raw = obj(value?)?;
    if let Some(status) = raw
        .get("status")
        .and_then(Value::as_str)
        .filter(|s| matches!(*s, "missing" | "stale" | "unsupported"))
    {
        return Some(
            serde_json::json!({"status":status,"reason":raw.get("reason").and_then(Value::as_str).unwrap_or(status)}),
        );
    }
    if raw.get("status").and_then(Value::as_str) != Some("ready")
        || raw.get("screenId").and_then(Value::as_str) != Some(screen_id)
        || raw
            .get("sourceSha256")
            .and_then(Value::as_str)
            .is_none_or(|s| s.len() != 64 || !s.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Some(serde_json::json!({"status":"stale","reason":"source-identity-mismatch"}));
    }
    let scene = obj(raw.get("scene")?)?;
    if scene.get("version").and_then(integer) != Some(1)
        || scene.get("entry").and_then(Value::as_str) != Some(entry)
        || scene.get("sourceSha256") != raw.get("sourceSha256")
    {
        return Some(serde_json::json!({"status":"stale","reason":"source-identity-mismatch"}));
    }
    let frames_raw = scene.get("frames")?.as_array()?;
    if frames_raw.is_empty() || frames_raw.len() > 32 {
        return Some(serde_json::json!({"status":"unsupported","reason":"invalid-preview-format"}));
    }
    let mut frames = Vec::new();
    for frame in frames_raw {
        let frame = obj(frame)?;
        let (tokens, next) = (
            frame.get("tokens")?.as_array()?,
            frame.get("next")?.as_array()?,
        );
        let mut at = 0usize;
        let mut controls = 0usize;
        let Some(items) = preview_items(tokens, &mut at, 0, &mut controls) else {
            return Some(
                serde_json::json!({"status":"unsupported","reason":"invalid-preview-frame"}),
            );
        };
        if at != tokens.len()
            || controls != next.len()
            || controls > 16
            || !next
                .iter()
                .all(|n| integer(n).is_some_and(|i| i >= 0 && (i as usize) < frames_raw.len()))
        {
            return Some(
                serde_json::json!({"status":"unsupported","reason":"invalid-preview-frame"}),
            );
        }
        frames.push(serde_json::json!({"items":items,"next":next}));
    }
    Some(serde_json::json!({"status":"ready","frames":frames,"digest":raw.get("sourceSha256")}))
}

fn positive_dimension(value: Option<&Value>) -> Option<i64> {
    value
        .and_then(finite)
        .filter(|n| *n > 0.0 && *n <= i64::MAX as f64)
        .map(|n| n.round() as i64)
}

fn recorded_image_dimensions(cell: &Map<String, Value>) -> Option<(i64, i64)> {
    Some((
        positive_dimension(cell.get("imageWidth"))?,
        positive_dimension(cell.get("imageHeight"))?,
    ))
}

fn insert_missing_dimension(cell: &mut Map<String, Value>, key: &str, value: i64) {
    if positive_dimension(cell.get(key)).is_none() {
        cell.insert(key.into(), Value::from(value));
    }
}

/// Complete omitted capture dimensions in a decoded overview from other cells for the same
/// image, or from the image file's intrinsic header when the archive stores the bytes beside
/// the graph. Existing archive facts are never overwritten; conflicting partial facts stay
/// unresolved instead of being replaced by a guess.
pub(crate) fn complete_image_dimensions(
    decoded: &mut Value,
    mut read_image: impl FnMut(&str) -> Option<(u32, u32)>,
) {
    let Some(screens) = decoded.get_mut("screens").and_then(Value::as_array_mut) else {
        return;
    };
    for screen in screens {
        let Some(screen) = screen.as_object_mut() else {
            continue;
        };
        let mut by_image = std::collections::BTreeMap::<String, (i64, i64)>::new();
        for key in ["entries", "cells"] {
            let Some(cells) = screen.get(key).and_then(Value::as_array) else {
                continue;
            };
            for cell in cells.iter().filter_map(|cell| cell.as_object()) {
                if let (Some(image), Some(dimensions)) = (
                    cell.get("image").and_then(Value::as_str),
                    recorded_image_dimensions(cell),
                ) {
                    by_image.entry(image.to_owned()).or_insert(dimensions);
                }
            }
        }
        for key in ["entries", "cells"] {
            let Some(cells) = screen.get_mut(key).and_then(Value::as_array_mut) else {
                continue;
            };
            for cell in cells.iter_mut().filter_map(Value::as_object_mut) {
                let has_width = positive_dimension(cell.get("imageWidth"));
                let has_height = positive_dimension(cell.get("imageHeight"));
                if has_width.is_some() && has_height.is_some() {
                    continue;
                }
                let Some(image) = cell.get("image").and_then(Value::as_str).map(str::to_owned)
                else {
                    continue;
                };
                let dimensions = by_image.get(&image).copied().or_else(|| {
                    read_image(&image).map(|(width, height)| (width as i64, height as i64))
                });
                let Some((width, height)) = dimensions else {
                    continue;
                };
                if has_width.is_some_and(|existing| existing != width)
                    || has_height.is_some_and(|existing| existing != height)
                {
                    continue;
                }
                insert_missing_dimension(cell, "imageWidth", width);
                insert_missing_dimension(cell, "imageHeight", height);
            }
        }
    }
}

/// Project one raw `graph.json` value to the viewer's `ScreenMap` data shape.
pub(crate) fn decode_overview(raw: &Value) -> Option<Value> {
    let graph = obj(raw)?;
    let nodes = graph.get("nodes")?.as_array()?;
    let overview = graph.get("overview")?.as_array()?;
    let edges = graph.get("edges")?.as_array()?;
    let mut screens = Vec::new();
    let mut positions = Map::new();
    for node in nodes {
        let Some(raw) = obj(node) else { continue };
        if raw.get("kind").and_then(Value::as_str) != Some("screen") {
            continue;
        }
        let (Some(id), Some(label)) = (
            raw.get("id").and_then(Value::as_str),
            raw.get("label").and_then(Value::as_str),
        ) else {
            return None;
        };
        let mut out = Map::new();
        out.insert("id".into(), id.into());
        out.insert("path".into(), label.into());
        out.insert("cells".into(), Value::Array(Vec::new()));
        if let Some(origin) = raw.get("discoveredFrom") {
            if let Some(file) = origin.as_str().filter(|s| !s.is_empty()) {
                out.insert(
                    "discoveredFrom".into(),
                    serde_json::json!({"kind":"router","file":file}),
                );
            } else if let Some(origin) = obj(origin) {
                if origin.get("kind").and_then(Value::as_str) == Some("entry") {
                    out.insert("discoveredFrom".into(), serde_json::json!({"kind":"entry"}));
                } else if origin.get("kind").and_then(Value::as_str) == Some("anchor")
                    && let Some(from) = origin.get("from").and_then(Value::as_str)
                {
                    let mut value = serde_json::json!({"kind":"anchor","from":from});
                    if let Some(selector) = origin.get("selector").and_then(Value::as_str) {
                        value["selector"] = selector.into();
                    }
                    out.insert("discoveredFrom".into(), value);
                }
            }
        }
        if let Some(native) = raw.get("nativeSource").and_then(obj)
            && let (Some(name), Some(source)) = (
                native.get("name").and_then(Value::as_str),
                native.get("source").and_then(Value::as_str),
            )
        {
            let mut value = serde_json::json!({"name":name,"source":source});
            if let Some(line) = native.get("line").and_then(integer).filter(|n| *n >= 1) {
                value["line"] = line.into();
            }
            if let Some(scope) = native.get("projectScope").and_then(Value::as_str) {
                value["projectScope"] = scope.into();
            }
            if let Some(dynamic) = native.get("dynamic").and_then(Value::as_bool) {
                value["dynamic"] = dynamic.into();
            }
            if let Some(condition) = native.get("condition").and_then(Value::as_str) {
                value["condition"] = condition.into();
            }
            out.insert("nativeSource".into(), value);
        }
        for key in ["component", "name"] {
            copy_string(raw, key, &mut out);
        }
        if let Some(location) = raw.get("location").and_then(obj)
            && let Some(file) = location.get("file").and_then(Value::as_str)
        {
            let mut value = serde_json::json!({"file":file});
            for key in ["line", "column"] {
                if let Some(n) = location.get(key).and_then(integer) {
                    value[key] = n.into();
                }
            }
            out.insert("sourceLocation".into(), value);
        }
        if raw
            .get("nativeSource")
            .and_then(obj)
            .and_then(|n| n.get("projectScope"))
            .and_then(Value::as_str)
            .is_some()
            || raw.get("sourcePreview").is_some()
        {
            let name = raw
                .get("nativeSource")
                .and_then(obj)
                .and_then(|n| n.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if let Some(preview) = source_preview(raw.get("sourcePreview"), name, id) {
                out.insert("sourcePreview".into(), preview);
            }
        }
        positions.insert(label.to_owned(), Value::from(screens.len()));
        screens.push(Value::Object(out));
    }
    let detailed = graph.get("cells").is_some();
    let sources: Vec<&Vec<Value>> = if detailed {
        vec![overview, graph.get("cells")?.as_array()?]
    } else {
        vec![overview]
    };
    for (index, source) in sources.into_iter().enumerate() {
        for raw_cell in source {
            let decoded = cell(raw_cell)?;
            let path = decoded.get("path")?.as_str()?;
            let position = positions.get(path)?.as_u64()? as usize;
            let screen = screens.get_mut(position)?;
            if detailed && index == 0 {
                screen
                    .as_object_mut()?
                    .entry("entries")
                    .or_insert_with(|| Value::Array(Vec::new()))
                    .as_array_mut()?
                    .push(decoded);
            } else {
                screen
                    .as_object_mut()?
                    .get_mut("cells")?
                    .as_array_mut()?
                    .push(decoded);
            }
        }
    }
    let ids = screens
        .iter()
        .filter_map(|s| s.get("id").and_then(Value::as_str))
        .collect::<std::collections::BTreeSet<_>>();
    let mut links = Vec::new();
    for edge in edges {
        let Some(raw) = obj(edge) else { continue };
        if raw.get("kind").and_then(Value::as_str) != Some("linksTo") {
            continue;
        }
        let (Some(source), Some(target)) = (
            raw.get("source").and_then(Value::as_str),
            raw.get("target").and_then(Value::as_str),
        ) else {
            return None;
        };
        if !ids.contains(source) || !ids.contains(target) {
            return None;
        }
        let mut out = Map::new();
        out.insert("source".into(), source.into());
        out.insert("target".into(), target.into());
        copy_string(raw, "modelEdge", &mut out);
        for key in ["observedWidths", "confirmedWidths"] {
            if let Some(values) = raw.get(key).and_then(Value::as_array)
                && values.iter().all(|v| integer(v).is_some_and(|n| n > 0))
            {
                out.insert(key.into(), Value::Array(values.clone()));
            }
        }
        if let Some(failed) = raw.get("failedWidths").and_then(obj) {
            let clean = failed
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), Value::from(v))))
                .collect::<Map<_, _>>();
            if !clean.is_empty() {
                out.insert("failedWidths".into(), Value::Object(clean));
            }
        }
        copy_string(raw, "origin", &mut out);
        let replay = raw.get("replayVerified").and_then(Value::as_bool) == Some(true)
            && raw.get("provenance").and_then(Value::as_str) == Some("verified");
        let provenance = if replay {
            "verified"
        } else if raw.get("provenance").and_then(Value::as_str) == Some("inferred")
            || raw.get("origin").and_then(Value::as_str) == Some("inferred")
        {
            "inferred"
        } else {
            "extracted"
        };
        out.insert("provenance".into(), provenance.into());
        if let Some(action) = raw.get("action").and_then(obj)
            && let (Some(kind), Some(selector)) = (
                action.get("kind").and_then(Value::as_str),
                action.get("selector").and_then(Value::as_str),
            )
        {
            let mut value = serde_json::json!({"kind":kind,"selector":selector});
            if let Some(label) = action.get("label").and_then(Value::as_str) {
                value["label"] = label.into();
            }
            out.insert("action".into(), value);
        }
        if let Some(selector) = raw.get("selector").and_then(Value::as_str).or_else(|| {
            raw.get("action")
                .and_then(obj)
                .and_then(|a| a.get("selector"))
                .and_then(Value::as_str)
        }) {
            out.insert("selector".into(), selector.into());
        }
        out.insert("replayVerified".into(), replay.into());
        links.push(Value::Object(out));
    }
    let mut out = Map::new();
    if let Some(discovery) = graph.get("screenDiscovery").and_then(obj)
        && let Some(kind) = discovery.get("kind").and_then(Value::as_str)
    {
        out.insert(
            "screenDiscovery".into(),
            serde_json::json!({"kind":kind,"limitations":strings(discovery.get("limitations"))}),
        );
    }
    for key in ["sourceModel", "sourceInputs"] {
        if let Some(value) = graph.get(key).and_then(Value::as_str) {
            out.insert(key.into(), value.into());
        }
    }
    out.insert("screens".into(), Value::Array(screens));
    out.insert("links".into(), Value::Array(links));
    Some(Value::Object(out))
}
