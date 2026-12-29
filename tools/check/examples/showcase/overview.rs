//! Decode an archive graph into the screens, captures and links a viewer lists first.
#[path = "overview/preview.rs"]
mod preview;

use crate::Result;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Object = Map<String, Value>;

/// Adds a field only when the source had a usable value.
fn put(target: &mut Object, key: &str, value: Option<Value>) {
    if let Some(value) = value {
        target.insert(key.to_owned(), value);
    }
}

fn text(source: &Object, key: &str) -> Option<Value> {
    source.get(key).filter(|v| v.is_string()).cloned()
}

fn flag(source: &Object, key: &str) -> Option<Value> {
    source.get(key).filter(|v| v.is_boolean()).cloned()
}

fn number(source: &Object, key: &str) -> Option<Value> {
    source.get(key).filter(|v| v.is_number()).cloned()
}

fn integer(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.fract() == 0.0)
}

fn positive_integer(value: &Value) -> bool {
    integer(value).is_some_and(|n| n > 0.0)
}

fn rounded(value: f64) -> Value {
    // Halves round up, as in the recorded overviews.
    json!((value + 0.5).floor() as i64)
}

fn all_text(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|items| items.iter().all(Value::is_string))
}

fn text_entries(value: Option<&Value>) -> Option<Object> {
    Some(
        value?
            .as_object()?
            .iter()
            .filter(|(_, value)| value.is_string())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    )
}

fn evidence(raw: Option<&Value>) -> Option<Value> {
    let raw = raw?.as_object()?;
    let one_of = |key: &str, values: [&str; 2]| {
        text(raw, key).filter(|v| v.as_str().is_some_and(|s| values.contains(&s)))
    };
    let mut out = Object::new();
    out.insert(
        "screenStatus".into(),
        one_of("screenStatus", ["verified", "unverified"])?,
    );
    out.insert(
        "selectorSource".into(),
        one_of("selectorSource", ["default", "project"])?,
    );
    for key in ["requestedPath", "selector"] {
        out.insert(key.into(), text(raw, key)?);
    }
    for key in ["observedPath", "canonicalPath", "heading"] {
        put(&mut out, key, text(raw, key));
    }
    for key in [
        "canonicalMatches",
        "routeMatches",
        "selectorVisible",
        "settled",
        "selectorMatched",
    ] {
        put(&mut out, key, flag(raw, key));
    }
    put(&mut out, "documentStatus", number(raw, "documentStatus"));
    Some(out.into())
}

fn snapshot(raw: Option<&Value>) -> Option<Value> {
    let raw = raw?.as_object()?;
    let file = raw.get("file")?.as_str()?;
    let (digest, width) = file.strip_suffix(".html")?.split_once('-')?;
    if !crate::files::is_digest(digest)
        || width.is_empty()
        || !width.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mut out = Object::new();
    out.insert("file".into(), file.into());
    put(&mut out, "fidelity", number(raw, "fidelity"));
    out.insert(
        "omitted".into(),
        number(raw, "omitted").unwrap_or_else(|| 0.into()),
    );
    let reflow: Vec<_> = raw
        .get("reflow")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|row| positive_integer(&row["width"]) && row["mismatch"].is_number())
        .map(|row| json!({"width":row["width"],"mismatch":row["mismatch"]}))
        .collect();
    put(
        &mut out,
        "reflow",
        (!reflow.is_empty()).then(|| reflow.into()),
    );
    Some(out.into())
}

fn native_source(raw: Option<&Value>) -> Result<Option<Value>> {
    let Some(raw) = raw else { return Ok(None) };
    let invalid = "Invalid native screen source";
    let raw = raw.as_object().ok_or(invalid)?;
    let filled = |key| {
        raw.get(key)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
    };
    let scoped = raw.get("projectScope").is_some_and(Value::is_string);
    ensure!(
        filled("name")
            && filled("source")
            && raw.get("line").map_or(scoped, positive_integer)
            && raw.get("dynamic").is_none_or(Value::is_boolean)
            && raw.get("condition").is_none_or(Value::is_string),
        "{invalid}"
    );
    let mut out = Object::new();
    for key in ["name", "source", "line", "dynamic", "condition"] {
        put(&mut out, key, raw.get(key).cloned());
    }
    put(&mut out, "projectScope", text(raw, "projectScope"));
    Ok(Some(out.into()))
}

