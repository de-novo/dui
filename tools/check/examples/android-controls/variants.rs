use super::*;
pub const NEGATIVES: [(&str, &str, &str); 2] = [
    ("absent", "Absent Android metric face", "missing face"),
    ("latin", "Roboto Mono", "missing metric glyph"),
];
pub const IDS: [&str; 2] = ["root", "layout.0"];
pub fn failing(doc: &V, id: &str, family: &str) -> Result<V> {
    let mut copy = doc.clone();
    let node = if id == "root" {
        &mut copy["components"][0]["root"]
    } else {
        field_mut(&mut copy)
    };
    ensure!(node["id"] == id, "unknown font target");
    let i = index(node, "fontFamily")?;
    node["style"][i]["value"]["value"] = json!(family);
    Ok(copy)
}

fn nodes<'a>(node: &'a V, out: &mut BTreeMap<&'a str, &'a V>) -> Result<()> {
    ensure!(
        out.insert(word(&node["id"])?, node).is_none(),
        "duplicate node"
    );
    for child in list(&node["children"])? {
        nodes(child, out)?;
    }
    Ok(())
}

pub fn symptom() -> V {
    json!({"property":"fontExtentPadding","text":"View","reason":"the font does not say how far its tallest glyphs reach","unrenderable":false})
}
// Accept only the precise failure of the deliberately missing face. A second
// problem must never masquerade as a successful negative control.
pub fn reject(doc: &V, property: &str, r: &V, id: &str, reason: &str) -> Result<()> {
    let root = &doc["components"][0]["root"];
    let node = if id == "root" { root } else { field(doc) };
    let family = &node["style"][index(node, "fontFamily")?]["value"]["value"];
    ensure!(
        NEGATIVES
            .iter()
            .any(|(_, name, why)| family == name && reason == *why),
        "unexpected unavailable font"
    );
    let fade = property == "scrollEdgeEffectLength";
    let padding = fade && id == "layout.0" && reason == "missing face";
    let unresolved = if padding {
        json!([symptom()])
    } else {
        json!([])
    };
    ensure!(
        r.get("error").is_none()
            && r["unresolved"] == unresolved
            && ["open", "unrenderable", "texts"]
                .iter()
                .all(|k| r[*k] == json!([])),
        "unexpected missing-face symptoms"
    );
    let mut tree = BTreeMap::new();
    nodes(root, &mut tree)?;
    let mut ids: Vec<_> = tree.into_keys().collect();
    if fade {
        ids.push("layout.0/0-content");
        ids.sort();
    }
    let mut boxes = list(&r["boxes"])?
        .iter()
        .map(|b| word(&b["id"]))
        .collect::<Result<Vec<_>>>()?;
    boxes.sort();
    let metrics = r["fontUnits"]
        .as_object()
        .ok_or("missing font measurements")?;
    ensure!(
        boxes == ids && metrics.len() == ids.len(),
        "wrong metric or box ids"
    );
    for key in ids {
        let m = metrics.get(key).ok_or("missing metric")?;
        if matches!(key, "root" | "room") == (id == "root") {
            ensure!(
                m == &json!({"unavailable":reason}),
                "wrong negative reason {key}"
            );
        } else {
            ensure!(
                m.get("unavailable").is_none() && m["family"] == FACE,
                "unexpected family {key}"
            );
        }
    }
    Ok(())
}
pub struct Version {
    pub unit: &'static str,
    pub basis: f64,
    pub value: f64,
    pub copy: V,
    pub off: V,
}

pub fn measured(doc: &V, property: &str, r: &V) -> Result<()> {
    ensure!(
        property != "textFitStep",
        "text step requires independent evidence"
    );
    ready(r)?;
    let root = &doc["components"][0]["root"];
    let local = field(doc);
    let mut tree = BTreeMap::new();
    nodes(root, &mut tree)?;
    let mut targets = vec![];
    for (id, node) in tree {
        ensure!(
            node["unresolvedStyle"].is_null() || node["unresolvedStyle"] == json!([]),
            "unresolved style"
        );
        for d in list(&node["style"])? {
            let p = word(&d["property"])?;
            if p == property && targets.last() != Some(&id) {
                targets.push(id);
            }
            if [
                "font",
                "lineHeight",
                "lineSpacing",
                "textScale",
                "zoom",
                "writingMode",
            ]
            .iter()
            .any(|prefix| p.starts_with(prefix))
            {
                ensure!(
                    matches!(p, "fontFamily" | "fontSize"),
                    "requires plain horizontal text"
                );
            }
        }
    }
    ensure!(targets == ["layout.0"], "ambiguous declaration {property}");
    for node in [root, local] {
        let m = &r["fontUnits"][word(&node["id"])?];
        let family = &node["style"][index(node, "fontFamily")?]["value"];
        let size = specified(node, "fontSize")?;
        ensure!(
            m.get("unavailable").is_none()
                && family["kind"] == "keyword"
                && word(&family["value"])?.trim_matches(['\'', '"']) == FACE
                && m["family"] == FACE
                && matches!(word(&size["unit"])?, "dp" | "px")
                && positive(&m["size"])? == positive(&size["value"])?,
            "unverified face or glyphs"
        );
        for u in UNITS {
            positive(&m[u])?;
        }
    }
    let own = &r["fontUnits"]["layout.0"];
    for u in &UNITS[..5] {
        ensure!(
            positive(&own[format!("r{u}")])? == positive(&r["fontUnits"]["root"][*u])?,
            "wrong root {u}"
        );
    }
    Ok(())
}

pub fn versions(doc: &V, property: &str, r: &V) -> Result<Vec<Version>> {
    measured(doc, property, r)?;
    let local = field(doc);
    let own = &r["fontUnits"]["layout.0"];
    let original = specified(local, property)?;
    ensure!(original["unit"] == "dp", "expected dp");
    let n = positive(&original["value"])?;
    let mut bases = UNITS
        .into_iter()
        .map(|u| Ok((u, positive(&own[u])?)))
        .collect::<Result<Vec<_>>>()?;
    if matches!(property, "initialScrollOffsetX" | "initialScrollOffsetY") {
        let axis = if property.ends_with('X') {
            "width"
        } else {
            "height"
        };
        for d in list(&local["style"])? {
            let p = word(&d["property"])?;
            ensure!(
                !["padding", "border", "scrollbar"]
                    .iter()
                    .any(|s| p.starts_with(s)),
                "ambiguous scroll axis"
            );
        }
        let boxes: Vec<_> = list(&r["boxes"])?
            .iter()
            .filter(|b| b["id"] == "layout.0")
            .collect();
        ensure!(
            boxes.len() == 1
                && positive(&boxes[0][axis])? == positive(&specified(local, axis)?["value"])?,
            "wrong scrollport"
        );
        bases.push(("percent", positive(&boxes[0][axis])?));
    }
    let i = index(local, property)?;
    let removed = without(doc, property)?;
    bases
        .into_iter()
        .map(|(unit, basis)| {
            let value = (if unit == "percent" { 100. * n } else { n }) / basis;
            ensure!(value.is_finite() && value > 0., "invalid rewrite");
            let mut copy = doc.clone();
            let length = &mut field_mut(&mut copy)["style"][i]["value"];
            length["unit"] = json!(unit);
            length["value"] = json!(value);
            let off = without(&copy, property)?;
            ensure!(off == removed, "deletion changed other styles");
            Ok(Version {
                unit,
                basis,
                value,
                copy,
                off,
            })
        })
        .collect()
}
