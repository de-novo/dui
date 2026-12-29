use super::*;
pub(super) fn reference(c: &Case, screen: Screen, stroke: i32) -> Result<V> {
    let mut doc = document(c, screen)?;
    if c.kind == "clip" {
        let room = &mut doc["components"][0]["root"]["children"][0];
        let mut scope = room.clone();
        scope["id"] = json!("scope");
        styles(&mut scope)?.retain(|d| {
            !d["property"]
                .as_str()
                .is_some_and(|p| p.starts_with("overflow"))
        });
        room["children"] = json!([scope]);
    }
    if c.stroke() {
        let owner = field_mut(&mut doc);
        let i = index(owner, "borderWidth")?;
        owner["style"][i]["value"]["value"] = json!(stroke);
    }
    let source = json!({"source":c,"stroke":stroke,"root":doc["components"][0]["root"]});
    doc["files"][0]["sha256"] = json!(hash(&serde_json::to_vec(&Wire(&source))?));
    Ok(doc)
}
pub(super) fn reset(doc: &V, c: &Case, form: &str) -> Result<(V, V)> {
    let mut copy = doc.clone();
    if form == "auto" {
        let style = styles(field_mut(&mut copy))?;
        ensure!(
            style.iter().any(|d| d["property"] == c.property),
            "missing override"
        );
        style.push(keyword(c.property, "auto"));
    } else {
        ensure!(
            c.kind == "clip" && matches!(form, "inherit" | "token"),
            "invalid reset"
        );
        let parent = field_mut(&mut copy);
        let node = &mut parent["children"][0];
        let i = index(node, c.property)?;
        let d = &mut node["style"][i];
        ensure!(d["value"]["unit"] == "dp", "missing dp control");
        let original = d.clone();
        if form == "inherit" {
            d["value"] = json!({"kind":"keyword","value":"inherit"});
            styles(parent)?.push(original);
        } else {
            d["value"] =
                json!({"kind":"token","token":"host#sameValue","resolved":original["value"]});
            copy["tokens"] = json!([{"id":"host#sameValue","name":"sameValue","group":"other","value":original["value"],"syntax":"theme","location":location()}]);
        }
    }
    let off = remove(&copy, c.property, form);
    ensure!(
        model::has(field(&copy), c.property, form) && !model::has(field(&off), c.property, form),
        "reset deletion failed"
    );
    ensure!(form != "auto" || &off == doc, "lost original value");
    Ok((copy, off))
}
pub(super) fn measure(dir: &Path, screen: Screen, renderer: &Renderer) -> Result<Vec<V>> {
    let key = key(screen);
    let sdk = dir.join("sdk").join(&key);
    let out = dir.join("dui").join(&key);
    let mut docs = Docs::new();
    let mut trials = vec![];
    for c in originals() {
        for &stroke in c.widths() {
            let group = format!("{}_{stroke}", c.kind);
            let source = format!("{group}_{}", c.phase);
            let other = format!("{group}_{}", c.other());
            let omitted = format!("{group}_omitted");
            let base = reference(&c, screen, stroke)?;
            let absent = cases()
                .into_iter()
                .find(|a| a.kind == c.kind && a.phase == "omitted")
                .ok_or("missing omission")?;
            docs.insert(omitted.clone(), reference(&absent, screen, stroke)?);
            for &form in c.resets() {
                let (copy, off) = reset(&base, &c, form)?;
                let name = format!("{source}_{form}");
                docs.insert(name.clone(), copy);
                docs.insert(format!("{name}_off"), off);
                let expected = if c.stroke() {
                    format!("{group}_regular")
                } else if form == "auto" {
                    omitted.clone()
                } else {
                    source.clone()
                };
                let deleted = if form == "auto" { &source } else { &omitted };
                trials.push(json!({"key":key,"property":c.property,"group":group,"source":source,"other":other,"omitted":omitted,
"expected":expected,"deleted":deleted,"name":name,"form":form,"strokeCase":c.stroke()}));
            }
            docs.insert(source, base);
        }
    }
    renderer.draw(&out, screen, &docs)?;
    trials.iter().map(|t| score(t, &sdk, &out)).collect()
}
fn score(t: &V, sdk: &Path, out: &Path) -> Result<V> {
    let name = word(&t["name"])?;
    let removed = format!("{name}_off");
    let source = word(&t["source"])?;
    let other = word(&t["other"])?;
    let omitted = word(&t["omitted"])?;
    let expected = word(&t["expected"])?;
    let deleted = word(&t["deleted"])?;
    let mut diagnostics = vec![];
    for n in [name, &removed, source, other, omitted] {
        let r = report(out, n)?;
        ensure!(r.get("error").is_none(), "error in {n}");
        let open = issues(&r)?;
        if !open.is_empty() {
            diagnostics.push(json!({"n":n,"open":open}));
        }
    }
    if diagnostics.is_empty() {
        for (base, variant) in [
            (deleted, removed.as_str()),
            (
                if t["strokeCase"] == true {
                    source
                } else {
                    expected
                },
                name,
            ),
        ] {
            if restored(&report(out, base)?, &report(out, variant)?).is_err() {
                diagnostics.push(json!({"n":variant,"open":[format!("geometry or font evidence differs from {base}")]}));
            }
        }
    }
    let mut row = t.clone();
    row["issues"] = json!(diagnostics);
    for (k, a, b) in [
        ("sourceError", source, source),
        ("alternateError", other, other),
        ("omissionError", omitted, omitted),
        ("direct", name, expected),
        ("removed", &removed, deleted),
    ] {
        row[k] = json!(image(out, a)?.diff(&image(sdk, b)?)?);
    }
    for (k, a, b) in [
        ("baseChange", source, other),
        ("wrong", expected, other),
        ("sdkEffect", expected, deleted),
        ("vsOmitted", expected, omitted),
    ] {
        row[k] = json!(image(sdk, a)?.diff(&image(sdk, b)?)?);
    }
    row["effect"] = json!(image(out, name)?.diff(&image(out, &removed)?)?);
    Ok(row)
}