fn origin(raw: Option<&Value>) -> Option<Value> {
    let raw = raw?;
    if let Some(file) = raw.as_str() {
        return (!file.is_empty()).then(|| json!({"kind":"router","file":file}));
    }
    let raw = raw.as_object()?;
    match raw.get("kind")?.as_str()? {
        "entry" => Some(json!({"kind":"entry"})),
        "anchor" => {
            let mut out = Object::new();
            out.insert("kind".into(), "anchor".into());
            out.insert("from".into(), text(raw, "from")?);
            put(&mut out, "selector", text(raw, "selector"));
            Some(out.into())
        }
        _ => None,
    }
}

fn spacing(raw: &Value) -> Value {
    let side = |key: &str| rounded(raw[key].as_f64().unwrap_or(0.0));
    json!({"top":side("top"),"right":side("right"),"bottom":side("bottom"),"left":side("left")})
}

fn render_node(item: &Value) -> Option<Value> {
    let item = item.as_object()?;
    let mut out = Object::new();
    for key in ["id", "tag"] {
        out.insert(key.into(), text(item, key)?);
    }
    let rect = item.get("rect")?;
    let side = |key: &str| rect[key].as_f64();
    let (_, _) = (side("x")?, side("y")?);
    if side("width")? < 0.0 || side("height")? < 0.0 {
        return None;
    }
    out.insert(
        "rect".into(),
        json!({"x":rect["x"],"y":rect["y"],"width":rect["width"],"height":rect["height"]}),
    );
    out.insert(
        "text".into(),
        text(item, "text").unwrap_or_else(|| "".into()),
    );
    out.insert(
        "style".into(),
        text_entries(item.get("style")).unwrap_or_default().into(),
    );
    for key in ["role", "parentId"] {
        put(&mut out, key, text(item, key));
    }
    let attributes = text_entries(item.get("attributes")).filter(|a| !a.is_empty());
    put(&mut out, "attributes", attributes.map(Value::from));
    if let Some(raw) = item.get("boxModel").and_then(Value::as_object) {
        let mut model = Object::new();
        for key in ["margin", "padding", "border"] {
            let sides = raw.get(key).unwrap_or(&Value::Null);
            model.insert(key.into(), spacing(sides));
        }
        for key in ["borderRadius", "gap"] {
            put(&mut model, key, text(raw, key));
        }
        out.insert("boxModel".into(), model.into());
    }
    Some(out.into())
}

fn render_tree(raw: Option<&Value>) -> Option<Value> {
    let nodes: Vec<_> = raw?.as_array()?.iter().filter_map(render_node).collect();
    (!nodes.is_empty()).then(|| nodes.into())
}

fn locale_audit(raw: Option<&Value>) -> Option<Value> {
    let raw = raw?.as_object()?;
    let locale = text(raw, "locale")?;
    let items = |key: &str| {
        raw.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .cloned()
    };
    let overflows: Vec<_> = items("overflows")
        .filter(|item| item["selector"].is_string())
        .map(|item| {
            let size = |key: &str| {
                Some(&item[key])
                    .filter(|v| v.is_number())
                    .cloned()
                    .unwrap_or_else(|| 0.into())
            };
            json!({
                "selector": item["selector"],
                "text": item["text"].as_str().unwrap_or(""),
                "scrollWidth": size("scrollWidth"),
                "clientWidth": size("clientWidth"),
                "scrollHeight": size("scrollHeight"),
                "clientHeight": size("clientHeight"),
            })
        })
        .collect();
    let mismatch = raw
        .get("rtlMismatch")
        .filter(|m| m["expected"].is_string() && m["observed"].is_string())
        .map(|m| json!({"expected":m["expected"],"observed":m["observed"]}));
    Some(json!({
        "locale": locale,
        "missingKeys": items("missingKeys").filter(Value::is_string).collect::<Vec<_>>(),
        "overflows": overflows,
        "rtlExpected": raw.get("rtlExpected") == Some(&Value::Bool(true)),
        "documentDir": text(raw, "documentDir").unwrap_or_else(|| "ltr".into()),
        "rtlMismatch": mismatch,
    }))
}

