use super::*;
use serde_json::value::RawValue;
pub const FACE: &str = "Droid Sans Fallback";
pub const STYLE: &str = "adapters/render-gpui/scripts/style-cases.mjs";

// The installed converter exposes live JS resource callbacks and Wasm objects.
// Use the existing transport for calls only. Neither SDK output nor scores enter it.
pub fn batch(calls: &[V]) -> Result<Vec<Box<RawValue>>> {
    let mut child = Command::new("node")
        .current_dir(root())
        .arg("adapters/native-map/widget-proofs.mts")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().ok_or("missing host stdin")?;
    serde_json::to_writer(&mut input, calls)?;
    input.write_all(b"\n")?;
    drop(input);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "native-map host failed, run npm run build:native-map first"
    );
    let rows: Vec<Box<RawValue>> = serde_json::from_slice(&output.stdout)?;
    ensure!(rows.len() == calls.len(), "incomplete host batch");
    Ok(rows)
}

pub fn convert(res: &Path, resources: &Resources, density: Option<u32>) -> Result<Inputs> {
    convert_with_hashes(res, resources, density).map(|(inputs, _)| inputs)
}

pub fn convert_with_hashes(
    res: &Path,
    resources: &Resources,
    density: Option<u32>,
) -> Result<(Inputs, BTreeMap<String, String>)> {
    let mut hashes = BTreeMap::new();
    let mut calls = vec![json!([
        "scripts/platforms/android-app.mjs#appResources",
        [res.canonicalize()?]
    ])];
    for (name, xml) in &resources.layouts {
        ensure!(
            fs::read_to_string(res.join(format!("layout/{name}.xml")))? == *xml,
            "changed layout {name}"
        );
        let mut options = json!({"direction":"ltr","resources":{"$reply":[0]}});
        if let Some(z) = density {
            options["density"] = json!(z);
        }
        let index = calls.len();
        calls.push(json!(["androidLayout", ["host", xml, options]]));
        calls.push(
            json!([format!("{STYLE}#treeOf"),[{"$reply":[index]},{"scheme":"light","states":[]}]]),
        );
    }
    let rows = batch(&calls)?;
    let mut result = Inputs::new();
    for ((name, xml), node) in resources.layouts.iter().zip(rows.iter().skip(2).step_by(2)) {
        hashes.insert(name.clone(), hash(node.get().as_bytes()));
        let data = entry(xml, node)?;
        ensure!(
            result.insert(name.clone(), data).is_none(),
            "duplicate layout {name}"
        );
    }
    Ok((result, hashes))
}

pub fn entry(xml: &str, node: &RawValue) -> Result<(V, String)> {
    let serialized = format!(
        r#"{{"xml":{},"node":{}}}"#,
        serde_json::to_string(xml)?,
        node.get()
    );
    let data: V = serde_json::from_str(&serialized)?;
    ensure!(data["node"]["id"] == "layout.0", "wrong layout root");
    Ok((data, hash(serialized.as_bytes())))
}

pub fn location() -> V {
    json!({"file":"host","line":1,"column":1,"start":0,"end":1})
}

pub fn declare(property: &str, value: V) -> V {
    json!({"property":property,"value":value,"from":{"syntax":"inline","text":"host","location":location()}})
}

pub fn keyword(property: &str, value: &str) -> V {
    declare(property, json!({"kind":"keyword","value":value}))
}

fn px(property: &str, value: u32) -> V {
    declare(property, json!({"kind":"length","unit":"px","value":value}))
}

pub fn field(doc: &V) -> &V {
    &doc["components"][0]["root"]["children"][0]["children"][0]
}

pub fn field_mut(doc: &mut V) -> &mut V {
    &mut doc["components"][0]["root"]["children"][0]["children"][0]
}

pub fn styles(node: &mut V) -> Result<&mut Vec<V>> {
    node["style"]
        .as_array_mut()
        .ok_or_else(|| "missing declarations".into())
}

pub fn index(node: &V, property: &str) -> Result<usize> {
    let mut found = list(&node["style"])?
        .iter()
        .enumerate()
        .filter(|(_, d)| d["property"] == property);
    let (i, d) = found.next().ok_or_else(|| format!("missing {property}"))?;
    ensure!(
        found.next().is_none() && d["when"].is_null(),
        "ambiguous or conditional {property}"
    );
    Ok(i)
}

pub fn specified<'a>(node: &'a V, property: &str) -> Result<&'a V> {
    let v = &node["style"][index(node, property)?]["value"];
    ensure!(
        v["kind"] == "length" && positive(&v["value"]).is_ok(),
        "expected positive length {property}"
    );
    Ok(v)
}

pub fn model(inputs: &Inputs, name: &str, (w, h, _): Screen) -> Result<V> {
    let (data, sha) = inputs.get(name).ok_or_else(|| format!("missing {name}"))?;
    let node = &data["node"];
    // Layoutlib clips to the child's authored dimensions. Never take geometry from SDK output.
    let frame = json!({
        "kind": "element", "id": "room", "tag": "FrameLayout", "location": location(),
        "style": [
            declare("width", specified(node, "width")?.clone()),
            declare("height", specified(node, "height")?.clone()),
            keyword("boxSizing", "border-box"), keyword("direction", "column"),
            keyword("alignItems", "start"), keyword("overflowX", "hidden"), keyword("overflowY", "hidden")
        ],
        "children": [node]
    });
    static WINDOW: std::sync::OnceLock<V> = std::sync::OnceLock::new();
    if WINDOW.get().is_none() {
        let colors = read(root().join("rules/controls/measured/android-layouts.v1.json"))?;
        let _ = WINDOW.set(colors["colors"]["window"]["light"].clone());
    }
    let color = WINDOW.get().ok_or("missing window color")?;
    let tree = json!({
        "kind": "element", "id": "root", "tag": "div", "location": location(), "children": [frame],
        "style": [
            keyword("boxSizing", "border-box"), px("width", w), px("height", h),
            declare("background", json!({"kind":"color","value":color})),
            keyword("direction", "column"), keyword("alignItems", "start"),
            px("paddingTop", 8), px("paddingBottom", 8), px("paddingStart", 8), px("paddingEnd", 8)
        ]
    });
    let mut doc = json!({
        "schemaVersion": 1, "extractor": {"name":"android-lengths","version":"1"},
        "files": [{"path":"host","language":"kotlin","sha256":sha}],
        "components": [{"id":"host#layout","name":"layout","location":location(),"root":tree}],
        "documentStyle": {"rootFontSize":{"value":13,"unit":"px"},"colorScheme":"light"}
    });
    if word(&data["xml"])?.contains(r#"android:fadeScrollbars="false""#) {
        doc["environment"] =
            json!({"language":"en-US","languageSource":"state","scrollbar":{"type":"classic"}});
    }
    Ok(doc)
}

pub fn context(mut doc: V) -> Result<V> {
    for size in [18, 16] {
        let node = if size == 18 {
            &mut doc["components"][0]["root"]
        } else {
            field_mut(&mut doc)
        };
        let style = styles(node)?;
        ensure!(
            !style.iter().any(|d| d["property"]
                .as_str()
                .is_some_and(|p| p.starts_with("font"))),
            "existing font"
        );
        style.extend([keyword("fontFamily", FACE), px("fontSize", size)]);
    }
    doc["documentStyle"]["rootFontSize"]["value"] = json!(18);
    Ok(doc)
}

pub fn without(doc: &V, property: &str) -> Result<V> {
    let mut copy = doc.clone();
    let node = field_mut(&mut copy);
    let i = index(node, property)?;
    styles(node)?.remove(i);
    Ok(copy)
}
