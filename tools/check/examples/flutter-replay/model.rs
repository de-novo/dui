use super::*;
use std::io::Write;
const CONVERT: &str = "adapters/native-map/offline-styles.mts#convertElements";
const TREE: &str = "adapters/render-gpui/scripts/style-cases.mjs#factTree";
// The converter works on object handles and callbacks of Node. Batch complete SDK facts through
// the transport of native-map. All selection and evidence checks stay here.
pub fn convert(platform: &str, inputs: &[V]) -> Result<Vec<V>> {
    let trees = trees(platform, inputs)?;
    for tree in &trees {
        check(tree)?;
    }
    Ok(trees)
}
pub fn trees(platform: &str, inputs: &[V]) -> Result<Vec<V>> {
    let tree = |input: &V| json!(["invoke", [{"$reply": [0]}, input]]);
    let calls = [json!([TREE, [platform]])];
    let calls: Vec<V> = calls.into_iter().chain(inputs.iter().map(tree)).collect();
    Ok(replies(&calls)?.split_off(1))
}
pub fn elements(inputs: &[V]) -> Result<Vec<V>> {
    let converted = replies(&[json!([CONVERT, [inputs]])])?.remove(0);
    let converted = arr(&converted)?.to_vec();
    require!(converted.len() == inputs.len(), "missing native element");
    Ok(converted)
}
fn replies(calls: &[V]) -> Result<Vec<V>> {
    let mut child = Command::new("node")
        .current_dir(root())
        .arg("adapters/native-map/widget-proofs.mts")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let sent = child
        .stdin
        .take()
        .ok_or("no converter stdin")?
        .write_all(&serde_json::to_vec(calls)?);
    let out = child.wait_with_output()?;
    require!(out.status.success(), "native fact conversion failed");
    sent?;
    let replies: Vec<V> = serde_json::from_slice(&out.stdout)?;
    require!(replies.len() == calls.len(), "missing native tree");
    Ok(replies)
}
fn check(node: &V) -> Result {
    require!(
        node.get("unresolvedStyle").is_none_or(|v| v == &json!([])),
        "unresolved style"
    );
    if let Some(children) = node.get("children") {
        for child in arr(children)? {
            check(child)?
        }
    }
    Ok(())
}
pub fn element(tree: &V) -> Result {
    require!(
        tree["kind"] == "element",
        "unexpected text in length control"
    );
    for child in arr(&tree["children"])? {
        element(child)?
    }
    Ok(())
}
pub fn host_hash(name: &str) -> Result<String> {
    digest(root().join(format!(
        "scripts/platforms/flutter-host/test/{name}_test.dart"
    )))
}
pub fn model(tree: &V, source: &str) -> Result<V> {
    let size = number(&declaration(tree, "fontSize")?["value"]["value"])?;
    require!(size > 0., "invalid root size");
    Ok(json!({
        "schemaVersion": 1,
        "extractor": {"name": "metric-proof", "version": "1"},
        "files": [{"path":"host", "language":"dart", "sha256":host_hash(source)?}],
        "components": [{"id":"host#metrics", "name":"metrics", "location":tree["location"], "root":tree}],
        "documentStyle": {"rootFontSize":{"value":size, "unit":"px"}, "colorScheme":"dark"}
    }))
}
pub fn tree(doc: &V) -> &V {
    &doc["components"][0]["root"]
}
pub fn tree_mut(doc: &mut V) -> &mut V {
    &mut doc["components"][0]["root"]
}
pub fn writes<'a>(node: &'a V, prop: &str) -> Result<Vec<&'a V>> {
    Ok(arr(&node["style"])?
        .iter()
        .filter(|d| d["property"] == prop)
        .collect())
}
pub fn declaration<'a>(node: &'a V, prop: &str) -> Result<&'a V> {
    let d = single(
        writes(node, prop)?.into_iter(),
        &format!("expected one {prop}"),
    )?;
    require!(d.get("when").is_none(), "conditional declaration");
    Ok(d)
}
pub fn style(node: &mut V) -> Result<&mut Vec<V>> {
    node["style"]
        .as_array_mut()
        .ok_or_else(|| "missing style".into())
}
pub fn node_mut<'a>(node: &'a mut V, id: &str) -> Result<&'a mut V> {
    if node["id"] == id {
        return Ok(node);
    }
    if let Some(children) = node["children"].as_array_mut() {
        for child in children {
            if let Ok(found) = node_mut(child, id) {
                return Ok(found);
            }
        }
    }
    Err(format!("missing node {id}").into())
}
pub fn wrong_face(doc: &V, id: &str, face: &str) -> Result<V> {
    let mut changed = doc.clone();
    let node = node_mut(tree_mut(&mut changed), id)?;
    let family = style(node)?
        .iter_mut()
        .find(|d| d["property"] == "fontFamily")
        .ok_or("missing fontFamily")?;
    family["value"]["value"] = json!(face);
    Ok(changed)
}
pub fn form(v: &V) -> String {
    match v["kind"].as_str() {
        Some("length") => format!("length:{}", v["unit"].as_str().unwrap_or_default()),
        Some("keyword") => v["value"].as_str().unwrap_or_default().to_owned(),
        kind => kind.unwrap_or_default().to_owned(),
    }
}
pub fn without(node: &V, property: &str, kind: &str) -> V {
    fn strip(n: &mut V, p: &str, k: &str) {
        if let Some(decls) = n.get_mut("style").and_then(V::as_array_mut) {
            decls.retain(|d| d["property"] != p || form(&d["value"]) != k)
        }
        if let Some(children) = n.get_mut("children").and_then(V::as_array_mut) {
            for child in children {
                strip(child, p, k)
            }
        }
    }
    let mut copy = node.clone();
    strip(&mut copy, property, kind);
    copy
}
pub fn ready(r: &V) -> Result {
    require!(
        r.get("error").is_none()
            && ["open", "unresolved", "unrenderable"]
                .iter()
                .all(|k| r[k] == json!([]))
            && !arr(&r["boxes"])?.is_empty()
            && r["fontUnits"].is_object(),
        "incomplete drawing report"
    );
    Ok(())
}
pub fn restored(a: &V, b: &V) -> Result {
    ready(a)?;
    ready(b)?;
    for k in ["boxes", "texts", "fontUnits"] {
        require!(a[k] == b[k], format!("changed {k}"))
    }
    Ok(())
}
pub fn rect(r: &V, id: &str) -> Result<V> {
    let b = single(
        arr(&r["boxes"])?.iter().filter(|b| b["id"] == id),
        "missing or duplicate box",
    )?;
    Ok(json!([b["x"], b["y"], b["width"], b["height"]]))
}
pub fn bars(r: &V) -> Result<Vec<&V>> {
    Ok(arr(&r["boxes"])?
        .iter()
        .filter(|b| b["id"].as_str().is_some_and(|s| s.ends_with("-caret")))
        .collect())
}
pub fn same_numbers(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Number(x), V::Number(y)) => x.as_f64() == y.as_f64(),
        (V::Array(x), V::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(i, j)| same_numbers(i, j))
        }
        (V::Object(x), V::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, i)| y.get(k).is_some_and(|j| same_numbers(i, j)))
        }
        _ => a == b,
    }
}