fn capture(cell: &Object) -> Value {
    let mut out = Object::new();
    for key in ["path", "width", "status"] {
        put(&mut out, key, cell.get(key).cloned());
    }
    for key in [
        "state",
        "scenario",
        "image",
        "thumbnail",
        "reason",
        "locale",
        "redirectedTo",
    ] {
        put(&mut out, key, text(cell, key));
    }
    for key in ["imageWidth", "imageHeight"] {
        let size = cell
            .get(key)
            .and_then(Value::as_f64)
            .filter(|n| *n > 0.0)
            .map(rounded);
        put(&mut out, key, size);
    }
    put(
        &mut out,
        "localeAudit",
        locale_audit(cell.get("localeAudit")),
    );
    put(
        &mut out,
        "screenEvidence",
        evidence(cell.get("screenEvidence")),
    );
    put(&mut out, "renderTree", render_tree(cell.get("renderTree")));
    put(&mut out, "snapshot", snapshot(cell.get("snapshot")));
    out.into()
}

#[derive(Default)]
struct Screen {
    fields: Object,
    cells: Vec<Value>,
    /// Kept apart from the detailed captures only when an archive has both.
    entries: Vec<Value>,
    redirects: Vec<Object>,
}

impl Screen {
    fn decode(node: &Object) -> Result<Self> {
        let mut fields = Object::new();
        let id = text(node, "id").ok_or("Invalid screen")?;
        fields.insert("path".into(), text(node, "label").ok_or("Invalid screen")?);
        put(
            &mut fields,
            "discoveredFrom",
            origin(node.get("discoveredFrom")),
        );
        let native = native_source(node.get("nativeSource"))?;
        for key in ["component", "name"] {
            put(&mut fields, key, text(node, key));
        }
        if let Some(location) = node.get("location").and_then(Value::as_object)
            && let Some(file) = text(location, "file")
        {
            let mut out = Object::new();
            out.insert("file".into(), file);
            for key in ["line", "column"] {
                let place = location.get(key).filter(|v| integer(v).is_some());
                put(&mut out, key, place.cloned());
            }
            fields.insert("sourceLocation".into(), out.into());
        }
        let scoped = native.as_ref().is_some_and(|source| {
            source["projectScope"]
                .as_str()
                .is_some_and(|s| !s.is_empty())
        });
        if scoped || node.contains_key("sourcePreview") {
            let entry = native
                .as_ref()
                .and_then(|source| source["name"].as_str())
                .unwrap_or("");
            let raw = node.get("sourcePreview").unwrap_or(&Value::Null);
            let decoded = preview::decode(raw, entry, id.as_str().unwrap_or(""));
            fields.insert("sourcePreview".into(), decoded);
        }
        put(&mut fields, "nativeSource", native);
        fields.insert("id".into(), id);
        Ok(Self {
            fields,
            ..Self::default()
        })
    }

    fn path(&self) -> &str {
        self.fields["path"].as_str().unwrap_or("")
    }

    fn id(&self) -> &str {
        self.fields["id"].as_str().unwrap_or("")
    }

    fn finish(mut self) -> Value {
        self.redirects
            .sort_by(|a, b| a["route"].as_str().cmp(&b["route"].as_str()));
        self.fields.insert("cells".into(), self.cells.into());
        if !self.entries.is_empty() {
            self.fields.insert("entries".into(), self.entries.into());
        }
        if !self.redirects.is_empty() {
            self.fields
                .insert("redirectedFrom".into(), self.redirects.into());
        }
        self.fields.into()
    }
}

fn link(edge: &Object, ids: &BTreeSet<&str>) -> Result<Value> {
    let mut out = Object::new();
    for key in ["source", "target"] {
        let end = text(edge, key)
            .filter(|v| v.as_str().is_some_and(|id| ids.contains(id)))
            .ok_or("Invalid discovery link")?;
        out.insert(key.into(), end);
    }
    let widths = |value: &Value| {
        value
            .as_array()
            .is_some_and(|items| items.iter().all(positive_integer))
    };
    let observed = edge.get("observedWidths");
    ensure!(observed.is_none_or(widths), "Invalid discovery link widths");
    put(&mut out, "observedWidths", observed.cloned());
    let confirmed = edge.get("confirmedWidths").filter(|v| widths(v));
    put(&mut out, "confirmedWidths", confirmed.cloned());
    let failed = text_entries(edge.get("failedWidths")).filter(|widths| !widths.is_empty());
    put(&mut out, "failedWidths", failed.map(Value::from));
    let action = edge
        .get("action")
        .and_then(Value::as_object)
        .and_then(|raw| {
            let mut out = Object::new();
            for key in ["kind", "selector"] {
                out.insert(key.into(), text(raw, key)?);
            }
            put(&mut out, "label", text(raw, "label"));
            Some(out)
        });
    let selector =
        text(edge, "selector").or_else(|| action.as_ref().map(|action| action["selector"].clone()));
    put(&mut out, "selector", selector);
    put(&mut out, "action", action.map(Value::from));
    for key in ["modelEdge", "origin"] {
        put(&mut out, key, text(edge, key));
    }
    let is = |key: &str, value: &str| edge.get(key).and_then(Value::as_str) == Some(value);
    let replayed =
        edge.get("replayVerified") == Some(&Value::Bool(true)) && is("provenance", "verified");
    let provenance = if replayed {
        "verified"
    } else if is("provenance", "inferred") || is("origin", "inferred") {
        "inferred"
    } else {
        "extracted"
    };
    out.insert("provenance".into(), provenance.into());
    out.insert("replayVerified".into(), replayed.into());
    Ok(out.into())
}

