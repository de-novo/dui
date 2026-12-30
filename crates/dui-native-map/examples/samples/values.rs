//! Literal SDK arguments live in values.json. Select variants from the registry write.
use super::*;

fn table() -> &'static V {
    static DATA: LazyLock<V> =
        LazyLock::new(|| serde_json::from_str(include_str!("values.json")).expect("sample values"));
    &DATA
}

pub(super) fn structure(w: &V) -> Option<(&str, V)> {
    let (name, kind) = w["field"].as_str()?.rsplit_once('.')?;
    let values = &table()["structures"];
    let v = if name == "configuration" {
        values.get(format!("configuration.{kind}"))
    } else {
        None
    };
    Some((name, v.or_else(|| values.get(kind))?.clone()))
}

pub(super) fn special(e: &V) -> Option<Vec<V>> {
    let input = text(&e["input"]);
    let w = if e.get("kind").is_some() {
        e
    } else {
        &e["writes"][0]
    };
    let k = text(&w["kind"]);
    let t = table();
    if let Some(rows) = t["inputs"].get(input).or_else(|| t["kinds"].get(k)) {
        return Some(list(rows).to_vec());
    }
    if k == "vectorViewport" {
        let other = input
            .strip_suffix("Width")
            .map(|s| format!("{s}Height"))
            .unwrap_or_else(|| input.replace("Height", "Width"));
        let (platform, path) = other.split_once('/').expect("vector input");
        return Some(vec![
            json!({"value":24,"with":[{"platform":platform,"path":path,"value":24}]}),
        ]);
    }
    let part = text(&w["part"]);
    let open = &t["open"];
    let alternate = match k {
        "markPositions" => w.get("fields").is_some(),
        "layerEdges" => part == "allows",
        "scrollbarMargins" => part == "padding",
        "autoresizing" => input.starts_with("iOS"),
        "viewConstraints" => w["spacing"] == true,
        _ => false,
    };
    let sample = match k {
        "viewConstraints" if t["constraints"].get(part).is_some() => &t["constraints"][part],
        "monochrome" | "threshold" => &open[format!("{k}.{part}")],
        "viewConstraints" if part == "relation" => &open["viewConstraints.relation"],
        _ if alternate => &open[format!("{k}.alternate")],
        _ => open.get(k)?,
    };
    Some(vec![if w.get("fields").is_some() {
        json!({"value":sample})
    } else if let Some(field) = w["field"].as_str() {
        json!({"value":{(field):sample}})
    } else {
        sample.clone()
    }])
}

pub(super) fn scalar(w: &V) -> V {
    let k = text(&w["kind"]);
    let t = table();
    match k {
        "androidDrawable" if w["aspect"] == "foreground" => return json!({"value":[0,0,0,128]}),
        "composeAlign" if w["axis"] == "horizontal" => return json!({"value":"CenterHorizontally"}),
        "fontSettings" if w["axes"] == true => return json!({"value":"'wght' 650"}),
        _ => {}
    }
    if let Some(v) = t["platform"].get(k) {
        return v.clone();
    }
    if let Some(keys) = w["valuesKeys"].as_array() {
        if k == "keywordSet" {
            return json!({"value":[keys.iter().find(|v|*v!="none").unwrap_or(&keys[0])]});
        }
        for key in keys {
            let v = constant(text(key));
            if !list(&w["context"])
                .iter()
                .any(|c| list(&c["values"]).contains(&v))
            {
                return json!({"value":v});
            }
        }
    }
    match k {
        "length" => json!({"value":2,"unit":w["units"][0]}),
        "scaledPx" => json!({"value":if w["factor"].as_f64().is_some_and(|x|x<0.01){1024}else{12}}),
        "objectTransforms" if w["sdk"] == "qt" => {
            json!({"value":[{"type":"Rotation","angle":90,"origin":{"x":4,"y":5}},{"type":"Translate","x":1,"y":2}]})
        }
        "objectTransforms" => {
            json!({"value":{"type":"CompositeTransform","Rotation":90,"CenterX":4,"CenterY":5,"TranslateX":1}})
        }
        "lineOrSpan" if text(&w["property"]).ends_with("End") => json!({"value":{"span":2}}),
        "lineOrSpan" => json!({"value":3}),
        "boxShadows" => {
            let mut shadow = json!({"x":1,"y":2,"blur":3,"color":[0,1,254,255]});
            if w["spread"] != false {
                shadow["spread"] = json!(4)
            }
            json!({"value":[shadow]})
        }
        "alphaGradient" | "axisGradient" => {
            let (x, y) = if w["coordinates"] == "alignment" {
                (json!(0), -1)
            } else {
                (json!(0.5), 0)
            };
            json!({"value":{"colors":[[255,0,0,255],[0,0,255,255]],"stops":null,"begin":{"x":x,"y":y},"end":{"x":x,"y":1}}})
        }
        _ => t["scalar"]
            .get(k)
            .unwrap_or_else(|| panic!("No sample for kind {k}"))
            .clone(),
    }
}

pub(super) fn role(k: &str, name: &str, apple: bool) -> V {
    let t = table();
    if apple && let Some(v) = t["roles"][k].get(name) {
        return v.clone();
    }
    let x = name == "x";
    if list(&t["androidKinds"]).iter().any(|v| v == k) {
        if k == "composeLineHeight" && name == "mode" {
            return json!({"value":"Fixed"});
        }
        if matches!(k, "composeBlur" | "composeSigma") && matches!(name, "x" | "y") {
            return dp(4);
        }
        if let Some(v) = t["androidRoles"].get(name) {
            return v.clone();
        }
    }
    match k {
        "scale" => json!({"value":if x{2}else{3}}),
        "alignmentPosition" => json!({"value":if x{-1}else{1}}),
        "translate" => dp(if x { 0 } else { 2 }),
        "translateFraction" => json!({"value":if x{json!(-0.25)}else{json!(1)}}),
        "combination" => json!({"value":name=="end"}),
        "safeAreaIgnore" => json!({"value":if name=="regions"{"container"}else{"top"}}),
        _ if name == "align" => json!({"value":-1}),
        _ if name == "color" => json!({"value":[0,1,254,255]}),
        _ => dp(4),
    }
}