pub(crate) fn decode(graph: &Value) -> Result<Value> {
    let list = |key: &str| graph[key].as_array().ok_or("Invalid archive graph");
    let (nodes, overview, edges) = (list("nodes")?, list("overview")?, list("edges")?);
    let mut screens = Vec::new();
    let mut by_path = BTreeMap::new();
    for node in nodes {
        if node["kind"] != "screen" {
            continue;
        }
        let screen = Screen::decode(node.as_object().ok_or("Invalid screen")?)?;
        by_path.insert(screen.path().to_owned(), screens.len());
        screens.push(screen);
    }
    let cells = match graph.get("cells") {
        Some(cells) => Some(cells.as_array().ok_or("Invalid archive cells")?),
        None => None,
    };
    let detailed = cells.is_some();
    for (cells, entries) in [(Some(overview), detailed), (cells, false)] {
        for cell in cells.into_iter().flatten() {
            let valid = cell["path"].is_string()
                && positive_integer(&cell["width"])
                && matches!(
                    cell["status"].as_str(),
                    Some("verified" | "unverified" | "unrenderable")
                );
            ensure!(valid, "Invalid capture in archive overview");
            let screen = cell["path"]
                .as_str()
                .and_then(|path| by_path.get(path))
                .and_then(|index| screens.get_mut(*index))
                .ok_or("Capture references a missing screen")?;
            let row = capture(cell.as_object().ok_or("Invalid capture")?);
            if entries {
                screen.entries.push(row);
            } else {
                screen.cells.push(row);
            }
        }
    }
    // A declared redirect is an edge from a route that is not a screen. It is shown on the
    // screen its declared chain reaches; an unresolved chain stays a model diagnostic.
    for edge in edges.iter().filter(|edge| edge["kind"] == "redirectsTo") {
        let (Some(from), Some(target)) = (edge["from"].as_str(), edge["target"].as_str()) else {
            continue;
        };
        if let Some(screen) = screens.iter_mut().find(|screen| screen.id() == target) {
            let mut row = Object::new();
            row.insert("route".into(), from.into());
            if let Some(evidence) = edge["evidence"].as_str() {
                row.insert("evidence".into(), evidence.into());
            }
            screen.redirects.push(row);
        }
    }
    let ids = screens.iter().map(Screen::id).collect();
    let links = edges
        .iter()
        .filter(|edge| edge["kind"] == "linksTo")
        .map(|edge| link(edge.as_object().ok_or("Invalid discovery link")?, &ids))
        .collect::<Result<Vec<_>>>()?;
    // Instances of one page share its component name. The witnessed URL tells them apart
    // without changing their component or source location.
    let discovery = &graph["screenDiscovery"];
    let routes = &discovery["routeStates"];
    if routes["evidence"] == "prerendered" {
        for row in routes["rows"].as_array().into_iter().flatten() {
            if let Some(path) = row["path"].as_str()
                && let Some(screen) = by_path.get(path).and_then(|i| screens.get_mut(*i))
            {
                screen.fields.insert("name".into(), path.into());
            }
        }
    }
    let mut out = Object::new();
    out.insert("links".into(), links.into());
    for key in ["sourceModel", "sourceInputs"] {
        let file = graph[key].as_str();
        put(&mut out, key, file.map(Value::from));
    }
    if let Some(kind) = discovery["kind"].as_str() {
        ensure!(
            all_text(&discovery["limitations"]),
            "Invalid discovery limitations"
        );
        out.insert(
            "screenDiscovery".into(),
            json!({"kind":kind,"limitations":discovery["limitations"]}),
        );
    }
    let screens: Vec<_> = screens.into_iter().map(Screen::finish).collect();
    out.insert("screens".into(), screens.into());
    Ok(out.into())
}
